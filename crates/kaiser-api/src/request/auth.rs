//! What a signed in web player adds to its requests: the browser's cookies for
//! music.youtube.com, and a time stamped hash of one of them.
//!
//! The cookies open the whole account. They go to music.youtube.com with
//! `youtubei` requests and nowhere else, and are never printed.

use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use reqwest::header::HeaderValue;
use sha1::{Digest, Sha1};

pub(crate) struct Login {
    pub cookie: HeaderValue,
    secret: String,
}

impl Login {
    /// From a `Cookie` header. `None` when it is not a signed in one.
    pub fn parse(cookie: &str) -> Option<Self> {
        let cookie = cookie.trim();
        let value = |name: &str| {
            cookie
                .split(';')
                .filter_map(|pair| pair.trim().split_once('='))
                .find(|(key, value)| *key == name && !value.is_empty())
                .map(|(_, value)| value.to_owned())
        };
        let secret = value("SAPISID").or_else(|| value("__Secure-3PAPISID"))?;
        // Refuses line breaks, which would smuggle in other headers.
        let mut cookie = HeaderValue::from_str(cookie).ok()?;
        cookie.set_sensitive(true);
        Some(Self { cookie, secret })
    }

    /// The `Authorization` header for a request made now to `origin`.
    pub fn authorization(&self, origin: &str) -> HeaderValue {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let mut value = HeaderValue::from_str(&self.hash(now, origin))
            .expect("digits and hex make a header value");
        value.set_sensitive(true);
        value
    }

    fn hash(&self, at: u64, origin: &str) -> String {
        let digest = Sha1::digest(format!("{at} {} {origin}", self.secret));
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        format!("SAPISIDHASH {at}_{hex}")
    }
}

impl fmt::Debug for Login {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Login(..)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_only_signed_in_cookies() {
        assert!(Login::parse("VISITOR_INFO1_LIVE=abc; PREF=x").is_none());
        assert!(Login::parse("SAPISID=; SID=1").is_none());
        assert!(Login::parse("SAPISID=abc\r\nX-Evil: 1").is_none());
        assert!(Login::parse(" SID=1; __Secure-3PAPISID=abc/def ").is_some());
    }

    #[test]
    fn hashes_time_secret_and_origin() {
        let login = Login::parse("SAPISID=secret").unwrap();
        // sha1 of "1700000000 secret https://music.youtube.com"
        assert_eq!(
            login.hash(1_700_000_000, "https://music.youtube.com"),
            "SAPISIDHASH 1700000000_d2a0deeb95ea263a68778d9e9ac8840dce59d800"
        );
        assert!(!format!("{login:?}").contains("secret"));
    }
}
