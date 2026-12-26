//! Preparing real responses for `tests/fixtures`.

use reqwest::Url;
use serde_json::Value;

/// Keys that identify this visitor or session, or are only used for logging.
const DROPPED_KEYS: &[&str] = &[
    "responseContext",
    "trackingParams",
    "clickTrackingParams",
    "loggingContext",
    "loggingDirectives",
    "serviceTrackingParams",
    "visitorData",
    // Opaque per-session tokens.
    "feedbackToken",
    "feedbackTokens",
    "contextParams",
    // Context menus and screen reader labels: large, and never read.
    "menu",
    "accessibility",
    "accessibilityData",
    "accessibilityPlayData",
    "accessibilityPauseData",
];

/// The only parts of a `/player` response the parser reads. The rest is
/// playback tracking and advertising.
const PLAYER_KEYS: &[&str] = &["playabilityStatus", "streamingData", "videoDetails"];

/// Media URL parameters that say nothing about who asked.
const KEPT_PARAMETERS: &[&str] = &["expire", "itag", "mime", "dur", "c"];

/// Remove identifiers so that a captured response can be committed.
pub fn scrub(value: &mut Value) {
    if let Value::Object(map) = value
        && map.contains_key("playabilityStatus")
    {
        map.retain(|key, _| PLAYER_KEYS.contains(&key.as_str()));
    }
    walk(value);
}

fn walk(value: &mut Value) {
    match value {
        Value::Object(map) => {
            map.retain(|key, _| !DROPPED_KEYS.contains(&key.as_str()));
            for (key, child) in map.iter_mut() {
                match child {
                    Value::String(text) if key == "signatureCipher" => {
                        *text = redact_cipher(text);
                    }
                    // Media URLs carry the requester's IP address.
                    Value::String(text) if text.contains(".googlevideo.com/") => {
                        *text = redact_media_url(text);
                    }
                    _ => walk(child),
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(walk),
        _ => {}
    }
}

fn redact_media_url(url: &str) -> String {
    let mut clean = Url::parse("https://example.googlevideo.invalid/videoplayback")
        .expect("constant URL is valid");
    if let Ok(url) = Url::parse(url) {
        let mut query = clean.query_pairs_mut();
        for (key, value) in url.query_pairs() {
            let kept = KEPT_PARAMETERS.contains(&key.as_ref());
            query.append_pair(&key, if kept { &value } else { "REDACTED" });
        }
    }
    clean.into()
}

fn redact_cipher(cipher: &str) -> String {
    let Ok(parsed) = Url::parse(&format!("https://cipher.invalid/?{cipher}")) else {
        return "REDACTED".into();
    };
    let mut clean = Url::parse("https://cipher.invalid/").expect("constant URL is valid");
    {
        let mut query = clean.query_pairs_mut();
        for (key, value) in parsed.query_pairs() {
            let value = match key.as_ref() {
                "sp" => value.into_owned(),
                "url" => redact_media_url(&value),
                _ => "REDACTED".into(),
            };
            query.append_pair(&key, &value);
        }
    }
    clean.query().unwrap_or_default().to_owned()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn removes_identifiers_at_any_depth() {
        let mut value = json!({
            "responseContext": {"visitorData": "abc"},
            "contents": [{"trackingParams": "x", "title": "kept"}],
        });
        scrub(&mut value);
        assert_eq!(value, json!({"contents": [{"title": "kept"}]}));
    }

    #[test]
    fn removes_addresses_and_signatures_from_media_urls() {
        let url = "https://r1.googlevideo.com/videoplayback?expire=1&ip=203.0.113.7&itag=140";
        let cipher = "s=SECRET&sp=sig&url=https%3A%2F%2Fr1.googlevideo.com%2Fvideoplayback%3Fip%3D203.0.113.7";
        let mut value = json!({
            "playabilityStatus": {"status": "OK"},
            "playbackTracking": {"id": "SECRET"},
            "streamingData": {"adaptiveFormats": [{"url": url}, {"signatureCipher": cipher}]},
        });
        scrub(&mut value);
        let text = value.to_string();
        assert!(!text.contains("203.0.113.7"), "{text}");
        assert!(!text.contains("SECRET"), "{text}");
        assert!(text.contains("expire=1") && text.contains("itag=140"));
    }
}
