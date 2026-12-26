//! Answers of the YouTube Data API v3.

use serde_json::Value;

use crate::model::{AccountInfo, AccountPlaylist, ArtistRef, Song, Thumbnail};
use crate::{Error, Result};

/// The video category Music.
const MUSIC: &str = "10";

/// One page of a list, and the token of the next.
#[derive(Debug)]
pub struct Part<T> {
    pub items: Vec<T>,
    pub next: Option<String>,
}

fn part<T>(body: &Value, read: impl Fn(&Value) -> Option<T>) -> Result<Part<T>> {
    let items = body["items"]
        .as_array()
        .ok_or_else(|| Error::parse("YouTube list has no items"))?;
    Ok(Part {
        items: items.iter().filter_map(read).collect(),
        next: body["nextPageToken"].as_str().map(str::to_owned),
    })
}

fn thumbnails(value: &Value) -> Vec<Thumbnail> {
    let dimension = |v: &Value| v.as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(0);
    ["default", "medium", "high"]
        .iter()
        .filter_map(|size| {
            let picture = &value[size];
            Some(Thumbnail {
                url: picture["url"].as_str()?.to_owned(),
                width: dimension(&picture["width"]),
                height: dimension(&picture["height"]),
            })
        })
        .collect()
}

/// The signed in user's channel, which names the account.
pub fn channel(body: &Value) -> Result<AccountInfo> {
    let snippet = &body["items"][0]["snippet"];
    Ok(AccountInfo {
        name: snippet["title"]
            .as_str()
            .ok_or_else(|| Error::Account("that Google account has no YouTube channel".into()))?
            .into(),
        photo: thumbnails(&snippet["thumbnails"]),
    })
}

pub fn playlists(body: &Value) -> Result<Part<AccountPlaylist>> {
    part(body, |entry| {
        Some(AccountPlaylist {
            id: entry["id"].as_str()?.into(),
            name: entry["snippet"]["title"].as_str()?.into(),
            owner: None,
            songs: entry["contentDetails"]["itemCount"]
                .as_u64()
                .and_then(|n| u32::try_from(n).ok()),
        })
    })
}

/// The video ids of a playlist's entries.
pub fn entries(body: &Value) -> Result<Part<String>> {
    part(body, |entry| {
        entry["contentDetails"]["videoId"]
            .as_str()
            .map(str::to_owned)
    })
}

/// Videos as songs. With `music_only`, those of other categories are left out.
pub fn videos(body: &Value, music_only: bool) -> Result<Part<Song>> {
    part(body, |video| {
        let snippet = &video["snippet"];
        if music_only && snippet["categoryId"] != MUSIC {
            return None;
        }
        let channel = snippet["channelTitle"].as_str().unwrap_or_default();
        // Channels YouTube makes for an artist are called "Name - Topic".
        let artist = channel.strip_suffix(" - Topic").unwrap_or(channel);
        Some(Song {
            video_id: video["id"].as_str()?.into(),
            title: snippet["title"].as_str()?.into(),
            artists: (!artist.is_empty())
                .then(|| ArtistRef {
                    name: artist.into(),
                    id: None,
                })
                .into_iter()
                .collect(),
            album: None,
            duration_seconds: video["contentDetails"]["duration"]
                .as_str()
                .and_then(seconds),
            plays: None,
            explicit: false,
            available: true,
            thumbnails: thumbnails(&snippet["thumbnails"]),
        })
    })
}

/// An ISO 8601 duration such as `PT4M13S` or `P1DT2H`.
fn seconds(text: &str) -> Option<u32> {
    let mut total: u32 = 0;
    let mut number = String::new();
    for c in text.strip_prefix('P')?.chars() {
        if c.is_ascii_digit() {
            number.push(c);
            continue;
        }
        let unit = match c {
            'T' => continue,
            'D' => 86_400,
            'H' => 3600,
            'M' => 60,
            'S' => 1,
            _ => return None,
        };
        let value: u32 = std::mem::take(&mut number).parse().ok()?;
        total = total.checked_add(value.checked_mul(unit)?)?;
    }
    // Live streams are given no length.
    (total > 0).then_some(total)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    // Written from the documented shapes, not recorded from an account.

    #[test]
    fn reads_durations() {
        assert_eq!(seconds("PT4M13S"), Some(253));
        assert_eq!(seconds("PT1H2S"), Some(3602));
        assert_eq!(seconds("P1DT1M"), Some(86_460));
        assert_eq!(seconds("P0D"), None);
        assert_eq!(seconds("4:13"), None);
    }

    #[test]
    fn reads_liked_videos_as_songs_leaving_out_what_is_not_music() {
        let video = |id: &str, category: &str| {
            json!({
                "id": id,
                "snippet": {
                    "title": "Get Lucky", "channelTitle": "Daft Punk - Topic", "categoryId": category,
                    "thumbnails": {"medium": {"url": "https://i.ytimg.com/a.jpg", "width": 320, "height": 180}},
                },
                "contentDetails": {"duration": "PT6M9S"},
            })
        };
        let body = json!({"items": [video("aaa", "10"), video("bbb", "24")], "nextPageToken": "n"});
        let page = videos(&body, true).unwrap();
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.items[0].artists[0].name, "Daft Punk");
        assert_eq!(page.items[0].duration_seconds, Some(369));
        assert_eq!(page.items[0].thumbnails.len(), 1);
        assert_eq!(page.next.as_deref(), Some("n"));
        assert_eq!(videos(&body, false).unwrap().items.len(), 2);
    }

    #[test]
    fn reads_the_channel_playlists_and_entries() {
        let account = channel(&json!({"items": [{"snippet": {"title": "Me"}}]})).unwrap();
        assert_eq!(account.name, "Me");
        assert!(channel(&json!({"pageInfo": {"totalResults": 0}})).is_err());

        let lists = playlists(&json!({"items": [
            {"id": "PL1", "snippet": {"title": "Gym"}, "contentDetails": {"itemCount": 4}},
        ]}))
        .unwrap();
        assert_eq!(
            (lists.items[0].id.as_str(), lists.items[0].songs),
            ("PL1", Some(4))
        );

        let ids = entries(&json!({"items": [{"contentDetails": {"videoId": "v1"}}, {}]})).unwrap();
        assert_eq!(ids.items, ["v1"]);
    }
}
