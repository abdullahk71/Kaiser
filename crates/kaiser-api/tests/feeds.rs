//! Home, explore, charts and mood pages.

mod common;

use common::fixture;
use kaiser_api::model::{Card, Feed};
use kaiser_api::parse::feed::feed;
use serde_json::json;

fn parse(name: &str) -> Feed {
    feed(&fixture(name)).unwrap()
}

fn titles(feed: &Feed) -> Vec<&str> {
    feed.sections.iter().map(|s| s.title.as_str()).collect()
}

#[test]
fn home_is_rows_of_playlists() {
    let page = parse("home.json");
    assert_eq!(titles(&page), ["Indian Music", "Ghazal & Sufi Essentials"]);
    assert!(page.continuation.is_some());
    let Card::Playlist(first) = &page.sections[0].items[0] else {
        panic!("expected a playlist card");
    };
    assert!(!first.id.starts_with("VL"));
    assert!(!first.title.is_empty() && !first.thumbnails.is_empty());
}

#[test]
fn home_continues() {
    let page = parse("home_more.json");
    assert_eq!(page.sections.len(), 3);
    assert!(!page.sections[0].items.is_empty());
}

#[test]
fn explore_has_moods_and_videos() {
    let page = parse("explore.json");
    // The first row is links to other pages, which is not shown.
    assert_eq!(titles(&page), ["Moods & genres", "New music videos"]);
    let Card::Category(mood) = &page.sections[0].items[0] else {
        panic!("expected a mood");
    };
    assert!(!mood.title.is_empty() && !mood.params.is_empty());
    assert!(mood.color.is_some());
    let Card::Song(video) = &page.sections[1].items[0] else {
        panic!("expected a video");
    };
    assert_eq!(video.video_id.len(), 11);
    assert!(!video.artists.is_empty());
}

#[test]
fn charts_list_their_countries() {
    let charts = kaiser_api::parse::feed::charts(&common::fixture("charts.json")).unwrap();
    assert_eq!(charts.countries.len(), 69);
    assert_eq!(charts.countries[0], "ZZ");
    assert!(charts.countries.iter().any(|c| c == "JP"));
    assert!(charts.selected.is_some());
    assert_eq!(charts.feed.sections.len(), 2);
}

#[test]
fn charts_have_playlists_and_artists() {
    let page = parse("charts.json");
    assert_eq!(titles(&page), ["Video charts", "Top artists"]);
    assert!(matches!(page.sections[0].items[0], Card::Playlist(_)));
    assert_eq!(page.sections[1].items.len(), 40);
    let Card::Artist(artist) = &page.sections[1].items[0] else {
        panic!("expected an artist");
    };
    assert!(artist.id.starts_with("UC") && !artist.name.is_empty());
}

#[test]
fn mood_page() {
    let page = parse("category.json");
    assert_eq!(page.sections[0].title, "Coffee shop blends");
    assert_eq!(page.sections[0].items.len(), 18);
}

#[test]
fn unknown_shape_is_an_error() {
    assert!(feed(&json!({"contents": {}})).is_err());
    assert!(feed(&json!({"sectionListRenderer": {"contents": [{"newThing": {}}]}})).is_err());
}

#[test]
fn fixtures_hold_no_addresses() {
    for name in ["player_direct.json"] {
        let text = fixture(name).to_string();
        for marker in ["ip=", "ip%3D"] {
            for (at, _) in text.match_indices(marker) {
                let value = &text[at + marker.len()..];
                assert!(!value.starts_with(|c: char| c.is_ascii_digit()), "{name}");
            }
        }
    }
}
