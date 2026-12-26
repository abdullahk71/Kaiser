//! The album page.

use serde_json::Value;

use super::header::Header;
use super::item::Item;
use super::tree;
use crate::model::{Album, AlbumDetails, AlbumRef, Song};
use crate::{Error, Result};

/// `id` is the browse id that was requested; the page does not repeat it.
pub fn details(response: &Value, id: &str) -> Result<AlbumDetails> {
    let header = Header::find(response)?;
    let subtitle = header.parts("subtitle");
    let year = subtitle.last().and_then(|part| part.parse().ok());
    let album = Album {
        id: id.to_owned(),
        title: header.title()?,
        kind: subtitle.first().cloned(),
        artists: header.artists(),
        year,
        playlist_id: header.play_playlist_id(),
        explicit: false,
        thumbnails: header.thumbnails(),
    };

    let shelf = tree::find_first(response, "musicShelfRenderer")
        .ok_or_else(|| Error::parse("album page has no track list"))?;
    let mut tracks: Vec<Song> = tree::find_all(shelf, "musicResponsiveListItemRenderer")
        .into_iter()
        .filter_map(|row| Item::new(row).song())
        .collect();
    if tracks.is_empty() {
        return Err(Error::parse("no album tracks could be read"));
    }
    // Rows leave out what the header already says.
    let this_album = AlbumRef {
        name: album.title.clone(),
        id: album.id.clone(),
    };
    for track in &mut tracks {
        if track.artists.is_empty() {
            track.artists = album.artists.clone();
        }
        if track.thumbnails.is_empty() {
            track.thumbnails = album.thumbnails.clone();
        }
        track.album = Some(this_album.clone());
    }

    Ok(AlbumDetails {
        album: Album {
            explicit: tracks.iter().any(|t| t.explicit),
            ..album
        },
        description: header.description(),
        duration: header.parts("secondSubtitle").pop(),
        tracks,
    })
}
