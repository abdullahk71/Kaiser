//! The artist page.

use serde_json::Value;

use super::item::{Item, join};
use super::tree;
use super::two_row::Card;
use crate::model::{Artist, ArtistDetails, ArtistRef};
use crate::{Error, Result};

/// `id` is the channel id that was requested.
pub fn details(response: &Value, id: &str) -> Result<ArtistDetails> {
    let header = tree::find_first(response, "musicImmersiveHeaderRenderer")
        .or_else(|| tree::find_first(response, "musicVisualHeaderRenderer"))
        .ok_or_else(|| Error::parse("artist page has no header"))?;
    let text = |value: &Value| {
        let text = join(&tree::runs(value));
        (!text.is_empty()).then_some(text)
    };
    let artist = Artist {
        id: id.to_owned(),
        name: text(&header["title"]).ok_or_else(|| Error::parse("artist has no name"))?,
        audience: text(&header["monthlyListenerCount"]),
        thumbnails: tree::thumbnails(&header["thumbnail"]),
    };

    // "Top songs" is the only plain list on the page.
    let shelf = tree::find_first(response, "musicShelfRenderer");
    let top_songs = shelf
        .map(|s| tree::find_all(s, "musicResponsiveListItemRenderer"))
        .unwrap_or_default()
        .into_iter()
        .filter_map(|row| Item::new(row).song())
        .collect();
    let songs_playlist_id = shelf
        .and_then(|s| s["bottomEndpoint"]["browseEndpoint"]["browseId"].as_str())
        .map(|browse_id| browse_id.trim_start_matches("VL").to_owned());

    let mut albums = Vec::new();
    let mut singles = Vec::new();
    let mut related = Vec::new();
    for carousel in tree::find_all(response, "musicCarouselShelfRenderer") {
        let heading = &carousel["header"]["musicCarouselShelfBasicHeaderRenderer"]["title"];
        // Titles are English because requests ask for `hl=en`.
        let heading = join(&tree::runs(heading));
        for renderer in tree::find_all(carousel, "musicTwoRowItemRenderer") {
            let card = Card::new(renderer);
            match card.page_type() {
                Some("MUSIC_PAGE_TYPE_ARTIST") => related.extend(card.artist()),
                Some("MUSIC_PAGE_TYPE_ALBUM") if heading.starts_with("Albums") => {
                    // These cards show only a year; the heading gives the kind.
                    albums.extend(card.album().map(|mut album| {
                        album.kind.get_or_insert_with(|| "Album".to_owned());
                        album
                    }));
                }
                Some("MUSIC_PAGE_TYPE_ALBUM") if heading.starts_with("Singles") => {
                    singles.extend(card.album());
                }
                _ => {}
            }
        }
    }
    let own = ArtistRef {
        name: artist.name.clone(),
        id: Some(artist.id.clone()),
    };
    for album in albums.iter_mut().chain(&mut singles) {
        album.artists = vec![own.clone()];
    }

    Ok(ArtistDetails {
        artist,
        description: text(&header["description"]),
        subscribers: text(
            &header["subscriptionButton"]["subscribeButtonRenderer"]["subscriberCountText"],
        ),
        top_songs,
        songs_playlist_id,
        albums,
        singles,
        related,
    })
}
