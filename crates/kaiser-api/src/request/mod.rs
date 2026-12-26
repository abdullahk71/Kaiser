//! Building and sending requests. Nothing here interprets response bodies.

mod auth;
mod device;
pub(crate) mod oauth;
mod player;
mod queue;
pub mod search;
mod spotify;

pub(crate) use device::DEVICE_AGENT;
pub use device::{Guest, Way};

use std::sync::{Arc, RwLock};
use std::time::Duration;

use reqwest::RequestBuilder;
use reqwest::header::{AUTHORIZATION, COOKIE};
use serde_json::{Value, json};
use tokio::sync::OnceCell;

use crate::{Error, Result, parse};

const BASE_URL: &str = "https://music.youtube.com";
const USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:140.0) Gecko/20100101 Firefox/140.0";
/// Name the YouTube Music web player uses for itself.
const CLIENT_NAME: &str = "WEB_REMIX";
/// The YouTube Music Android app, asked only for timed lyrics.
const MOBILE_CLIENT_NAME: &str = "ANDROID_MUSIC";
const MOBILE_CLIENT_VERSION: &str = "7.21.50";
/// Used only if the version cannot be read from the home page.
const FALLBACK_CLIENT_VERSION: &str = "1.20261213.16.00";

/// Sends InnerTube requests the way the web player does.
#[derive(Debug)]
pub struct Transport {
    http: reqwest::Client,
    session: OnceCell<Session>,
    /// Set while the user has an account connected.
    login: RwLock<Option<Arc<auth::Login>>>,
}

/// What the home page tells a new visitor.
#[derive(Debug)]
struct Session {
    client_version: String,
    visitor_data: Option<String>,
}

impl Transport {
    pub fn new() -> Result<Self> {
        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(20))
            // A connection that is going to be made is made quickly. One that
            // hangs is better given up on and tried again.
            .connect_timeout(Duration::from_secs(6))
            .build()?;
        Ok(Self {
            http,
            session: OnceCell::new(),
            login: RwLock::new(None),
        })
    }

    /// Signs requests with the account `cookie` belongs to, or none. `false`,
    /// changing nothing, when the cookies are not a signed in account's.
    pub(crate) fn set_login(&self, cookie: Option<&str>) -> bool {
        let login = match cookie.map(auth::Login::parse) {
            Some(None) => return false,
            login => login.flatten().map(Arc::new),
        };
        *self.login.write().unwrap_or_else(|e| e.into_inner()) = login;
        true
    }

    fn login(&self) -> Option<Arc<auth::Login>> {
        self.login.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Read from the live home page, once. If that fails, requests still go
    /// out with a fixed version and the next one tries again.
    async fn session(&self) -> Option<&Session> {
        self.session
            .get_or_try_init(|| async {
                let html = self.text(BASE_URL).await?;
                Ok::<_, Error>(Session {
                    client_version: parse::config::client_version(&html)
                        .unwrap_or_else(|| FALLBACK_CLIENT_VERSION.to_owned()),
                    visitor_data: parse::config::visitor_data(&html),
                })
            })
            .await
            .ok()
    }

    async fn text(&self, url: &str) -> Result<String> {
        let response = self
            .http
            .get(url)
            .header("Accept-Language", "en-US,en;q=0.9")
            .send()
            .await?
            .error_for_status()?;
        Ok(response.text().await?)
    }

    /// POST `body` to `/youtubei/v1/{endpoint}`, adding the client context.
    /// `query` is appended to the URL as is, because continuation tokens
    /// arrive already percent-encoded.
    pub(crate) async fn post(
        &self,
        endpoint: &'static str,
        query: &str,
        mut body: Value,
    ) -> Result<Value> {
        let session = self.session().await;
        let visitor = session.and_then(|s| s.visitor_data.as_deref());
        body["context"] = json!({
            "client": {
                "clientName": CLIENT_NAME,
                "clientVersion": session
                    .map_or(FALLBACK_CLIENT_VERSION, |s| s.client_version.as_str()),
                "hl": "en",
                "gl": "US",
            }
        });
        if let Some(visitor) = visitor {
            body["context"]["client"]["visitorData"] = visitor.into();
        }
        let url = format!("{BASE_URL}/youtubei/v1/{endpoint}?prettyPrint=false{query}");
        let mut request = self.http.post(url).header("Origin", BASE_URL).json(&body);
        if let Some(visitor) = visitor {
            request = request.header("X-Goog-Visitor-Id", visitor);
        }
        if let Some(login) = self.login() {
            request = request
                .header(COOKIE, login.cookie.clone())
                .header(AUTHORIZATION, login.authorization(BASE_URL))
                .header("X-Origin", BASE_URL)
                .header("X-Goog-AuthUser", "0");
        }
        read(endpoint, request).await
    }

    /// A lyrics page as the Android app is given it, with a time for each line.
    /// The web player only ever gets plain text.
    pub async fn timed_lyrics(&self, browse_id: &str) -> Result<Value> {
        let body = json!({
            "context": {
                "client": {
                    "clientName": MOBILE_CLIENT_NAME,
                    "clientVersion": MOBILE_CLIENT_VERSION,
                    "hl": "en",
                    "gl": "US",
                }
            },
            "browseId": browse_id,
        });
        let url = format!("{BASE_URL}/youtubei/v1/browse?prettyPrint=false");
        read("browse", self.http.post(url).json(&body)).await
    }
}

async fn read(endpoint: &'static str, request: RequestBuilder) -> Result<Value> {
    let response = request.send().await?;
    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        // Too many requests: either a plain 429, or Google's "Sorry" page.
        if status.as_u16() == 429 || (status.as_u16() == 403 && body.contains("<title>Sorry")) {
            return Err(Error::Throttled);
        }
        return Err(Error::Status {
            endpoint,
            status: status.as_u16(),
            body: body.chars().take(300).collect(),
        });
    }
    Ok(response.json().await?)
}

impl Transport {
    /// The page behind an album, artist or playlist id.
    pub async fn browse(&self, browse_id: &str) -> Result<Value> {
        self.post("browse", "", json!({ "browseId": browse_id }))
            .await
    }

    /// The charts page. YouTube goes by the caller's address for its other
    /// pages, but for this one it takes a country.
    pub async fn charts(&self, country: Option<&str>) -> Result<Value> {
        let mut body = json!({ "browseId": "FEmusic_charts" });
        if let Some(country) = country {
            body["formData"] = json!({ "selectedValues": [country] });
        }
        self.post("browse", "", body).await
    }

    pub async fn browse_continuation(&self, token: &str) -> Result<Value> {
        self.post("browse", "", json!({ "continuation": token }))
            .await
    }
}

impl Transport {
    /// A browse page that takes parameters, such as a mood.
    pub async fn browse_with(&self, browse_id: &str, params: &str) -> Result<Value> {
        let body = json!({ "browseId": browse_id, "params": params });
        self.post("browse", "", body).await
    }

    /// More sections of a browsing page.
    pub async fn feed_continuation(&self, token: &str) -> Result<Value> {
        let query = format!("&ctoken={token}&continuation={token}&type=next");
        self.post("browse", &query, json!({})).await
    }
}
