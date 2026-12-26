//! Radio queue, lyrics and search suggestions.

mod common;

use common::fixture;
use kaiser_api::model::Card;
use kaiser_api::parse::{lyrics, radio, suggestions};
use serde_json::json;

#[test]
fn radio_queue() {
    let page = radio::queue(&fixture("radio.json")).unwrap();
    assert!(page.items.len() >= 25);
    assert!(page.continuation.is_some());

    let first = &page.items[0];
    assert_eq!(first.video_id, "khnokW3Mw24");
    assert_eq!(first.artists[0].name, "Daft Punk");
    assert!(first.duration_seconds.is_some());
    assert!(page.items.iter().all(|s| !s.artists.is_empty()));
    assert!(page.items.iter().any(|s| s.album.is_some()));
}

#[test]
fn radio_second_page() {
    let page = radio::queue(&fixture("radio_page2.json")).unwrap();
    assert!(!page.items.is_empty());
}

#[test]
fn search_suggestions() {
    let found = suggestions::suggestions(&fixture("suggestions.json"));
    assert_eq!(found.queries[0], "daft punk");
    assert_eq!(found.results.len(), 5);

    let Card::Artist(artist) = &found.results[0] else {
        panic!("the first result is an artist");
    };
    assert_eq!(artist.name, "Daft Punk");
    assert_eq!(artist.audience.as_deref(), Some("75.7M monthly audience"));

    let songs: Vec<_> = found.results[1..]
        .iter()
        .filter_map(|card| match card {
            Card::Song(song) => Some(song),
            _ => None,
        })
        .collect();
    assert_eq!(songs.len(), 4);
    // "Song • artist • plays", with the album in a column of its own.
    assert_eq!(songs[0].video_id, "8Nw8dkChm_4");
    assert_eq!(songs[0].artists[0].name, "Yo Yo Honey Singh");
    assert_eq!(songs[0].plays.as_deref(), Some("33M plays"));
    assert_eq!(songs[0].album.as_ref().unwrap().name, "Desi Kalakaar");
    // A video that names no artist.
    assert!(songs[2].artists.is_empty());
    assert_eq!(songs[2].plays.as_deref(), Some("3.5M views"));
    assert_eq!(songs[3].artists.len(), 3);
}

// Lyrics are copyrighted, so these use made up text in the real shape instead
// of a captured response.

#[test]
fn lyrics_tab_and_page() {
    let next = json!({"tabRenderer": {"endpoint": {"browseEndpoint": {"browseId": "MPLYt_abc"}}}});
    assert_eq!(lyrics::browse_id(&next).as_deref(), Some("MPLYt_abc"));

    let page = json!({"musicDescriptionShelfRenderer": {
        "description": {"runs": [{"text": "first line\nsecond line"}]},
        "footer": {"runs": [{"text": "Source: Somebody"}]}
    }});
    let found = lyrics::lyrics(&page).unwrap();
    assert_eq!(found.text, "first line\nsecond line");
    assert_eq!(found.source.as_deref(), Some("Source: Somebody"));
}

#[test]
fn timed_lyrics() {
    // Made up lines in the shape of a mobile response.
    let line = |text: &str, start: &str, end: &str| {
        json!({"lyricLine": text, "cueRange": {
            "startTimeMilliseconds": start, "endTimeMilliseconds": end}})
    };
    let page = json!({"contents": {"elementRenderer": {"model": {"timedLyricsModel": {"lyricsData": {
        "timedLyricsData": [line("\u{266a}", "0", "900"), line("made up line", "900", "2500")],
        "sourceMessage": "Source: Somebody"
    }}}}}});
    let found = lyrics::timed(&page).unwrap();
    assert_eq!(found.lines.len(), 2);
    assert_eq!(found.lines[1].start_ms, 900);
    assert_eq!(found.lines[1].end_ms, 2500);
    assert_eq!(found.text, "\u{266a}\nmade up line");
    assert_eq!(found.source.as_deref(), Some("Source: Somebody"));
    assert_eq!(lyrics::timed(&json!({"contents": {}})), None);
}

#[test]
fn songs_without_lyrics() {
    assert_eq!(lyrics::browse_id(&json!({"tabRenderer": {}})), None);
    let message = json!({"messageRenderer": {"text": {"runs": [{"text": "Not available"}]}}});
    assert_eq!(lyrics::lyrics(&message), None);
}

#[test]
fn a_missing_queue_is_an_error() {
    assert!(radio::queue(&json!({"contents": {}})).is_err());
}
