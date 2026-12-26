//! The "up next" queue that `/next` builds from a song.

use serde_json::Value;

use super::item::{artist_refs, join};
use super::tree::{self, Run};
use crate::model::{AlbumRef, Page, Song};
use crate::{Error, Result};

/// Reads the first page and continuations alike.
pub fn queue(response: &Value) -> Result<Page<Song>> {
    let panel = tree::find_first(response, "playlistPanelContinuation")
        .or_else(|| tree::find_first(response, "playlistPanelRenderer"))
        .ok_or_else(|| Error::parse("response has no queue"))?;
    let rows: Vec<&Value> = panel["contents"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            // A wrapper also holds the video/audio twin, which we skip.
            let wrapped = &entry["playlistPanelVideoWrapperRenderer"]["primaryRenderer"];
            entry
                .get("playlistPanelVideoRenderer")
                .or_else(|| wrapped.get("playlistPanelVideoRenderer"))
        })
        .collect();
    let items: Vec<Song> = rows.iter().filter_map(|row| song(row)).collect();
    if items.is_empty() && !rows.is_empty() {
        return Err(Error::parse("no queue entries could be read"));
    }
    let continuation = tree::find_first(&panel["continuations"], "continuation")
        .and_then(Value::as_str)
        .map(str::to_owned);
    Ok(Page {
        items,
        continuation,
    })
}

fn song(row: &Value) -> Option<Song> {
    let title = join(&tree::runs(&row["title"]));
    // "Artists • Album • 2013", or "Artist • 927M views • 5M likes" for videos.
    let byline: Vec<Run> = tree::runs(&row["longBylineText"]);
    let mut groups = byline.split(|r| r.text == " \u{2022} ");
    let artists = groups.next().map(artist_refs).unwrap_or_default();
    let mut album = None;
    let mut plays = None;
    for group in groups {
        let album_run = group
            .iter()
            .find(|r| r.page_type.as_deref() == Some("MUSIC_PAGE_TYPE_ALBUM"));
        if let Some(run) = album_run {
            album = run.browse_id.clone().map(|id| AlbumRef {
                name: run.text.clone(),
                id,
            });
        } else if join(group).ends_with(" views") {
            plays = Some(join(group));
        }
    }
    Some(Song {
        video_id: row["videoId"].as_str()?.to_owned(),
        title: (!title.is_empty()).then_some(title)?,
        artists,
        album,
        duration_seconds: tree::duration(&join(&tree::runs(&row["lengthText"]))),
        plays,
        explicit: tree::find_all(&row["badges"], "iconType")
            .iter()
            .any(|v| v.as_str() == Some("MUSIC_EXPLICIT_BADGE")),
        available: true,
        thumbnails: tree::thumbnails(&row["thumbnail"]),
    })
}
