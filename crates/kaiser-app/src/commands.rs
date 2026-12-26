//! What the UI can ask for. Errors cross over as text.

use std::path::PathBuf;
use std::sync::Mutex;

use kaiser_api::Client;
use kaiser_api::import::Matches;
use kaiser_api::library::{Hidden, Library, Part};
use kaiser_api::model::{
    Album, AlbumDetails, Artist, ArtistDetails, Charts, Feed, ImportList, ImportTrack, Lyrics,
    Page, PlaylistCard, PlaylistDetails, Song, Stream, Suggestions,
};
use kaiser_api::offline::{Download, Offline};
use serde_json::{Value, json};
use tauri::State;

type Answer<T> = Result<T, String>;

/// Commands that forward to a `Client` method, with at most one string.
macro_rules! forward {
    ($($name:ident($($argument:ident)?) -> $output:ty;)*) => {
        $(
            #[tauri::command]
            pub async fn $name(
                client: State<'_, Client>,
                $($argument: String)?
            ) -> Answer<$output> {
                client.$name($(&$argument)?).await.map_err(|e| e.to_string())
            }
        )*
    };
}

forward! {
    suggestions(input) -> Suggestions;
    search_songs(query) -> Page<Song>;
    search_artists(query) -> Page<Artist>;
    search_albums(query) -> Page<Album>;
    more_songs(token) -> Page<Song>;
    more_artists(token) -> Page<Artist>;
    more_albums(token) -> Page<Album>;
    home() -> Feed;
    explore() -> Feed;
    category(params) -> Feed;
    more_feed(token) -> Feed;
    album(id) -> AlbumDetails;
    artist(id) -> ArtistDetails;
    playlist(id) -> PlaylistDetails;
    more_playlist_tracks(token) -> Page<Song>;
    radio(video_id) -> Page<Song>;
    more_radio(token) -> Page<Song>;
    lyrics(video_id) -> Option<Lyrics>;
    stream(video_id) -> Stream;
    import_link(link) -> ImportList;
}

