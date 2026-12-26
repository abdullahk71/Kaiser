//! Bringing playlists over from elsewhere. A source gives an [`ImportList`];
//! each of its tracks is then found on YouTube Music with
//! [`Client::find_song`]. A wrong song is worse than a missing one, so doubtful
//! matches are left out.

use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex as Lock;
use std::time::Duration;

use tokio::sync::Mutex;
use tokio::time::Instant;

use crate::model::{ImportList, ImportTrack, Song};
use crate::parse::{export, link, link::Link, spotify};
use crate::{Client, Error, Result};

/// 100 songs a page.
const PAGE_LIMIT: usize = 50;

/// A long playlist is hundreds of searches, and YouTube blocks an address
/// that sends too many. Its limit is not published; these are cautious guesses.
const LOOKUP_GAP: Duration = Duration::from_millis(800);
const SLOW_GAP: Duration = Duration::from_secs(3);
/// Lookups at the faster rate before slowing down.
const BURST: u32 = 60;
/// A break this long starts a new burst.
const REST: Duration = Duration::from_secs(10 * 60);

/// Spaces out lookups, however many callers there are.
#[derive(Default)]
pub(crate) struct Pace(Mutex<Option<(Instant, u32)>>);

impl Pace {
    async fn wait(&self) {
        let mut state = self.0.lock().await;
        let mut done = 0;
        if let Some((last, count)) = *state
            && last.elapsed() < REST
        {
            done = count;
            let gap = if done < BURST { LOOKUP_GAP } else { SLOW_GAP };
            tokio::time::sleep_until(last + gap).await;
        }
        *state = Some((Instant::now(), done + 1));
    }
}

/// Songs found before, kept on disk so no lookup is ever made twice.
pub struct Matches {
    found: Lock<HashMap<String, Song>>,
    /// One match a line, added at the end.
    log: PathBuf,
}

impl Matches {
    /// It only saves work, so a missing or damaged file is simply empty.
    pub fn open(file: PathBuf) -> Self {
        // `file` itself is what earlier versions wrote.
        let mut found = read(&file).unwrap_or_default();
        let log = file.with_extension("jsonl");
        if let Ok(text) = std::fs::read_to_string(&log) {
            // A line cut off part way is skipped.
            found.extend(
                text.lines()
                    .filter_map(|line| serde_json::from_str::<(String, Song)>(line).ok()),
            );
        }
        Self {
            found: Lock::new(found),
            log,
        }
    }

    pub fn get(&self, track: &ImportTrack) -> Option<Song> {
        self.found.lock().ok()?.get(&key(track)).cloned()
    }

    /// Written at once: an import can be cut off at any moment.
    pub fn remember(&self, track: &ImportTrack, song: &Song) -> std::io::Result<()> {
        // Nothing was looked up.
        if track.song.is_some() {
            return Ok(());
        }
        let Ok(mut found) = self.found.lock() else {
            return Ok(());
        };
        let key = key(track);
        // The new line first, so that one left half written cannot spoil it.
        let line = format!("\n{}", serde_json::to_string(&(&key, song))?);
        found.insert(key, song.clone());
        if let Some(directory) = self.log.parent() {
            std::fs::create_dir_all(directory)?;
        }
        let mut log = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log)?;
        log.write_all(line.as_bytes())
    }
}

fn read(file: &Path) -> Option<HashMap<String, Song>> {
    serde_json::from_slice(&std::fs::read(file).ok()?).ok()
}

fn key(track: &ImportTrack) -> String {
    if let Some(id) = &track.video_id {
        return id.clone();
    }
    format!(
        "{}|{}|{}",
        words(&track.title).join(" "),
        words(&track.artists.join(" ")).join(" "),
        track.duration_seconds.unwrap_or(0)
    )
}

impl Client {
    /// A public Spotify playlist or album, or a YouTube Music playlist.
    pub async fn import_link(&self, pasted: &str) -> Result<ImportList> {
        match link::parse(pasted).map_err(|e| Error::Import(e.into()))? {
            Link::Spotify { kind, id } => {
                spotify::embed(&self.transport().spotify_embed(kind, &id).await?)
            }
            Link::YoutubePlaylist(id) => self.youtube_list(&id).await,
        }
    }

    /// The playlists inside an exported file.
    pub fn import_file(&self, file_name: &str, text: &str) -> Result<Vec<ImportList>> {
        export::lists(file_name, text)
    }

    async fn youtube_list(&self, id: &str) -> Result<ImportList> {
        let playlist = self.playlist(id).await?;
        let mut songs = playlist.tracks.items;
        let mut next = playlist.tracks.continuation;
        for _ in 1..PAGE_LIMIT {
            let Some(token) = next.take() else { break };
            let page = self.more_playlist_tracks(&token).await?;
            songs.extend(page.items);
            next = page.continuation;
        }
        Ok(ImportList {
            name: playlist.title,
            truncated: next.is_some(),
            tracks: songs
                .into_iter()
                .filter(|s| s.available)
                .map(|song| ImportTrack {
                    title: song.title.clone(),
                    artists: song.artists.iter().map(|a| a.name.clone()).collect(),
                    video_id: Some(song.video_id.clone()),
                    song: Some(song),
                    ..ImportTrack::default()
                })
                .collect(),
        })
    }

