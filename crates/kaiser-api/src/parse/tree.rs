//! Small helpers for walking InnerTube's deeply nested JSON.

use serde_json::Value;

use crate::model::Thumbnail;

/// Every value stored under `key`, at any depth, without looking inside a match.
pub fn find_all<'a>(value: &'a Value, key: &str) -> Vec<&'a Value> {
    fn walk<'a>(value: &'a Value, key: &str, found: &mut Vec<&'a Value>) {
        match value {
            Value::Object(map) => {
                for (name, child) in map {
                    if name == key {
                        found.push(child);
                    } else {
                        walk(child, key, found);
                    }
                }
            }
            Value::Array(items) => items.iter().for_each(|item| walk(item, key, found)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    walk(value, key, &mut found);
    found
}

pub fn find_first<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    find_all(value, key).into_iter().next()
}

/// One piece of a formatted text, with whatever it links to.
#[derive(Debug, Clone, Default)]
pub struct Run {
    pub text: String,
    pub browse_id: Option<String>,
    pub page_type: Option<String>,
    pub video_id: Option<String>,
}

/// Read the `runs` of a text object such as `{"runs": [...]}`.
pub fn runs(text: &Value) -> Vec<Run> {
    let Some(runs) = text["runs"].as_array() else {
        return Vec::new();
    };
    runs.iter()
        .map(|run| {
            let endpoint = &run["navigationEndpoint"];
            let browse = &endpoint["browseEndpoint"];
            let string = |v: &Value| v.as_str().map(str::to_owned);
            Run {
                text: string(&run["text"]).unwrap_or_default(),
                browse_id: string(&browse["browseId"]),
                page_type: string(
                    &browse["browseEndpointContextSupportedConfigs"]
                        ["browseEndpointContextMusicConfig"]["pageType"],
                ),
                video_id: string(&endpoint["watchEndpoint"]["videoId"]),
            }
        })
        .collect()
}

/// The first `thumbnails` array found under `value`.
pub fn thumbnails(value: &Value) -> Vec<Thumbnail> {
    let Some(list) = find_first(value, "thumbnails").and_then(Value::as_array) else {
        return Vec::new();
    };
    let dimension = |v: &Value| v.as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(0);
    list.iter()
        .filter_map(|t| {
            Some(Thumbnail {
                url: t["url"].as_str()?.to_owned(),
                width: dimension(&t["width"]),
                height: dimension(&t["height"]),
            })
        })
        .collect()
}

/// `5:38` or `1:02:03` to seconds.
pub fn duration(text: &str) -> Option<u32> {
    let parts: Vec<&str> = text.trim().split(':').collect();
    if !(2..=3).contains(&parts.len()) {
        return None;
    }
    parts.iter().try_fold(0u32, |total, part| {
        let part: u32 = part.parse().ok()?;
        total.checked_mul(60)?.checked_add(part)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_durations() {
        assert_eq!(duration("5:38"), Some(338));
        assert_eq!(duration("1:02:03"), Some(3723));
        assert_eq!(duration("2013"), None);
        assert_eq!(duration("a:bc"), None);
    }
}