#[tauri::command]
pub async fn import_file(
    client: State<'_, Client>,
    name: String,
    text: String,
) -> Answer<Vec<ImportList>> {
    client.import_file(&name, &text).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn find_song(
    client: State<'_, Client>,
    matches: State<'_, Matches>,
    track: ImportTrack,
) -> Answer<Option<Song>> {
    if let Some(song) = matches.get(&track) {
        return Ok(Some(song));
    }
    let found = client.find_song(&track).await.map_err(|e| e.to_string())?;
    if let Some(song) = &found {
        // Failing to remember only means looking it up again some day.
        let _ = matches.remember(&track, song);
    }
    Ok(found)
}

#[tauri::command]
pub async fn charts(client: State<'_, Client>, country: Option<String>) -> Answer<Charts> {
    client
        .charts(country.as_deref())
        .await
        .map_err(|e| e.to_string())
}

// ---- songs kept on the device ----------------------------------------------

#[tauri::command]
pub async fn offline_list(offline: State<'_, Offline>) -> Answer<Vec<Download>> {
    Ok(offline.downloads())
}

#[tauri::command]
pub async fn offline_download(
    client: State<'_, Client>,
    offline: State<'_, Offline>,
    song: Song,
    manual: bool,
) -> Answer<Download> {
    client
        .download(&offline, song, manual)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn offline_remove(offline: State<'_, Offline>, video_id: String) -> Answer<()> {
    offline.remove(&video_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn offline_clear(offline: State<'_, Offline>) -> Answer<()> {
    offline.clear().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn offline_listened(offline: State<'_, Offline>, song: Song) -> Answer<()> {
    offline.listened(song).map_err(|e| e.to_string())
}

/// What is still to be downloaded to have the `limit` most heard songs.
#[tauri::command]
pub async fn offline_plan(offline: State<'_, Offline>, limit: usize) -> Answer<Vec<Song>> {
    offline.plan(limit).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_close_to_tray(background: State<'_, crate::Background>, on: bool) {
    background.set(on);
}

/// The window's icon follows the theme. `rgba` is a square picture.
#[tauri::command]
pub fn set_window_icon(window: tauri::WebviewWindow, rgba: Vec<u8>, size: u32) -> Answer<()> {
    if size > 256 || rgba.len() != (size * size * 4) as usize {
        return Err("not a small square picture".into());
    }
    // Phones have no window icons.
    #[cfg(desktop)]
    {
        use tauri::Manager;
        let icon = tauri::image::Image::new_owned(rgba, size, size);
        if let Some(tray) = window.app_handle().tray_by_id(crate::tray::ID) {
            tray.set_icon(Some(icon.clone()))
                .map_err(|e| e.to_string())?;
        }
        window.set_icon(icon).map_err(|e| e.to_string())?;
    }
    #[cfg(mobile)]
    let _ = window;
    Ok(())
}

#[tauri::command]
pub fn forget_stream(client: State<'_, Client>, video_id: String) {
    client.forget_stream(&video_id);
}

/// The library and the file it is kept in.
pub struct Saved {
    library: Mutex<Library>,
    file: PathBuf,
}

impl Saved {
    pub fn open(file: PathBuf) -> std::io::Result<Self> {
        Ok(Self {
            library: Mutex::new(Library::load(&file)?),
            file,
        })
    }

    /// Apply a change, write it out and return the list it touched.
    fn change(&self, part: Part, change: impl FnOnce(&mut Library)) -> Answer<Value> {
        let mut library = self.library.lock().map_err(|e| e.to_string())?;
        change(&mut library);
        library
            .save(&self.file, part)
            .map_err(|e| format!("could not save the library: {e}"))?;
        let (name, list) = match part {
            Part::Liked => ("liked", serde_json::to_value(&library.liked)),
            Part::Recent => ("recent", serde_json::to_value(&library.recent)),
            Part::Albums => ("albums", serde_json::to_value(&library.albums)),
            Part::Playlists => ("playlists", serde_json::to_value(&library.playlists)),
            Part::Local => ("local", serde_json::to_value(&library.local)),
            Part::Hidden => ("hidden", serde_json::to_value(&library.hidden)),
            Part::Saved => ("saved", serde_json::to_value(&library.saved)),
            Part::Pinned => ("pinned", serde_json::to_value(&library.pinned)),
        };
        Ok(json!({ name: list.map_err(|e| e.to_string())? }))
    }
}

// `async`, though nothing is awaited, so that reading and writing happen away
// from the thread that draws the window.

#[tauri::command]
pub async fn library(saved: State<'_, Saved>) -> Answer<Library> {
    Ok(saved.library.lock().map_err(|e| e.to_string())?.clone())
}

#[tauri::command]
pub async fn toggle_like(saved: State<'_, Saved>, song: Song) -> Answer<Value> {
    saved.change(Part::Liked, |l| {
        l.toggle_like(song);
    })
}

#[tauri::command]
pub async fn toggle_saved(saved: State<'_, Saved>, song: Song) -> Answer<Value> {
    saved.change(Part::Saved, |l| {
        l.toggle_saved(song);
    })
}

#[tauri::command]
pub async fn toggle_pinned(saved: State<'_, Saved>, song: Song) -> Answer<Value> {
    saved.change(Part::Pinned, |l| {
        l.toggle_pinned(song);
    })
}

#[tauri::command]
pub async fn toggle_album(saved: State<'_, Saved>, album: Album) -> Answer<Value> {
    saved.change(Part::Albums, |l| {
        l.toggle_album(album);
    })
}

#[tauri::command]
pub async fn toggle_playlist(saved: State<'_, Saved>, playlist: PlaylistCard) -> Answer<Value> {
    saved.change(Part::Playlists, |l| {
        l.toggle_playlist(playlist);
    })
}

#[tauri::command]
pub async fn toggle_hidden(saved: State<'_, Saved>, hidden: Hidden) -> Answer<Value> {
    saved.change(Part::Hidden, |l| {
        l.toggle_hidden(hidden);
    })
}

#[tauri::command]
pub async fn add_recent(saved: State<'_, Saved>, song: Song) -> Answer<Value> {
    saved.change(Part::Recent, |l| l.add_recent(song))
}

#[tauri::command]
pub async fn add_local(saved: State<'_, Saved>, name: String, songs: Vec<Song>) -> Answer<Value> {
    saved.change(Part::Local, |l| l.add_local(name, songs))
}

#[tauri::command]
pub async fn remove_local(saved: State<'_, Saved>, id: u64) -> Answer<Value> {
    saved.change(Part::Local, |l| l.remove_local(id))
}

#[tauri::command]
pub async fn add_to_local(saved: State<'_, Saved>, name: String, song: Song) -> Answer<Value> {
    saved.change(Part::Local, |l| l.add_to_local(name, song))
}

#[tauri::command]
pub async fn remove_from_local(
    saved: State<'_, Saved>,
    id: u64,
    video_id: String,
) -> Answer<Value> {
    saved.change(Part::Local, |l| l.remove_from_local(id, &video_id))
}
