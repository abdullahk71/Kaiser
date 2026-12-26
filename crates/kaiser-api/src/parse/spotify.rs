//! Spotify's public embed page, which needs no account. It lists at most
//! [`EMBED_LIMIT`] songs.

use serde_json::Value;

use crate::model::{ImportList, ImportTrack};
use crate::{Error, Result};

pub const EMBED_LIMIT: usize = 100;

const DATA_START: &str = r#"<script id="__NEXT_DATA__" type="application/json">"#;

pub fn embed(page: &str) -> Result<ImportList> {
    let json = page
        .split_once(DATA_START)
        .and_then(|(_, rest)| rest.split_once("</script>"))
        .map(|(json, _)| json)
        .ok_or_else(|| Error::parse("Spotify page carries no data"))?;
    let data: Value =
        serde_json::from_str(json).map_err(|e| Error::parse(format!("Spotify page data: {e}")))?;
    let props = &data["props"]["pageProps"];
    if props["status"].as_u64() == Some(404) {
        return Err(Error::Import(
            "Spotify has no public playlist or album at that link".into(),
        ));
    }
    let entity = &props["state"]["data"]["entity"];
    let listed = entity["trackList"]
        .as_array()
        .ok_or_else(|| Error::parse("Spotify page has no track list"))?;
    let tracks = listed.iter().filter_map(track).collect();
    Ok(ImportList {
        name: entity["name"].as_str().unwrap_or("Spotify import").into(),
        tracks,
        truncated: listed.len() >= EMBED_LIMIT,
    })
}

fn track(entry: &Value) -> Option<ImportTrack> {
    // Playlists can hold podcast episodes too.
    if entry["entityType"].as_str().is_some_and(|t| t != "track") {
        return None;
    }
    Some(ImportTrack {
        title: entry["title"].as_str().filter(|t| !t.is_empty())?.into(),
        // Names are joined by a comma and a non-breaking space, so commas
        // inside a name survive.
        artists: entry["subtitle"]
            .as_str()
            .unwrap_or_default()
            .split(",\u{a0}")
            .filter(|a| !a.is_empty())
            .map(str::to_owned)
            .collect(),
        duration_seconds: entry["duration"]
            .as_u64()
            .and_then(|ms| u32::try_from((ms + 500) / 1000).ok()),
        ..ImportTrack::default()
    })
}
