//! Songs kept on the device, for listening without a connection, and the count
//! of listens that says which ones are worth keeping.

use std::cmp::Reverse;
use std::collections::HashSet;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::model::{Chunk, Song};
use crate::{Client, Error, Result};

/// The most asked of the media server at once.
const PIECE: u64 = 512 * 1024;
/// A song heard once says little about what to keep.
const ENOUGH: u32 = 2;
/// Songs whose listens are counted.
const COUNTED: usize = 500;

/// A song on the device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Download {
    pub song: Song,
    pub bytes: u64,
    /// Asked for by hand, so never removed to make way for another.
    pub manual: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Play {
    song: Song,
    count: u32,
    last: u64,
    /// Removed by hand: not to be downloaded again unasked.
    #[serde(default)]
    skip: bool,
}

#[derive(Default)]
struct State {
    downloads: Vec<Download>,
    plays: Vec<Play>,
}

/// A directory of songs, `<id>.m4a` with `<id>.jpg` for its cover.
pub struct Offline {
    directory: PathBuf,
    state: Mutex<State>,
}

impl Offline {
    pub fn open(directory: PathBuf) -> Self {
        let mut downloads: Vec<Download> = read(&directory.join("index.json"));
        // A file taken away by other means is not on the device any more.
        downloads.retain(|d| file(&directory, &d.song.video_id, "m4a").is_some_and(|f| f.exists()));
        let plays = read(&directory.join("plays.json"));
        Self {
            directory,
            state: Mutex::new(State { downloads, plays }),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Newest first.
    pub fn downloads(&self) -> Vec<Download> {
        self.state().downloads.clone()
    }

    fn has(&self, video_id: &str) -> bool {
        self.state()
            .downloads
            .iter()
            .any(|d| d.song.video_id == video_id)
    }

    /// Where a downloaded song is, for a player that reads files itself.
    pub fn path(&self, video_id: &str) -> Option<PathBuf> {
        if !self.has(video_id) {
            return None;
        }
        file(&self.directory, video_id, "m4a")
    }

    /// Part of a downloaded song. `None` if it is not on the device.
    pub fn read(&self, video_id: &str, start: u64, length: u64) -> io::Result<Option<Chunk>> {
        let Some(path) = self.path(video_id) else {
            return Ok(None);
        };
        let mut song = std::fs::File::open(path)?;
        let total = song.metadata()?.len();
        if start >= total {
            return Ok(None);
        }
        song.seek(SeekFrom::Start(start))?;
        let mut bytes = Vec::new();
        song.take(length).read_to_end(&mut bytes)?;
        Ok(Some(Chunk {
            bytes,
            start,
            total,
        }))
    }

    pub fn cover(&self, video_id: &str) -> Option<Vec<u8>> {
        std::fs::read(file(&self.directory, video_id, "jpg")?).ok()
    }

    /// Count one listen.
    pub fn listened(&self, song: Song) -> io::Result<()> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let mut state = self.state();
        match state
            .plays
            .iter_mut()
            .find(|p| p.song.video_id == song.video_id)
        {
            Some(play) => {
                play.count = play.count.saturating_add(1);
                play.last = now;
                play.song = song;
            }
            None => {
                // The least heard make room.
                while state.plays.len() >= COUNTED {
                    let least = (0..state.plays.len())
                        .min_by_key(|&i| (state.plays[i].count, state.plays[i].last));
                    state.plays.swap_remove(least.unwrap_or(0));
                }
                state.plays.push(Play {
                    song,
                    count: 1,
                    last: now,
                    skip: false,
                });
            }
        }
        write(&self.directory.join("plays.json"), &state.plays)
    }

    /// Keeps the `limit` most heard songs: removes downloads of others made
    /// unasked, and returns the ones still to be fetched.
    pub fn plan(&self, limit: usize) -> io::Result<Vec<Song>> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let (wanted, stale) = {
            let state = self.state();
            let mut plays: Vec<&Play> = state
                .plays
                .iter()
                .filter(|p| p.count >= ENOUGH && !p.skip && p.song.available)
                .collect();
            plays.sort_by_key(|p| Reverse((p.count, p.last)));
            plays.truncate(limit);
            let ids: HashSet<&str> = plays.iter().map(|p| p.song.video_id.as_str()).collect();
            let kept: HashSet<&str> = state
                .downloads
                .iter()
                .map(|d| d.song.video_id.as_str())
                .collect();
            let wanted: Vec<Song> = plays
                .iter()
                .filter(|p| !kept.contains(p.song.video_id.as_str()))
                .map(|p| p.song.clone())
                .collect();
            let stale: Vec<String> = state
                .downloads
                .iter()
                .filter(|d| !d.manual && !ids.contains(d.song.video_id.as_str()))
                .map(|d| d.song.video_id.clone())
                .collect();
            (wanted, stale)
        };
        for video_id in stale {
            self.delete(&video_id)?;
        }
        Ok(wanted)
    }

