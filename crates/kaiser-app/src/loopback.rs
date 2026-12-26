//! The end of a sign-in in the user's browser: the service sends the browser
//! back to a port on this computer, which this listens on.

use std::time::Duration;

use kaiser_api::oauth::{self, Login};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

#[cfg(target_os = "android")]
pub use crate::android::browse;

/// Signing in needs the app to stay listening while the browser is in front,
/// which iOS does not allow.
#[cfg(target_os = "ios")]
pub fn browse(_url: &str) -> std::io::Result<()> {
    Err(std::io::Error::other(
        "signing in to an account is not possible on iPhone yet",
    ))
}

/// Hands an address to the system's web browser.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn browse(url: &str) -> std::io::Result<()> {
    // Not through a shell, which would read the `&`s of the address.
    #[cfg(windows)]
    let mut command = {
        let mut command = std::process::Command::new("rundll32.exe");
        command.arg("url.dll,FileProtocolHandler");
        command
    };
    #[cfg(target_os = "macos")]
    let mut command = std::process::Command::new("open");
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = std::process::Command::new("xdg-open");
    command.arg(url).spawn().map(drop)
}

pub struct Callback {
    listener: TcpListener,
    path: &'static str,
    /// The address to give the service.
    pub redirect: String,
}

/// The browser, still waiting for a page to show.
pub struct Visit(TcpStream);

impl Visit {
    pub async fn finish(mut self, message: &str) {
        answer(&mut self.0, "200 OK", message).await;
    }
}

impl Callback {
    /// Port 0 takes any free one. `path` is empty or begins with a slash.
    pub async fn bind(port: u16, path: &'static str) -> Result<Self, String> {
        let listener = TcpListener::bind(("127.0.0.1", port))
            .await
            .map_err(|e| format!("port {port} on this computer is not free: {e}"))?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        Ok(Self {
            listener,
            path,
            redirect: format!("http://127.0.0.1:{port}{path}"),
        })
    }

    /// Has `open` show the user `login`, and waits for the code.
    pub async fn code(
        &self,
        login: &Login,
        service: &str,
        open: impl FnOnce(&str) -> std::io::Result<()>,
    ) -> Result<(String, Visit), String> {
        open(&login.url).map_err(|e| format!("could not open the browser: {e}"))?;
        loop {
            let (stream, _) = self.listener.accept().await.map_err(|e| e.to_string())?;
            let Some((query, mut stream)) = visit(stream, self.path).await else {
                continue;
            };
            match oauth::redirect_code(&query, &login.state, service) {
                Ok(code) => return Ok((code, Visit(stream))),
                Err(error) => {
                    answer(&mut stream, "400 Bad Request", "The sign-in did not work.").await;
                    // A stranger's visit is ignored; the service's refusal ends it.
                    if query.contains(&format!("state={}", login.state)) {
                        return Err(error.to_string());
                    }
                }
            }
        }
    }
}

/// The query string of a visit to the callback. Other requests, such as for an
/// icon, are turned away.
async fn visit(mut stream: TcpStream, path: &str) -> Option<(String, TcpStream)> {
    let mut request = Vec::new();
    let mut buffer = [0; 2048];
    while !request.contains(&b'\n') && request.len() < 8192 {
        let read = tokio::time::timeout(Duration::from_secs(5), stream.read(&mut buffer))
            .await
            .ok()?
            .ok()?;
        if read == 0 {
            break;
        }
        request.extend_from_slice(&buffer[..read]);
    }
    match query(&request, path) {
        Some(query) => Some((query, stream)),
        None => {
            answer(&mut stream, "404 Not Found", "Nothing here.").await;
            None
        }
    }
}

fn query(request: &[u8], path: &str) -> Option<String> {
    let line = std::str::from_utf8(request).ok()?.lines().next()?;
    let target = line.strip_prefix("GET ")?.split(' ').next()?;
    let (asked, query) = target.split_once('?')?;
    let path = if path.is_empty() { "/" } else { path };
    (asked == path).then(|| query.to_owned())
}

async fn answer(stream: &mut TcpStream, status: &str, message: &str) {
    let page = format!(
        "<!doctype html><meta charset=utf-8><title>Kaiser</title>\
         <body style=\"font:16px system-ui;margin:48px\">{message}"
    );
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{page}",
        page.len()
    );
    let _ = stream.write_all(response.as_bytes()).await;
    let _ = stream.shutdown().await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_callback_is_listened_to() {
        let callback = b"GET /callback?code=a&state=b HTTP/1.1\r\nHost: x\r\n\r\n";
        assert_eq!(
            query(callback, "/callback").as_deref(),
            Some("code=a&state=b")
        );
        assert_eq!(
            query(b"GET /?code=a HTTP/1.1\r\n", "").as_deref(),
            Some("code=a")
        );
        assert_eq!(query(b"GET /favicon.ico HTTP/1.1\r\n", "/callback"), None);
        assert_eq!(query(b"GET /other?code=a HTTP/1.1\r\n", "/callback"), None);
        assert_eq!(query(b"POST /?code=a HTTP/1.1\r\n", ""), None);
    }

    async fn visit_with(address: &str, target: String) -> String {
        let mut stream = TcpStream::connect(address).await.unwrap();
        let request = format!("GET {target} HTTP/1.1\r\nHost: x\r\n\r\n");
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut reply = String::new();
        stream.read_to_string(&mut reply).await.unwrap();
        reply
    }

    /// Stands in for the browser: nothing is opened and no service is asked.
    #[tokio::test]
    async fn waits_through_strangers_for_the_answer() {
        let callback = Callback::bind(0, "").await.unwrap();
        let address = callback
            .redirect
            .strip_prefix("http://")
            .unwrap()
            .to_owned();
        let login = Login {
            url: "https://example.invalid/".into(),
            state: "s1".into(),
            verifier: String::new(),
        };
        let waiting = callback.code(&login, "Google", |_| Ok(()));
        let browser = async {
            let icon = visit_with(&address, "/favicon.ico".into()).await;
            assert!(icon.contains("404"));
            let stranger = visit_with(&address, "/?code=x&state=guess".into()).await;
            assert!(stranger.contains("400"));
            visit_with(&address, "/?code=4%2Fabc&state=s1".into()).await
        };
        let signed = async {
            let (code, visit) = waiting.await.unwrap();
            visit.finish("Done").await;
            code
        };
        let (code, page) = tokio::join!(signed, browser);
        assert_eq!(code, "4/abc");
        assert!(page.contains("200 OK") && page.ends_with("Done"));
    }
}
