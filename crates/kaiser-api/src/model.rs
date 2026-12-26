//! Public data types.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Thumbnail {
    pub url: String,
    pub width: u32,
    pub height: u32,
}

/// An artist mentioned by a song or album. Some have no page to link to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtistRef {
    pub name: String,
    pub id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlbumRef {
    pub name: String,
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Song {
    pub video_id: String,
    pub title: String,
    pub artists: Vec<ArtistRef>,
    pub album: Option<AlbumRef>,
    pub duration_seconds: Option<u32>,
    /// As displayed, for example `1.2B plays`.
    pub plays: Option<String>,
    pub explicit: bool,
    /// `false` for rows that YouTube Music shows greyed out.
    pub available: bool,
    pub thumbnails: Vec<Thumbnail>,
}

/// An artist in a list of results.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Artist {
    pub id: String,
    pub name: String,
    /// As displayed, for example `75.7M monthly audience`.
    pub audience: Option<String>,
    pub thumbnails: Vec<Thumbnail>,
}

/// An album, single or EP in a list of results.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Album {
    pub id: String,
    pub title: String,
    /// `Album`, `Single` or `EP`, as displayed.
    pub kind: Option<String>,
    pub artists: Vec<ArtistRef>,
    pub year: Option<u16>,
    /// The playlist that plays this album.
    pub playlist_id: Option<String>,
    pub explicit: bool,
    pub thumbnails: Vec<Thumbnail>,
}

/// One page of a list. Pass `continuation` back to get the next one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub continuation: Option<String>,
}

/// A temporary URL for a song's audio.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stream {
    pub url: String,
    /// YouTube's format number. 140 is AAC in an m4a container.
    pub itag: u32,
    pub container: String,
    pub codec: Option<String>,
    /// Bits per second.
    pub bitrate: Option<u32>,
    pub content_length: Option<u64>,
    /// Unix time.
    pub expires_at: Option<u64>,
    /// Send this as `User-Agent` when fetching the URL.
    pub user_agent: Option<String>,
}

/// An album page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlbumDetails {
    pub album: Album,
    pub description: Option<String>,
    /// As displayed, for example `1 hour, 14 minutes`.
    pub duration: Option<String>,
    pub tracks: Vec<Song>,
}

/// A playlist page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaylistDetails {
    pub id: String,
    pub title: String,
    pub author: Option<String>,
    pub description: Option<String>,
    /// What the header claims. Removed videos make the real list shorter.
    pub track_count: Option<u32>,
    pub thumbnails: Vec<Thumbnail>,
    pub tracks: Page<Song>,
}

/// An artist page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtistDetails {
    pub artist: Artist,
    pub description: Option<String>,
    pub subscribers: Option<String>,
    pub top_songs: Vec<Song>,
    /// Playlist holding every song by the artist.
    pub songs_playlist_id: Option<String>,
    /// The most prominent ones only, not the full discography.
    pub albums: Vec<Album>,
    pub singles: Vec<Album>,
    pub related: Vec<Artist>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lyrics {
    pub text: String,
    /// Who supplied them, as displayed.
    pub source: Option<String>,
    /// The same words line by line with their timing, or empty if YouTube Music
    /// has none.
    pub lines: Vec<LyricLine>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LyricLine {
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
}

/// A playlist as it appears on a card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaylistCard {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub thumbnails: Vec<Thumbnail>,
}

/// A mood or genre. Pass `params` to [`crate::Client::category`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Category {
    pub title: String,
    pub params: String,
    /// `0xAARRGGBB`, the stripe YouTube Music draws beside the name.
    pub color: Option<u32>,
}

/// One tile of a browsing page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Card {
    Song(Song),
    Album(Album),
    Playlist(PlaylistCard),
    Artist(Artist),
    Category(Category),
}

/// The charts page, which can be asked for one country at a time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Charts {
    /// Two letter codes there are charts for. `ZZ` is the whole world.
    pub countries: Vec<String>,
    /// The one these are.
    pub selected: Option<String>,
    #[serde(flatten)]
    pub feed: Feed,
}

/// What is offered while a search is being typed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Suggestions {
    /// Completions of what is typed.
    pub queries: Vec<String>,
    /// Songs and artists that can be opened without searching.
    pub results: Vec<Card>,
}

/// A titled row of cards.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Section {
    pub title: String,
    pub items: Vec<Card>,
}

/// Home, explore, charts and the like.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Feed {
    pub sections: Vec<Section>,
    pub continuation: Option<String>,
}

/// A song named somewhere else, waiting to be found on YouTube Music.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ImportTrack {
    pub title: String,
    pub artists: Vec<String>,
    pub album: Option<String>,
    pub duration_seconds: Option<u32>,
    /// Set when the source already speaks in YouTube ids.
    pub video_id: Option<String>,
    /// Set when nothing needs looking up.
    pub song: Option<Song>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportList {
    pub name: String,
    pub tracks: Vec<ImportTrack>,
    /// The source may hold more songs than it handed over.
    pub truncated: bool,
}

/// The signed in YouTube account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AccountInfo {
    pub name: String,
    pub photo: Vec<Thumbnail>,
}

/// What signing in to an account gives. Secrets: never sent to the page.
#[derive(Clone)]
pub struct Tokens {
    pub access: String,
    pub refresh: Option<String>,
    /// Seconds `access` is good for.
    pub expires_in: u64,
}

/// A playlist in a connected account, offered for import.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AccountPlaylist {
    pub id: String,
    pub name: String,
    pub owner: Option<String>,
    pub songs: Option<u32>,
}

/// Part of a song's audio file.
#[derive(Debug, Clone)]
pub struct Chunk {
    pub bytes: Vec<u8>,
    /// Where in the file the first byte belongs.
    pub start: u64,
    /// Length of the whole file.
    pub total: u64,
}
