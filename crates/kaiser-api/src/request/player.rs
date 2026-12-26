//! Fetching from the URLs `/player` hands out, and covers.

use super::Transport;
use crate::model::{Chunk, Stream};
use crate::{Error, Result, parse};

impl Transport {
    /// Up to `length` bytes of a stream, from `start`.
    pub async fn media(&self, stream: &Stream, start: u64, length: u64) -> Result<Chunk> {
        let last = start.saturating_add(length.max(1) - 1);
        let mut request = self
            .http
            .get(&stream.url)
            .header("Range", format!("bytes={start}-{last}"));
        if let Some(user_agent) = &stream.user_agent {
            request = request.header("User-Agent", user_agent);
        }
        let response = request.send().await?;
        let status = response.status().as_u16();
        let range = response
            .headers()
            .get("Content-Range")
            .and_then(|v| v.to_str().ok())
            .and_then(parse::stream::content_range);
        let (206, Some((first, _, total))) = (status, range) else {
            return Err(Error::Status {
                endpoint: "media",
                status,
                body: String::new(),
            });
        };
        Ok(Chunk {
            bytes: response.bytes().await?.to_vec(),
            start: first,
            total,
        })
    }

    /// A cover, as it is.
    pub async fn picture(&self, url: &str) -> Result<Vec<u8>> {
        let response = self.http.get(url).send().await?.error_for_status()?;
        Ok(response.bytes().await?.to_vec())
    }

    /// Whether the media server hands out the byte at `offset`.
    pub async fn serves_byte(
        &self,
        url: &str,
        offset: u64,
        user_agent: Option<&str>,
    ) -> Result<bool> {
        let mut request = self
            .http
            .get(url)
            .header("Range", format!("bytes={offset}-{offset}"));
        // Some URLs belong to the client they were issued to.
        if let Some(user_agent) = user_agent {
            request = request.header("User-Agent", user_agent);
        }
        Ok(request.send().await?.status().is_success())
    }
}
