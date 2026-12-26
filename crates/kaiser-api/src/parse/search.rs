//! Filtered search results, first page and continuations.

use serde_json::Value;

use super::item::{Item, artist_refs, join};
use super::tree;
use crate::model::{Album, Artist, Page, Song};
use crate::{Error, Result};

pub fn songs(response: &Value) -> Result<Page<Song>> {
    page(response, |item| item.song())
}

pub fn artists(response: &Value) -> Result<Page<Artist>> {
    page(response, |item| {
        Some(Artist {
            id: item.browse_id()?,
            name: item.title()?,
            // Column 1 reads "Artist • 75.7M monthly audience".
            audience: item.groups(1).get(1).map(|g| join(g)),
            thumbnails: item.thumbnails(),
        })
    })
}

pub fn albums(response: &Value) -> Result<Page<Album>> {
    page(response, |item| {
        // Column 1 reads "Album • Daft Punk • 2013".
        let groups = item.groups(1);
        let year = groups.last().and_then(|g| g[0].text.parse().ok());
        let artists_end = groups.len() - usize::from(year.is_some());
        Some(Album {
            id: item.browse_id()?,
            title: item.title()?,
            kind: groups.first().map(|g| join(g)),
            artists: groups
                .get(1..artists_end)
                .into_iter()
                .flatten()
                .flat_map(|g| artist_refs(g))
                .collect(),
            year,
            playlist_id: item.overlay_playlist_id(),
            explicit: item.explicit(),
            thumbnails: item.thumbnails(),
        })
    })
}

fn page<T>(response: &Value, read: impl Fn(&Item) -> Option<T>) -> Result<Page<T>> {
    let shelf = tree::find_first(response, "musicShelfContinuation")
        .or_else(|| tree::find_first(response, "musicShelfRenderer"));
    let Some(shelf) = shelf else {
        // A search without matches carries a message instead of a shelf.
        if tree::find_first(response, "messageRenderer").is_some() {
            return Ok(Page {
                items: Vec::new(),
                continuation: None,
            });
        }
        return Err(Error::parse("search response has no result shelf"));
    };
    let rows = tree::find_all(shelf, "musicResponsiveListItemRenderer");
    let items: Vec<T> = rows.iter().filter_map(|r| read(&Item::new(r))).collect();
    if items.is_empty() && !rows.is_empty() {
        return Err(Error::parse(format!(
            "none of the {} search results could be read",
            rows.len()
        )));
    }
    let continuation = tree::find_first(&shelf["continuations"], "continuation")
        .and_then(Value::as_str)
        .map(str::to_owned);
    Ok(Page {
        items,
        continuation,
    })
}
