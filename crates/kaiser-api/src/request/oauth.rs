//! Requests to services the user signs in to with OAuth: Spotify, and Google
//! for the YouTube Data API. The answers are read in `parse`.

use reqwest::header::{CONTENT_TYPE, RETRY_AFTER};
use serde_json::Value;

use super::Transport;
use crate::{Error, Result};

/// What came back, whether it was good news or not.
pub(crate) struct Reply {
    pub status: u16,
    /// Seconds the service asks to be left alone for.
    pub retry_after: Option<u64>,
    /// `Null` when the body was not JSON.
    pub body: Value,
}

impl Transport {
    /// `form` is already encoded as `a=b&c=d`.
    pub(crate) async fn oauth_post(&self, url: &'static str, form: String) -> Result<Reply> {
        let request = self
            .http
            .post(url)
            .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(form);
        reply(request.send().await?).await
    }

    /// The token goes to addresses below `api` and nowhere else, also when the
    /// address is one that came back in an answer.
    pub(crate) async fn oauth_get(&self, api: &str, url: &str, access: &str) -> Result<Reply> {
        if !url.starts_with(&format!("{api}/")) {
            return Err(Error::parse("an address outside the service's API"));
        }
        reply(self.http.get(url).bearer_auth(access).send().await?).await
    }
}

async fn reply(response: reqwest::Response) -> Result<Reply> {
    let status = response.status().as_u16();
    let retry_after = response
        .headers()
        .get(RETRY_AFTER)
        .and_then(|v| v.to_str().ok()?.parse().ok());
    let body = response.json().await.unwrap_or(Value::Null);
    Ok(Reply {
        status,
        retry_after,
        body,
    })
}
