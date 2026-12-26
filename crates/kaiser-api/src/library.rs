//! The listener's own songs and saved pages. There is no account, so this
//! lives in a JSON file on the device and works the same on every platform.

use std::io;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::model::{Album, PlaylistCard, Song};

const RECENT_LIMIT: usize = 50;

/// Newest first in every list.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub liked: Vec<Song>,
    pub recent: Vec<Song>,
    pub albums: Vec<Album>,
    pub playlists: Vec<PlaylistCard>,
    /// Playlists kept here in full, such as imports.
    pub local: Vec<LocalPlaylist>,
    /// What the listener does not want suggested.
    pub hidden: Vec<Hidden>,
    /// Songs kept in the library without being liked.
    pub saved: Vec<Song>,
    /// Songs held at the front of "Listen again".
    pub pinned: Vec<Song>,
}

/// One list of the library, for saying which one a change touched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Liked,
    Recent,
    Albums,
    Playlists,
    Local,
    Hidden,
    Saved,
    Pinned,
}

/// The library without the imported playlists.
#[derive(Serialize)]
struct Main<'a> {
    liked: &'a [Song],
    recent: &'a [Song],
    albums: &'a [Album],
    playlists: &'a [PlaylistCard],
    hidden: &'a [Hidden],
    saved: &'a [Song],
    pinned: &'a [Song],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HiddenKind {
    Song,
    Artist,
    Album,
    Playlist,
}

/// Something marked "not interested", with its name to list it by.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hidden {
    pub kind: HiddenKind,
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LocalPlaylist {
    pub id: u64,
    pub name: String,
    pub songs: Vec<Song>,
}

/// Remove the matching entry, or add `item` at the front. Returns whether it
/// is in the list afterwards.
fn toggle<T>(list: &mut Vec<T>, item: T, same: impl Fn(&T, &T) -> bool) -> bool {
    let before = list.len();
    list.retain(|existing| !same(existing, &item));
    let add = list.len() == before;
    if add {
        list.insert(0, item);
    }
    add
}

impl Library {
    pub fn toggle_like(&mut self, song: Song) -> bool {
        toggle(&mut self.liked, song, |a, b| a.video_id == b.video_id)
    }

    pub fn toggle_saved(&mut self, song: Song) -> bool {
        toggle(&mut self.saved, song, |a, b| a.video_id == b.video_id)
    }

    pub fn toggle_pinned(&mut self, song: Song) -> bool {
        toggle(&mut self.pinned, song, |a, b| a.video_id == b.video_id)
    }

    pub fn toggle_album(&mut self, album: Album) -> bool {
        toggle(&mut self.albums, album, |a, b| a.id == b.id)
    }

    pub fn toggle_playlist(&mut self, playlist: PlaylistCard) -> bool {
        toggle(&mut self.playlists, playlist, |a, b| a.id == b.id)
    }

    /// Hide it from suggestions, or show it again.
    pub fn toggle_hidden(&mut self, hidden: Hidden) -> bool {
        toggle(&mut self.hidden, hidden, |a, b| {
            a.kind == b.kind && a.id == b.id
        })
    }

    pub fn add_recent(&mut self, song: Song) {
        self.recent.retain(|s| s.video_id != song.video_id);
        self.recent.insert(0, song);
        self.recent.truncate(RECENT_LIMIT);
    }

    /// A playlist of the same name is replaced, so importing again updates it.
    pub fn add_local(&mut self, name: String, mut songs: Vec<Song>) {
        let mut seen = std::collections::HashSet::new();
        songs.retain(|s| seen.insert(s.video_id.clone()));
        let existing = self.local.iter().find(|p| p.name == name).map(|p| p.id);
        let id = existing.unwrap_or_else(|| self.local.iter().map(|p| p.id).max().unwrap_or(0) + 1);
        self.local.retain(|p| p.id != id);
        self.local.insert(0, LocalPlaylist { id, name, songs });
    }

    pub fn remove_local(&mut self, id: u64) {
        self.local.retain(|p| p.id != id);
    }

