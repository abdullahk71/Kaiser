//! Files a listener can download from somewhere else: CSV (Google Takeout,
//! playlist exporter tools) and Spotify's own account-data JSON.

use serde_json::Value;

use crate::model::{ImportList, ImportTrack};
use crate::{Error, Result};

/// `file_name` names the playlist when the file does not.
pub fn lists(file_name: &str, text: &str) -> Result<Vec<ImportList>> {
    let text = text.trim_start_matches('\u{feff}');
    let name = file_name
        .rsplit_once('.')
        .map_or(file_name, |(stem, _)| stem);
    let lists = if text.trim_start().starts_with('{') {
        json(text)?
    } else {
        csv(name, text)?
    };
    if lists.iter().all(|l| l.tracks.is_empty()) {
        return Err(Error::Import("no songs found in that file".into()));
    }
    Ok(lists)
}

fn json(text: &str) -> Result<Vec<ImportList>> {
    let data: Value = serde_json::from_str(text)
        .map_err(|e| Error::Import(format!("that JSON file is damaged: {e}")))?;
    let field = |v: &Value, key: &str| v[key].as_str().filter(|s| !s.is_empty()).map(str::to_owned);
    let track = |title: Option<String>, artist: Option<String>, album: Option<String>| {
        Some(ImportTrack {
            title: title?,
            artists: artist.into_iter().collect(),
            album,
            ..ImportTrack::default()
        })
    };
    // `Playlist1.json`
    if let Some(playlists) = data["playlists"].as_array() {
        return Ok(playlists
            .iter()
            .map(|p| ImportList {
                name: field(p, "name").unwrap_or_else(|| "Spotify playlist".into()),
                tracks: p["items"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|item| {
                        let t = &item["track"];
                        track(
                            field(t, "trackName"),
                            field(t, "artistName"),
                            field(t, "albumName"),
                        )
                    })
                    .collect(),
                truncated: false,
            })
            .filter(|l| !l.tracks.is_empty())
            .collect());
    }
    // `YourLibrary.json`
    if let Some(liked) = data["tracks"].as_array() {
        return Ok(vec![ImportList {
            name: "Spotify Liked Songs".into(),
            tracks: liked
                .iter()
                .filter_map(|t| track(field(t, "track"), field(t, "artist"), field(t, "album")))
                .collect(),
            truncated: false,
        }]);
    }
    Err(Error::Import(
        "that JSON file is not a Spotify playlist or library export".into(),
    ))
}

fn csv(name: &str, text: &str) -> Result<Vec<ImportList>> {
    let rows = rows(text);
    // Some exports put a short preamble above the header, and it can have a
    // "Title" of its own. A video id column is the surer sign.
    let headers: Vec<(usize, Columns)> = rows
        .iter()
        .take(20)
        .enumerate()
        .filter_map(|(i, row)| Columns::read(row).map(|c| (i, c)))
        .collect();
    let best = headers
        .iter()
        .position(|(_, c)| c.video.is_some())
        .unwrap_or(0);
    let (at, columns) = headers
        .into_iter()
        .nth(best)
        .ok_or_else(|| Error::Import("that file has no song title or video id column".into()))?;

    let mut lists: Vec<ImportList> = Vec::new();
    for row in &rows[at + 1..] {
        let cell = |column: Option<usize>| {
            column
                .and_then(|i| row.get(i))
                .map(|c| c.trim())
                .filter(|c| !c.is_empty())
        };
        let title = cell(columns.title);
        let video_id = cell(columns.video);
        if title.is_none() && video_id.is_none() {
            continue;
        }
        let track = ImportTrack {
            title: title.unwrap_or_default().into(),
            artists: columns
                .artists
                .iter()
                .filter_map(|&i| cell(Some(i)))
                .flat_map(|names| names.split([';', ',']))
                .map(str::trim)
                .filter(|a| !a.is_empty())
                .map(str::to_owned)
                .collect(),
            album: cell(columns.album).map(str::to_owned),
            duration_seconds: cell(columns.duration).and_then(seconds),
            video_id: video_id.map(str::to_owned),
            song: None,
        };
        let list_name = cell(columns.playlist).unwrap_or(name);
        match lists.iter_mut().find(|l| l.name == list_name) {
            Some(list) => list.tracks.push(track),
            None => lists.push(ImportList {
                name: list_name.into(),
                tracks: vec![track],
                truncated: false,
            }),
        }
    }
    Ok(lists)
}

/// Where each thing we want sits in a row.
struct Columns {
    title: Option<usize>,
    video: Option<usize>,
    album: Option<usize>,
    duration: Option<usize>,
    playlist: Option<usize>,
    artists: Vec<usize>,
}

impl Columns {
    fn read(header: &[String]) -> Option<Self> {
        let header: Vec<String> = header.iter().map(|h| h.trim().to_lowercase()).collect();
        let find = |names: &[&str]| {
            names
                .iter()
                .find_map(|name| header.iter().position(|h| h == name))
        };
        let columns = Self {
            title: find(&["track name", "song title", "title", "track", "song"]),
            video: find(&["video id", "videoid", "video_id"]),
            album: find(&["album name", "album title", "album"]),
            duration: find(&[
                "track duration (ms)",
                "duration (ms)",
                "duration_ms",
                "duration",
            ]),
            playlist: find(&["playlist name", "playlist"]),
            artists: header
                .iter()
                .enumerate()
                .filter(|(_, h)| {
                    matches!(
                        h.as_str(),
                        "artist" | "artists" | "artist name(s)" | "artist names"
                    ) || h
                        .strip_prefix("artist name")
                        .is_some_and(|rest| rest.trim().parse::<u8>().is_ok() || rest.is_empty())
                })
                .map(|(i, _)| i)
                .collect(),
        };
        (columns.title.is_some() || columns.video.is_some()).then_some(columns)
    }
}

/// Milliseconds, seconds or `m:ss`.
fn seconds(text: &str) -> Option<u32> {
    if text.contains(':') {
        return text.split(':').try_fold(0u32, |total, part| {
            Some(total * 60 + part.parse::<u32>().ok()?)
        });
    }
    let number: u64 = text.parse().ok()?;
    let seconds = if number > 10_000 {
        (number + 500) / 1000
    } else {
        number
    };
    u32::try_from(seconds).ok()
}

/// Comma separated values, with quoted fields that may hold commas, quotes
/// (doubled) and line breaks.
fn rows(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                field.push('"');
            }
            '"' if quoted => quoted = false,
            '"' if field.is_empty() => quoted = true,
            ',' if !quoted => row.push(std::mem::take(&mut field)),
            '\n' if !quoted => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            '\r' if !quoted => {}
            _ => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}
