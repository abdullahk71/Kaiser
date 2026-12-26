//! The one request that goes to Spotify: the page other sites use to embed a
//! playlist. No account, cookie or token is sent.

use super::Transport;
use crate::{Error, Result};

impl Transport {
    /// `kind` is `playlist` or `album`.
    pub async fn spotify_embed(&self, kind: &str, id: &str) -> Result<String> {
        let response = self
            .http
            .get(format!("https://open.spotify.com/embed/{kind}/{id}"))
            .send()
            .await?;
        let status = response.status();
        if !status.is_success() {
            return Err(Error::Status {
                endpoint: "Spotify embed",
                status: status.as_u16(),
                body: String::new(),
            });
        }
        Ok(response.text().await?)
    }
}
