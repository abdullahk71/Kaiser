//! The playlist page and its continuations.

use serde_json::Value;

use super::header::Header;
use super::item::Item;
use super::tree;
use crate::model::{Page, PlaylistDetails, Song};
use crate::{Error, Result};

/// `id` is the playlist id without the `VL` browse prefix.
pub fn details(response: &Value, id: &str) -> Result<PlaylistDetails> {
    let header = Header::find(response)?;
    let shelf = tree::find_first(response, "musicPlaylistShelfRenderer")
        .ok_or_else(|| Error::parse("playlist page has no track list"))?;
    Ok(PlaylistDetails {
        id: id.to_owned(),
        title: header.title()?,
        author: header.author(),
        description: header.description(),
        track_count: header
            .parts("secondSubtitle")
            .iter()
            .find_map(|part| count(part)),
        thumbnails: header.thumbnails(),
        tracks: tracks(&shelf["contents"])?,
    })
}

/// A later page of tracks.
pub fn continuation(response: &Value) -> Result<Page<Song>> {
    let items = tree::find_first(response, "continuationItems")
        .ok_or_else(|| Error::parse("continuation has no tracks"))?;
    tracks(items)
}

fn tracks(contents: &Value) -> Result<Page<Song>> {
    let rows = tree::find_all(contents, "musicResponsiveListItemRenderer");
    let items: Vec<Song> = rows.iter().filter_map(|r| Item::new(r).song()).collect();
    if items.is_empty() && !rows.is_empty() {
        return Err(Error::parse("no playlist tracks could be read"));
    }
    // The last entry, if there is more, is a placeholder that carries a token.
    let continuation = tree::find_first(contents, "continuationItemRenderer")
        .and_then(|item| tree::find_first(item, "continuationCommand"))
        .and_then(|command| command["token"].as_str())
        .map(str::to_owned);
    Ok(Page {
        items,
        continuation,
    })
}

/// `177 tracks` or `1,204 songs` to a number.
fn count(text: &str) -> Option<u32> {
    let (number, unit) = text.split_once(' ')?;
    matches!(unit, "track" | "tracks" | "song" | "songs")
        .then(|| number.replace(',', "").parse().ok())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_track_counts() {
        assert_eq!(count("177 tracks"), Some(177));
        assert_eq!(count("1,204 songs"), Some(1204));
        assert_eq!(count("14M views"), None);
        assert_eq!(count("12 hours"), None);
    }
}
