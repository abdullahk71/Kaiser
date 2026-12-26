//! Answers of Spotify's Web API.

use serde_json::Value;

use crate::model::{AccountPlaylist, ImportTrack};
use crate::{Error, Result};

/// One page of a list, and the address of the next.
#[derive(Debug)]
pub struct Part<T> {
    pub items: Vec<T>,
    pub next: Option<String>,
}

/// The name to show for the connected account.
pub fn profile(body: &Value) -> Result<String> {
    body["display_name"]
        .as_str()
        .filter(|name| !name.is_empty())
        .or(body["id"].as_str())
        .map(str::to_owned)
        .ok_or_else(|| Error::parse("Spotify profile has no name"))
}

fn part<T>(body: &Value, read: impl Fn(&Value) -> Option<T>) -> Result<Part<T>> {
    let items = body["items"]
        .as_array()
        .ok_or_else(|| Error::parse("Spotify list has no items"))?;
    Ok(Part {
        items: items.iter().filter_map(read).collect(),
        next: body["next"].as_str().map(str::to_owned),
    })
}

pub fn playlists(body: &Value) -> Result<Part<AccountPlaylist>> {
    part(body, |entry| {
        // `items` was called `tracks` until 2026.
        let total = entry["items"]["total"]
            .as_u64()
            .or(entry["tracks"]["total"].as_u64());
        Some(AccountPlaylist {
            id: entry["id"].as_str()?.into(),
            name: entry["name"].as_str()?.into(),
            owner: entry["owner"]["display_name"].as_str().map(str::to_owned),
            songs: total.and_then(|n| u32::try_from(n).ok()),
        })
    })
}

/// The songs of a playlist, or the saved songs.
pub fn tracks(body: &Value) -> Result<Part<ImportTrack>> {
    part(body, |entry| {
        let item = [&entry["item"], &entry["track"]]
            .into_iter()
            .find(|v| v.is_object())?;
        // Playlists can hold podcast episodes too.
        if item["type"].as_str().is_some_and(|t| t != "track") {
            return None;
        }
        Some(ImportTrack {
            title: item["name"].as_str().filter(|t| !t.is_empty())?.into(),
            artists: item["artists"]
                .as_array()?
                .iter()
                .filter_map(|a| a["name"].as_str())
                .filter(|a| !a.is_empty())
                .map(str::to_owned)
                .collect(),
            album: item["album"]["name"].as_str().map(str::to_owned),
            duration_seconds: item["duration_ms"]
                .as_u64()
                .and_then(|ms| u32::try_from((ms + 500) / 1000).ok()),
            ..ImportTrack::default()
        })
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    // Written from Spotify's documented shapes, not recorded from an account.

    #[test]
    fn reads_playlists_under_either_name_for_the_count() {
        let page = playlists(&json!({
            "next": "https://api.spotify.com/v1/me/playlists?offset=50",
            "items": [
                {"id": "a1", "name": "New", "items": {"total": 3}, "owner": {"display_name": "Me"}},
                {"id": "b2", "name": "Old", "tracks": {"total": 7}},
                null,
            ],
        }))
        .unwrap();
        assert_eq!(page.items.len(), 2);
        assert_eq!(
            (page.items[0].songs, page.items[1].songs),
            (Some(3), Some(7))
        );
        assert!(page.next.is_some());
    }

    #[test]
    fn reads_songs_of_playlists_and_of_the_library() {
        let song = json!({
            "type": "track", "name": "One More Time", "duration_ms": 320_357,
            "artists": [{"name": "Daft Punk"}], "album": {"name": "Discovery"},
        });
        let page = tracks(&json!({
            "next": null,
            "items": [
                {"item": song},
                {"track": song},
                {"item": {"type": "episode", "name": "A podcast", "artists": []}},
                {"item": null},
            ],
        }))
        .unwrap();
        assert_eq!(page.items.len(), 2);
        assert_eq!(page.items[0].artists, ["Daft Punk"]);
        assert_eq!(page.items[0].duration_seconds, Some(320));
        assert_eq!(page.items[0].album.as_deref(), Some("Discovery"));
        assert!(page.next.is_none());
    }
}
