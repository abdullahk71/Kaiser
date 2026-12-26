//! Album, artist and playlist pages.

mod common;

use common::fixture;
use kaiser_api::parse::{album, artist, playlist};
use serde_json::json;

#[test]
fn album_page() {
    let page = album::details(&fixture("album.json"), "MPREb_K8qWMWVqXGi").unwrap();
    assert_eq!(page.album.title, "Random Access Memories");
    assert_eq!(page.album.kind.as_deref(), Some("Album"));
    assert_eq!(page.album.year, Some(2013));
    assert_eq!(page.album.artists[0].name, "Daft Punk");
    assert_eq!(
        page.album.playlist_id.as_deref(),
        Some("OLAK5uy_kNhM2yaBTOVwrcZJepB1C9P3-n5_Sfy5c")
    );
    assert_eq!(page.duration.as_deref(), Some("1 hour, 14 minutes"));
    assert!(
        page.description
            .unwrap()
            .starts_with("Random Access Memories is")
    );

    assert_eq!(page.tracks.len(), 13);
    let first = &page.tracks[0];
    assert_eq!(first.video_id, "IluRBvnYMoY");
    assert_eq!(first.title, "Give Life Back to Music");
    assert_eq!(first.duration_seconds, Some(276));
    assert_eq!(first.plays.as_deref(), Some("55M plays"));
    // Filled in from the header.
    assert_eq!(first.album.as_ref().unwrap().id, "MPREb_K8qWMWVqXGi");
    assert!(page.tracks.iter().all(|t| !t.artists.is_empty()));
    assert!(page.tracks.iter().all(|t| !t.thumbnails.is_empty()));
}

#[test]
fn artist_page() {
    let page = artist::details(&fixture("artist.json"), "UCRr1xG_2WIDs18a6cIiCxeA").unwrap();
    assert_eq!(page.artist.name, "Daft Punk");
    assert_eq!(
        page.artist.audience.as_deref(),
        Some("75.7M monthly audience")
    );
    assert_eq!(page.subscribers.as_deref(), Some("7.24M"));
    assert!(page.description.is_some());

    assert_eq!(page.top_songs.len(), 5);
    assert_eq!(page.top_songs[0].video_id, "khnokW3Mw24");
    assert_eq!(page.top_songs[0].plays.as_deref(), Some("1.2B plays"));
    assert_eq!(
        page.top_songs[0].album.as_ref().unwrap().name,
        "Random Access Memories"
    );
    assert!(page.songs_playlist_id.unwrap().starts_with("OLAK5uy_"));

    assert_eq!(page.albums.len(), 10);
    assert_eq!(page.albums[0].id, "MPREb_OgeEnoHTsCm");
    assert_eq!(page.albums[0].year, Some(2023));
    assert_eq!(page.albums[0].kind.as_deref(), Some("Album"));
    assert_eq!(page.singles.len(), 10);
    assert_eq!(page.singles[0].kind.as_deref(), Some("Single"));
    assert_eq!(page.related.len(), 10);
}

#[test]
fn playlist_page() {
    let page = playlist::details(&fixture("playlist.json"), "PL979721712CED57BB").unwrap();
    assert_eq!(page.title, "The 200 Greatest Rock & Pop Songs Of All Time");
    assert_eq!(page.author.as_deref(), Some("Leopold"));
    assert_eq!(page.track_count, Some(177));
    assert_eq!(page.tracks.items.len(), 100);
    assert_eq!(page.tracks.items[0].video_id, "tuK6n2Lkza0");
    assert_eq!(page.tracks.items[0].duration_seconds, Some(215));
    assert_eq!(page.tracks.items.iter().filter(|t| !t.available).count(), 8);
    assert!(page.tracks.continuation.is_some());
}

#[test]
fn playlist_second_page_is_the_last() {
    let page = playlist::continuation(&fixture("playlist_page2.json")).unwrap();
    assert_eq!(page.items.len(), 45);
    assert!(page.continuation.is_none());
}

#[test]
fn unknown_shapes_are_errors() {
    let empty = json!({"contents": {}});
    assert!(album::details(&empty, "x").is_err());
    assert!(artist::details(&empty, "x").is_err());
    assert!(playlist::details(&empty, "x").is_err());
    assert!(playlist::continuation(&empty).is_err());
}
