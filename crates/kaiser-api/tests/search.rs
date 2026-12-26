mod common;

use common::fixture;
use kaiser_api::model::{AlbumRef, ArtistRef};
use kaiser_api::parse::search;
use serde_json::json;

fn artist(name: &str, id: &str) -> ArtistRef {
    ArtistRef {
        name: name.into(),
        id: Some(id.into()),
    }
}

#[test]
fn songs() {
    let page = search::songs(&fixture("search_songs.json")).unwrap();
    assert_eq!(page.items.len(), 20);
    assert!(page.continuation.is_some());

    let song = &page.items[0];
    assert_eq!(song.video_id, "khnokW3Mw24");
    assert_eq!(song.title, "Instant Crush (feat. Julian Casablancas)");
    assert_eq!(
        song.artists,
        [
            artist("Daft Punk", "UCRr1xG_2WIDs18a6cIiCxeA"),
            artist("Julian Casablancas", "UCWhpbdGLnR8XtXLr0yl2nYA"),
        ]
    );
    assert_eq!(
        song.album,
        Some(AlbumRef {
            name: "Random Access Memories".into(),
            id: "MPREb_K8qWMWVqXGi".into(),
        })
    );
    assert_eq!(song.duration_seconds, Some(338));
    assert_eq!(song.plays.as_deref(), Some("1.2B plays"));
    assert!(!song.explicit);
    assert!(!song.thumbnails.is_empty());

    assert!(page.items.iter().all(|s| s.duration_seconds.is_some()));
    assert!(page.items.iter().all(|s| !s.artists.is_empty()));
}

#[test]
fn songs_second_page() {
    let page = search::songs(&fixture("search_songs_page2.json")).unwrap();
    assert_eq!(page.items.len(), 20);
    assert_eq!(page.items[0].video_id, "sYJs5fWm2yE");
    assert!(page.continuation.is_some());
}

#[test]
fn explicit_songs() {
    let page = search::songs(&fixture("search_songs_explicit.json")).unwrap();
    assert_eq!(page.items[0].title, "HUMBLE.");
    assert!(page.items[0].explicit);
}

#[test]
fn artists() {
    let page = search::artists(&fixture("search_artists.json")).unwrap();
    assert_eq!(page.items.len(), 5);
    let first = &page.items[0];
    assert_eq!(first.name, "Daft Punk");
    assert_eq!(first.id, "UCRr1xG_2WIDs18a6cIiCxeA");
    assert_eq!(first.audience.as_deref(), Some("75.7M monthly audience"));
    assert!(page.continuation.is_none());
}

#[test]
fn albums() {
    let page = search::albums(&fixture("search_albums.json")).unwrap();
    assert_eq!(page.items.len(), 20);
    let first = &page.items[0];
    assert_eq!(first.id, "MPREb_K8qWMWVqXGi");
    assert_eq!(first.title, "Random Access Memories");
    assert_eq!(first.kind.as_deref(), Some("Album"));
    assert_eq!(
        first.artists,
        [artist("Daft Punk", "UCRr1xG_2WIDs18a6cIiCxeA")]
    );
    assert_eq!(first.year, Some(2013));
    assert_eq!(
        first.playlist_id.as_deref(),
        Some("OLAK5uy_kNhM2yaBTOVwrcZJepB1C9P3-n5_Sfy5c")
    );
}

#[test]
fn unknown_shape_is_an_error_not_an_empty_list() {
    assert!(search::songs(&json!({"contents": {}})).is_err());

    let unreadable_rows = json!({"musicShelfRenderer": {"contents": [
        {"musicResponsiveListItemRenderer": {"somethingNew": true}}
    ]}});
    assert!(search::songs(&unreadable_rows).is_err());
}
