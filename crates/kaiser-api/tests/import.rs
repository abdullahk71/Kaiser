use kaiser_api::import::{Matches, best_match};
use kaiser_api::model::{ArtistRef, ImportTrack, Song};
use kaiser_api::parse::{export, link, link::Link, spotify};

#[test]
fn reads_the_spotify_embed_page() {
    let list = spotify::embed(include_str!("fixtures/spotify_playlist.html")).unwrap();
    assert!(!list.name.is_empty());
    assert_eq!(list.tracks.len(), 4);
    assert!(!list.truncated);
    assert!(list.tracks[0].artists.len() > 1);
    assert!(list.tracks.iter().all(|t| {
        !t.title.is_empty() && !t.artists.is_empty() && t.duration_seconds.unwrap() > 30
    }));

    let missing = spotify::embed(include_str!("fixtures/spotify_missing.html"));
    assert!(
        missing
            .unwrap_err()
            .to_string()
            .contains("no public playlist")
    );
}

#[test]
fn recognises_links() {
    let spotify = |kind, id: &str| {
        Ok(Link::Spotify {
            kind,
            id: id.into(),
        })
    };
    assert_eq!(
        link::parse("https://open.spotify.com/intl-de/playlist/37i9?si=abc"),
        spotify("playlist", "37i9")
    );
    assert_eq!(link::parse("spotify:album:4m28"), spotify("album", "4m28"));
    assert_eq!(
        link::parse("https://music.youtube.com/playlist?list=PL_ab-1&si=x"),
        Ok(Link::YoutubePlaylist("PL_ab-1".into()))
    );
    for bad in [
        "https://open.spotify.com/collection/tracks",
        "https://open.spotify.com/track/0dEI",
        "https://open.spotify.com/playlist/a%2F..",
        "https://spotify.link/abc",
        "https://music.youtube.com/playlist?list=LM",
        "https://music.youtube.com/watch?v=khnokW3Mw24",
        "daft punk",
    ] {
        assert!(link::parse(bad).is_err(), "{bad}");
    }
}

// The files below are written by hand in the shape of the exports.

#[test]
fn reads_a_playlist_csv() {
    let text = "\u{feff}\"Track URI\",\"Track Name\",\"Artist Name(s)\",\"Album Name\",\"Duration (ms)\"\r\n\
        x,\"Say \"\"Hi\"\", Again\",\"One;Two\",First,200400\r\n\
        y,Plain,Solo,,\r\n";
    let lists = export::lists("Road trip.csv", text).unwrap();
    assert_eq!(lists.len(), 1);
    assert_eq!(lists[0].name, "Road trip");
    let first = &lists[0].tracks[0];
    assert_eq!(first.title, "Say \"Hi\", Again");
    assert_eq!(first.artists, ["One", "Two"]);
    assert_eq!(first.duration_seconds, Some(200));
    assert_eq!(lists[0].tracks[1].album, None);
}

#[test]
fn reads_video_ids_below_a_preamble_and_splits_by_playlist() {
    let takeout = "Playlist Id,Title\nPL1,Mine\n\nVideo ID,Playlist Video Creation Timestamp\nkhnokW3Mw24,2025-01-01\n";
    let lists = export::lists("Mine-videos.csv", takeout).unwrap();
    assert_eq!(lists[0].tracks[0].video_id.as_deref(), Some("khnokW3Mw24"));

    let mixed = "Track name,Artist name,Album,Playlist name\nA,X,,Gym\nB,Y,,Sleep\nC,Z,,Gym\n";
    let lists = export::lists("all.csv", mixed).unwrap();
    let names: Vec<_> = lists
        .iter()
        .map(|l| (l.name.as_str(), l.tracks.len()))
        .collect();
    assert_eq!(names, [("Gym", 2), ("Sleep", 1)]);
}

#[test]
fn reads_spotify_account_data() {
    let playlists = r#"{"playlists":[{"name":"Mix","items":[
        {"track":{"trackName":"A","artistName":"X","albumName":"Y"}},
        {"track":null,"episode":{}}]},{"name":"Empty","items":[]}]}"#;
    let lists = export::lists("Playlist1.json", playlists).unwrap();
    assert_eq!((lists.len(), lists[0].tracks.len()), (1, 1));

    let liked = r#"{"tracks":[{"artist":"X","album":"Y","track":"A"}]}"#;
    let lists = export::lists("YourLibrary.json", liked).unwrap();
    assert_eq!(lists[0].name, "Spotify Liked Songs");

    for bad in ["{\"a\":1}", "{", "one,two\n1,2\n", "Title\n"] {
        assert!(export::lists("x", bad).is_err(), "{bad}");
    }
}

fn song(title: &str, artist: &str, seconds: u32) -> Song {
    Song {
        video_id: format!("{title}/{artist}"),
        title: title.into(),
        artists: vec![ArtistRef {
            name: artist.into(),
            id: None,
        }],
        album: None,
        duration_seconds: Some(seconds),
        plays: None,
        explicit: false,
        available: true,
        thumbnails: Vec::new(),
    }
}

fn wanted(title: &str, artist: &str, seconds: u32) -> ImportTrack {
    ImportTrack {
        title: title.into(),
        artists: vec![artist.into()],
        duration_seconds: Some(seconds),
        ..ImportTrack::default()
    }
}

#[test]
fn picks_the_same_recording() {
    let found = [
        song("Get Lucky (Drumless Edition)", "Daft Punk", 370),
        song("Get Lucky (Radio Edit)", "Daft Punk", 248),
        song("Get Lucky (feat. Pharrell Williams)", "Daft Punk", 370),
    ];
    let best = best_match(&wanted("Get Lucky", "Daft Punk", 369), &found).unwrap();
    assert_eq!(best.duration_seconds, Some(370));
    assert!(best.title.contains("feat"));

    let remaster = [song("Here Comes the Sun", "The Beatles", 186)];
    let track = wanted("Here Comes The Sun - Remastered 2009", "Beatles", 185);
    assert!(best_match(&track, &remaster).is_some());
}

#[test]
fn leaves_out_doubtful_matches() {
    let track = wanted("Hello", "Adele", 295);
    for other in [
        song("Hello", "Lionel Richie", 250),
        song("Hello Goodbye", "Adele", 295),
        song("Hello (Live)", "Adele", 420),
        song("Hello", "Adele", 180), // a snippet
    ] {
        assert!(
            best_match(&track, std::slice::from_ref(&other)).is_none(),
            "{}",
            other.title
        );
    }
    // Another script for the name, but the same title and length.
    let other_script = [song("Hello", "\u{905}\u{921}\u{947}\u{932}", 295)];
    assert!(best_match(&track, &other_script).is_some());
}

#[test]
fn remembers_matches_between_runs() {
    let directory = std::env::temp_dir().join(format!("kaiser-matches-{}", std::process::id()));
    let file = directory.join("matches.json");
    let track = wanted("Hello", "Adele", 295);
    let matches = Matches::open(file.clone());
    assert!(matches.get(&track).is_none());
    matches
        .remember(&track, &song("Hello", "Adele", 295))
        .unwrap();

    let again = Matches::open(file);
    assert_eq!(
        again.get(&wanted("HELLO!", "adele", 295)).unwrap().title,
        "Hello"
    );
    assert!(again.get(&wanted("Hello", "Adele", 200)).is_none());
    std::fs::remove_dir_all(directory).unwrap();
}