    /// Puts one song at the end of the playlist called `name`, which is made
    /// if there is none. A song already in it stays where it is.
    pub fn add_to_local(&mut self, name: String, song: Song) {
        match self.local.iter_mut().find(|p| p.name == name) {
            Some(playlist) => {
                if !playlist.songs.iter().any(|s| s.video_id == song.video_id) {
                    playlist.songs.push(song);
                }
            }
            None => self.add_local(name, vec![song]),
        }
    }

    pub fn remove_from_local(&mut self, id: u64, video_id: &str) {
        if let Some(playlist) = self.local.iter_mut().find(|p| p.id == id) {
            playlist.songs.retain(|s| s.video_id != video_id);
        }
    }

    /// Reads the library kept at `path`, with the imported playlists beside it.
    pub fn load(path: &Path) -> io::Result<Self> {
        let mut library: Self = read(path)?.unwrap_or_default();
        // Until their first save on their own they are still inside `path`.
        if let Some(local) = read(&imports_file(path))? {
            library.local = local;
        }
        Ok(library)
    }

    /// Writes out the list that changed. Imported playlists can run to
    /// thousands of songs, so they have a file of their own, which is left
    /// alone when a song is merely played or liked.
    pub fn save(&self, path: &Path, changed: Part) -> io::Result<()> {
        let imports = imports_file(path);
        // Also before `path` is first written without them.
        if changed == Part::Local || !imports.exists() {
            write(&imports, &self.local)?;
        }
        if changed == Part::Local {
            return Ok(());
        }
        write(
            path,
            &Main {
                liked: &self.liked,
                recent: &self.recent,
                albums: &self.albums,
                playlists: &self.playlists,
                hidden: &self.hidden,
                saved: &self.saved,
                pinned: &self.pinned,
            },
        )
    }
}

fn imports_file(path: &Path) -> PathBuf {
    path.with_file_name("playlists.json")
}

/// `None` if there is no file. A damaged one is moved aside, so that saving
/// cannot destroy what might still be recovered.
fn read<T: DeserializeOwned>(path: &Path) -> io::Result<Option<T>> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    match serde_json::from_str(&text) {
        Ok(value) => Ok(Some(value)),
        Err(_) => {
            std::fs::rename(path, path.with_extension("json.damaged"))?;
            Ok(None)
        }
    }
}