    /// Removed by hand.
    pub fn remove(&self, video_id: &str) -> io::Result<()> {
        {
            let mut state = self.state();
            if let Some(play) = state.plays.iter_mut().find(|p| p.song.video_id == video_id) {
                play.skip = true;
                write(&self.directory.join("plays.json"), &state.plays)?;
            }
        }
        self.delete(video_id)
    }

    pub fn clear(&self) -> io::Result<()> {
        for download in self.downloads() {
            self.remove(&download.song.video_id)?;
        }
        Ok(())
    }

    fn delete(&self, video_id: &str) -> io::Result<()> {
        let mut state = self.state();
        state.downloads.retain(|d| d.song.video_id != video_id);
        write(&self.directory.join("index.json"), &state.downloads)?;
        for extension in ["m4a", "jpg"] {
            if let Some(path) = file(&self.directory, video_id, extension) {
                match std::fs::remove_file(path) {
                    Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
                    _ => {}
                }
            }
        }
        Ok(())
    }

    /// The download already there, now also asked for by hand if `manual`.
    fn existing(&self, video_id: &str, manual: bool) -> io::Result<Option<Download>> {
        let mut state = self.state();
        let Some(found) = state
            .downloads
            .iter_mut()
            .find(|d| d.song.video_id == video_id)
        else {
            return Ok(None);
        };
        let changed = manual && !found.manual;
        found.manual |= manual;
        let found = found.clone();
        if changed {
            write(&self.directory.join("index.json"), &state.downloads)?;
        }
        Ok(Some(found))
    }

    fn add(&self, download: Download) -> io::Result<()> {
        let mut state = self.state();
        let id = &download.song.video_id;
        state.downloads.retain(|d| d.song.video_id != *id);
        if let Some(play) = state.plays.iter_mut().find(|p| p.song.video_id == *id) {
            play.skip = false;
        }
        state.downloads.insert(0, download);
        write(&self.directory.join("index.json"), &state.downloads)
    }
}

/// Only for a well formed id, which cannot point anywhere else.
fn file(directory: &Path, video_id: &str, extension: &str) -> Option<PathBuf> {
    let valid = video_id.len() == 11
        && video_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    valid.then(|| directory.join(format!("{video_id}.{extension}")))
}

