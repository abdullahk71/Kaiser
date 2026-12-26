//! The `/player` response.

use serde_json::Value;

use crate::model::Stream;
use crate::{Error, Result};

/// The format as a URL that needs nothing more done to it, which not every
/// kind of client is given.
pub fn ready_stream(response: &Value, itag: u32) -> Result<Stream> {
    let status = &response["playabilityStatus"];
    if status["status"].as_str() != Some("OK") {
        let reason = status["reason"].as_str().or(status["status"].as_str());
        return Err(Error::Unplayable(
            reason.unwrap_or("no playability status").to_owned(),
        ));
    }
    let format = response["streamingData"]["adaptiveFormats"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|f| f["itag"].as_u64() == Some(itag.into()))
        .ok_or_else(|| Error::parse(format!("player response has no format {itag}")))?;
    let Some(url) = format["url"].as_str() else {
        return Err(match format["signatureCipher"].as_str() {
            Some(_) => Error::Unplayable("the URL has to be deciphered".into()),
            None => Error::parse(format!("format {itag} has no URL")),
        });
    };
    let length = format["contentLength"]
        .as_str()
        .and_then(|l| l.parse().ok())
        .ok_or_else(|| Error::parse("format has no content length"))?;
    let mime_type = format["mimeType"].as_str().unwrap_or_default();
    Ok(Stream {
        url: url.to_owned(),
        itag,
        container: "m4a".into(),
        codec: mime_type.split('"').nth(1).map(str::to_owned),
        bitrate: format["bitrate"]
            .as_u64()
            .and_then(|b| u32::try_from(b).ok()),
        content_length: Some(length),
        expires_at: super::stream::expiry(url),
        user_agent: None,
    })
}