/// Writes beside the file first, so a crash cannot leave half a file.
fn write(path: &Path, value: &impl Serialize) -> io::Result<()> {
    if let Some(directory) = path.parent() {
        std::fs::create_dir_all(directory)?;
    }
    let temporary = path.with_extension("json.new");
    std::fs::write(&temporary, serde_json::to_vec(value)?)?;
    std::fs::rename(temporary, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hidden(kind: HiddenKind, id: &str) -> Hidden {
        Hidden {
            kind,
            id: id.into(),
            name: id.into(),
        }
    }

    #[test]
    fn hides_and_shows_again() {
        let mut library = Library::default();
        assert!(library.toggle_hidden(hidden(HiddenKind::Song, "a")));
        // The same id as something else is another thing.
        assert!(library.toggle_hidden(hidden(HiddenKind::Artist, "a")));
        assert!(!library.toggle_hidden(hidden(HiddenKind::Song, "a")));
        assert_eq!(library.hidden, [hidden(HiddenKind::Artist, "a")]);
    }

    #[test]
    fn reads_a_library_saved_before_there_was_a_hidden_list() {
        let library: Library = serde_json::from_str(r#"{"liked": []}"#).unwrap();
        assert!(library.hidden.is_empty());
    }

    fn song(id: &str) -> Song {
        Song {
            video_id: id.into(),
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

    #[test]
    fn liking_twice_removes() {
        let mut library = Library::default();
        assert!(library.toggle_like(song("a")));
        assert!(library.toggle_like(song("b")));
        assert_eq!(library.liked[0].video_id, "b");
        assert!(!library.toggle_like(song("a")));
        assert_eq!(library.liked.len(), 1);
    }

    #[test]
    fn recent_moves_to_the_front_and_stays_short() {
        let mut library = Library::default();
        for n in 0..RECENT_LIMIT + 5 {
            library.add_recent(song(&n.to_string()));
        }
        library.add_recent(song("10"));
        assert_eq!(library.recent.len(), RECENT_LIMIT);
        assert_eq!(library.recent[0].video_id, "10");
        assert_eq!(
            library.recent.iter().filter(|s| s.video_id == "10").count(),
            1
        );
    }

    #[test]
    fn importing_again_replaces_the_playlist() {
        let mut library = Library::default();
        library.add_local("Road".into(), vec![song("a"), song("a"), song("b")]);
        library.add_local("Gym".into(), vec![song("c")]);
        assert_eq!(library.local[1].songs.len(), 2);
        library.add_local("Road".into(), vec![song("d")]);
        assert_eq!(library.local.len(), 2);
        assert_eq!((library.local[0].id, library.local[0].songs.len()), (1, 1));
        library.remove_local(1);
        assert_eq!(library.local[0].name, "Gym");
    }

    #[test]
    fn adds_and_removes_one_song_of_a_playlist() {
        let mut library = Library::default();
        library.add_to_local("Road".into(), song("a"));
        library.add_to_local("Road".into(), song("b"));
        library.add_to_local("Road".into(), song("a"));
        let ids = |library: &Library| -> Vec<String> {
            let songs = &library.local[0].songs;
            songs.iter().map(|s| s.video_id.clone()).collect()
        };
        assert_eq!(ids(&library), ["a", "b"]);
        library.remove_from_local(library.local[0].id, "a");
        assert_eq!(ids(&library), ["b"]);
    }

    #[test]
    fn keeps_saved_and_pinned_songs() {
        let directory = std::env::temp_dir().join(format!("kaiser-pins-{}", std::process::id()));
        let path = directory.join("library.json");
        let mut library = Library::default();
        assert!(library.toggle_saved(song("a")));
        assert!(library.toggle_pinned(song("b")));
        library.save(&path, Part::Saved).unwrap();
        assert_eq!(Library::load(&path).unwrap(), library);
        assert!(!library.toggle_pinned(song("b")));
        assert!(library.pinned.is_empty());
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn saves_loads_and_keeps_damaged_files() {
        let directory = std::env::temp_dir().join(format!("kaiser-test-{}", std::process::id()));
        let path = directory.join("library.json");
        assert_eq!(Library::load(&path).unwrap(), Library::default());

        let mut library = Library::default();
        library.toggle_like(song("a"));
        library.save(&path, Part::Liked).unwrap();
        assert_eq!(Library::load(&path).unwrap(), library);

        std::fs::write(&path, "not json").unwrap();
        assert_eq!(Library::load(&path).unwrap(), Library::default());
        assert!(path.with_extension("json.damaged").exists());
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn keeps_imports_in_a_file_of_their_own() {
        let directory = std::env::temp_dir().join(format!("kaiser-split-{}", std::process::id()));
        let path = directory.join("library.json");
        let imports = directory.join("playlists.json");
        std::fs::create_dir_all(&directory).unwrap();
        // As saved by a version that kept everything in one file.
        let mut library = Library::default();
        library.add_local("Road".into(), vec![song("a")]);
        std::fs::write(&path, serde_json::to_vec(&library).unwrap()).unwrap();
        assert_eq!(Library::load(&path).unwrap(), library);

        library.toggle_like(song("b"));
        library.save(&path, Part::Liked).unwrap();
        assert_eq!(Library::load(&path).unwrap(), library);
        assert!(!std::fs::read_to_string(&path).unwrap().contains("Road"));

        // Liking does not touch the imports; removing one does.
        std::fs::write(&imports, "[]").unwrap();
        library.save(&path, Part::Liked).unwrap();
        assert_eq!(std::fs::read_to_string(&imports).unwrap(), "[]");
        library.add_local("Gym".into(), vec![song("c")]);
        library.save(&path, Part::Local).unwrap();
        assert_eq!(Library::load(&path).unwrap(), library);
        std::fs::remove_dir_all(directory).unwrap();
    }
}