/// A missing or damaged list is an empty one.
fn read<T: DeserializeOwned + Default>(path: &Path) -> T {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn write(path: &Path, value: &impl Serialize) -> io::Result<()> {
    if let Some(directory) = path.parent() {
        std::fs::create_dir_all(directory)?;
    }
    let temporary = path.with_extension("json.new");
    std::fs::write(&temporary, serde_json::to_vec(value)?)?;
    std::fs::rename(temporary, path)
}

/// The song's picture at a size that looks right full screen, from the hosts
/// YouTube keeps pictures on and nowhere else.
fn cover_url(song: &Song) -> Option<String> {
    let url = &song.thumbnails.iter().max_by_key(|t| t.width)?.url;
    let host = url.strip_prefix("https://")?.split('/').next()?;
    let google = host.ends_with(".googleusercontent.com") || host.ends_with(".ggpht.com");
    if !google && !host.ends_with(".ytimg.com") {
        return None;
    }
    Some(match url.rsplit_once("=w") {
        Some((base, _)) if google => format!("{base}=w544-h544-l90-rj"),
        _ => url.clone(),
    })
}

impl Client {
    /// Saves a song to the device. One already there is left as it is.
    pub async fn download(&self, offline: &Offline, song: Song, manual: bool) -> Result<Download> {
        let id = song.video_id.clone();
        if let Some(found) = offline.existing(&id, manual)? {
            return Ok(found);
        }
        let (Some(part), Some(done)) = (
            file(&offline.directory, &id, "part"),
            file(&offline.directory, &id, "m4a"),
        ) else {
            return Err(Error::InvalidVideoId(id));
        };
        std::fs::create_dir_all(&offline.directory)?;
        let bytes = match self.fetch(&id, &part).await {
            Ok(bytes) => bytes,
            Err(error) => {
                let _ = std::fs::remove_file(&part);
                return Err(error);
            }
        };
        std::fs::rename(part, done)?;
        // The song plays without its picture, so failing here is no matter.
        if let Some(url) = cover_url(&song)
            && let Some(path) = file(&offline.directory, &id, "jpg")
            && let Ok(picture) = self.transport().picture(&url).await
        {
            let _ = std::fs::write(path, picture);
        }
        let download = Download {
            song,
            bytes,
            manual,
        };
        offline.add(download.clone())?;
        Ok(download)
    }

    /// The whole of a song's audio into `path`, a piece at a time.
    async fn fetch(&self, video_id: &str, path: &Path) -> Result<u64> {
        let mut out = std::fs::File::create(path)?;
        let mut at = 0;
        let mut size = None;
        loop {
            let chunk = self.audio(video_id, at, PIECE).await?;
            // A fresh address part way must still be for the same file.
            if chunk.start != at || chunk.bytes.is_empty() || size.is_some_and(|s| s != chunk.total)
            {
                return Err(Error::Unplayable(
                    "the download did not arrive whole".into(),
                ));
            }
            size = Some(chunk.total);
            out.write_all(&chunk.bytes)?;
            at += chunk.bytes.len() as u64;
            if at >= chunk.total {
                return Ok(at);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Thumbnail;

    fn song(id: &str) -> Song {
        Song {
            video_id: format!("{id:0>11}"),
            title: id.into(),
            artists: Vec::new(),
            album: None,
            duration_seconds: None,
            plays: None,
            explicit: false,
            available: true,
            thumbnails: Vec::new(),
        }
    }

    fn scratch(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("kaiser-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        path
    }

    fn keep(offline: &Offline, id: &str, manual: bool) {
        let song = song(id);
        std::fs::create_dir_all(&offline.directory).unwrap();
        let path = file(&offline.directory, &song.video_id, "m4a").unwrap();
        std::fs::write(path, b"0123456789").unwrap();
        offline
            .add(Download {
                song,
                bytes: 10,
                manual,
            })
            .unwrap();
    }

    fn ids(songs: &[Song]) -> Vec<&str> {
        songs.iter().map(|s| s.title.as_str()).collect()
    }

    #[test]
    fn keeps_the_most_heard() {
        let directory = scratch("plan");
        let offline = Offline::open(directory.clone());
        for (id, times) in [("a", 3), ("b", 5), ("c", 2), ("d", 1)] {
            for _ in 0..times {
                offline.listened(song(id)).unwrap();
            }
        }
        // Heard once is not enough.
        assert_eq!(ids(&offline.plan(10).unwrap()), ["b", "a", "c"]);
        assert_eq!(ids(&offline.plan(2).unwrap()), ["b", "a"]);

        keep(&offline, "c", false);
        keep(&offline, "d", true);
        // "c" fell out of the two, "d" was asked for by hand.
        offline.plan(2).unwrap();
        let left: Vec<_> = offline.downloads().into_iter().map(|d| d.song).collect();
        assert_eq!(ids(&left), ["d"]);

        // Removed by hand, it is not fetched again unasked.
        keep(&offline, "b", false);
        offline.remove(&song("b").video_id).unwrap();
        assert_eq!(ids(&offline.plan(2).unwrap()), ["a", "c"]);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn reads_parts_of_a_download_and_remembers_it() {
        let directory = scratch("read");
        let offline = Offline::open(directory.clone());
        keep(&offline, "a", true);
        let id = song("a").video_id;
        assert!(offline.path(&id).is_some_and(|path| path.exists()));
        assert!(offline.path(&song("b").video_id).is_none());
        let chunk = offline.read(&id, 2, 3).unwrap().unwrap();
        assert_eq!((chunk.bytes.as_slice(), chunk.total), (&b"234"[..], 10));
        assert!(offline.read(&id, 10, 3).unwrap().is_none());
        assert!(offline.read("../library.", 0, 3).unwrap().is_none());

        let again = Offline::open(directory.clone());
        assert_eq!(again.downloads().len(), 1);
        std::fs::remove_file(file(&directory, &id, "m4a").unwrap()).unwrap();
        assert!(Offline::open(directory.clone()).downloads().is_empty());
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn asks_for_a_large_cover_from_youtube_only() {
        let with = |url: &str| {
            let mut song = song("a");
            song.thumbnails = vec![Thumbnail {
                url: url.into(),
                width: 120,
                height: 120,
            }];
            cover_url(&song)
        };
        assert_eq!(
            with("https://lh3.googleusercontent.com/x=w120-h120-l90-rj").as_deref(),
            Some("https://lh3.googleusercontent.com/x=w544-h544-l90-rj"),
        );
        assert!(with("https://example.com/x.jpg").is_none());
        assert!(with("http://lh3.googleusercontent.com/x").is_none());
    }
}
