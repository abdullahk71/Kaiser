//! Human readable printing.

use kaiser_api::model::{
    Album, AlbumDetails, Artist, ArtistDetails, ArtistRef, PlaylistDetails, Song, Stream,
};

pub fn artist_names(artists: &[ArtistRef]) -> String {
    let names: Vec<&str> = artists.iter().map(|a| a.name.as_str()).collect();
    names.join(", ")
}

pub fn clock(seconds: Option<u32>) -> String {
    match seconds {
        Some(s) if s >= 3600 => format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60),
        Some(s) => format!("{}:{:02}", s / 60, s % 60),
        None => "-:--".to_owned(),
    }
}

pub fn songs(songs: &[Song]) {
    for song in songs {
        println!(
            "{}  {:>7}  {}{}  —  {}{}",
            song.video_id,
            clock(song.duration_seconds),
            song.title,
            if song.explicit { " [E]" } else { "" },
            artist_names(&song.artists),
            if song.available {
                ""
            } else {
                "  (unavailable)"
            },
        );
    }
}

pub fn artists(artists: &[Artist]) {
    for artist in artists {
        println!(
            "{}  {}  ({})",
            artist.id,
            artist.name,
            artist.audience.as_deref().unwrap_or("-"),
        );
    }
}

pub fn albums(albums: &[Album]) {
    for album in albums {
        println!(
            "{}  {}  {}{}  —  {}  ({})",
            album.id,
            album
                .year
                .map_or_else(|| "----".to_owned(), |y| y.to_string()),
            album.title,
            if album.explicit { " [E]" } else { "" },
            artist_names(&album.artists),
            album.kind.as_deref().unwrap_or("-"),
        );
    }
}

/// The URL goes to stdout alone, so that it can be piped into a player.
pub fn stream(stream: &Stream) {
    stream_info(stream);
    println!("{}", stream.url);
}

/// Everything about a stream but its URL, on stderr.
pub fn stream_info(stream: &Stream) {
    eprintln!(
        "itag {}  {}  {}  {} kbit/s",
        stream.itag,
        stream.container,
        stream.codec.as_deref().unwrap_or("?"),
        stream.bitrate.map_or(0, |b| b / 1000),
    );
}

pub fn album(details: &AlbumDetails) {
    let album = &details.album;
    println!(
        "{} — {}  ({} {})",
        album.title,
        artist_names(&album.artists),
        album.kind.as_deref().unwrap_or("Album"),
        album.year.map_or_else(String::new, |y| y.to_string()),
    );
    if let Some(duration) = &details.duration {
        println!("{} tracks, {duration}", details.tracks.len());
    }
    println!();
    songs(&details.tracks);
}

pub fn artist(details: &ArtistDetails) {
    println!(
        "{}  ({})",
        details.artist.name,
        details.artist.audience.as_deref().unwrap_or("-"),
    );
    println!("\nTop songs");
    songs(&details.top_songs);
    if let Some(id) = &details.songs_playlist_id {
        println!("all songs: playlist {id}");
    }
    println!("\nAlbums");
    albums(&details.albums);
    println!("\nSingles & EPs");
    albums(&details.singles);
    println!("\nRelated artists");
    artists(&details.related);
}

pub fn playlist(details: &PlaylistDetails) {
    println!(
        "{} — {}",
        details.title,
        details.author.as_deref().unwrap_or("-"),
    );
    println!(
        "{} tracks listed, {} fetched{}",
        details
            .track_count
            .map_or_else(|| "?".to_owned(), |n| n.to_string()),
        details.tracks.items.len(),
        if details.tracks.continuation.is_some() {
            " (use --pages for more)"
        } else {
            ""
        },
    );
    println!();
    songs(&details.tracks.items);
}