    /// `None` when YouTube Music has nothing that is clearly the same song.
    pub async fn find_song(&self, track: &ImportTrack) -> Result<Option<Song>> {
        if let Some(song) = &track.song {
            return Ok(Some(song.clone()));
        }
        if let Some(id) = &track.video_id {
            // A song's radio starts with the song itself, which describes it.
            self.pace.wait().await;
            let queue = self.radio(id).await?;
            return Ok(queue.items.into_iter().find(|s| &s.video_id == id));
        }
        let artist = track.artists.first().map_or("", String::as_str);
        let full = format!("{} {artist}", track.title);
        let short = format!("{} {artist}", plain_title(&track.title));
        for query in [&full, &short] {
            self.pace.wait().await;
            let results = self.search_songs(query.trim()).await?;
            if let Some(song) = best_match(track, &results.items) {
                return Ok(Some(song.clone()));
            }
            if full == short {
                break;
            }
        }
        Ok(None)
    }
}

/// The candidate that is most clearly `track`, if any is clear enough.
pub fn best_match<'a>(track: &ImportTrack, candidates: &'a [Song]) -> Option<&'a Song> {
    let mut best: Option<(i32, &Song)> = None;
    for song in candidates.iter().filter(|s| s.available) {
        let Some(score) = score(track, song) else {
            continue;
        };
        // Ties go to the earlier, higher ranked, result.
        if best.is_none_or(|(high, _)| score > high) {
            best = Some((score, song));
        }
    }
    best.map(|(_, song)| song)
}

/// Words that mark a different recording of the same song.
const VERSIONS: [&str; 10] = [
    "remix",
    "live",
    "instrumental",
    "karaoke",
    "cover",
    "acoustic",
    "sped up",
    "slowed",
    "drumless",
    "lofi",
];

fn score(track: &ImportTrack, song: &Song) -> Option<i32> {
    let wanted = words(&plain_title(&track.title));
    let found = words(&plain_title(&song.title));
    let title = if wanted == found {
        3
    } else {
        // Most words shared.
        let shared = wanted.iter().filter(|w| found.contains(w)).count();
        let total = wanted.len() + found.len() - shared;
        if shared * 5 < total * 3 {
            return None;
        }
        1
    };

    let names: Vec<String> = song
        .artists
        .iter()
        .map(|a| words(&a.name).join(" "))
        .collect();
    let same_artist = track.artists.iter().any(|artist| {
        let artist = words(artist).join(" ");
        !artist.is_empty()
            && names
                .iter()
                .any(|n| !n.is_empty() && (n.contains(&artist) || artist.contains(n)))
    });
    let gap = track
        .duration_seconds
        .zip(song.duration_seconds)
        .map(|(a, b)| a.abs_diff(b));
    // More than a minute apart is a snippet or another cut of the song.
    if gap.is_some_and(|g| g > 60) {
        return None;
    }
    // Names are sometimes written in another script; an exact title with the
    // same length still identifies the song.
    if !track.artists.is_empty() && !same_artist && !(title == 3 && gap.is_some_and(|g| g <= 2)) {
        return None;
    }

    let mut score = title;
    score += if same_artist { 3 } else { 0 };
    score += match gap {
        Some(0..=3) => 2,
        Some(4..=10) => 1,
        Some(31..) => -2,
        _ => 0,
    };
    let version = |title: &str| {
        let title = format!(" {} ", words(title).join(" "));
        VERSIONS.map(|v| title.contains(&format!(" {v} ")))
    };
    let (a, b) = (version(&track.title), version(&song.title));
    score -= 2 * a.iter().zip(b).filter(|(a, b)| **a != *b).count() as i32;
    let same_album = track
        .album
        .as_ref()
        .zip(song.album.as_ref())
        .is_some_and(|(a, b)| words(a) == words(&b.name));
    score += i32::from(same_album);

    // With nothing but a title to go on, it has to match exactly.
    let needed = if track.artists.is_empty() { 3 } else { 4 };
    (score >= needed).then_some(score)
}

/// Without `(feat. …)`, `[Official]` or `- Remastered 2011`.
fn plain_title(title: &str) -> String {
    let mut plain = String::new();
    let mut depth = 0u32;
    for c in title.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            _ if depth == 0 => plain.push(c),
            _ => {}
        }
    }
    let plain = plain.split(" - ").next().unwrap_or_default().trim();
    if plain.is_empty() {
        title.trim().to_owned()
    } else {
        plain.to_owned()
    }
}

/// Lower case words, ignoring punctuation.
fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .replace(['\'', '\u{2019}'], "")
        .split(|c: char| c.is_whitespace() || c.is_ascii_punctuation())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}
