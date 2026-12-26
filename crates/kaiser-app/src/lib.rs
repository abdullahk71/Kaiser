//! The app shell, shared by every platform. Rust here only hands calls to
//! `kaiser-api`; everything visible lives in `ui/`.

#[cfg(target_os = "android")]
mod android;
mod audio;
mod commands;
mod discord;
mod google;
#[cfg(target_os = "ios")]
mod ios;
mod linked;
mod loopback;
mod outputs;
mod spotify;
#[cfg(desktop)]
mod tray;
mod vault;
#[cfg(desktop)]
mod window_state;
mod youtube;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::Manager;

/// Whether closing the window leaves the app running. The page decides, as it
/// keeps the listener's settings.
#[derive(Default)]
pub struct Background(AtomicBool);

impl Background {
    pub fn set(&self, on: bool) {
        self.0.store(on, Ordering::Relaxed);
    }
}

#[cfg(desktop)]
fn window_event(window: &tauri::Window, event: &tauri::WindowEvent) {
    // Events can come before setup has made the state.
    let Some(place) = window.try_state::<window_state::WindowState>() else {
        return;
    };
    match event {
        tauri::WindowEvent::Moved(_) | tauri::WindowEvent::Resized(_) => place.track(window),
        tauri::WindowEvent::CloseRequested { api, .. } => {
            place.save();
            // Without an icon to come back by, closing must close.
            let stay = window.state::<Background>().0.load(Ordering::Relaxed);
            if stay && window.app_handle().tray_by_id(tray::ID).is_some() {
                api.prevent_close();
                tray::hide(window.app_handle());
            }
        }
        _ => {}
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let client = kaiser_api::Client::new().expect("could not set up the HTTP client");
    let builder = tauri::Builder::default();
    // Opening the app again shows the one already running. A run with its own
    // data, as tests make, stays apart from it.
    #[cfg(desktop)]
    let builder = if std::env::var_os("KAISER_DATA_DIR").is_none() {
        builder.plugin(tauri_plugin_single_instance::init(|app, _, _| {
            tray::show(app)
        }))
    } else {
        builder
    };
    #[cfg(desktop)]
    let builder = builder.on_window_event(window_event);
    builder
        .manage(client)
        .manage(discord::Discord::default())
        .manage(Background::default())
        .register_asynchronous_uri_scheme_protocol("stream", |context, request, responder| {
            let app = context.app_handle().clone();
            tauri::async_runtime::spawn(async move {
                let client = app.state::<kaiser_api::Client>();
                let offline = app.state::<kaiser_api::offline::Offline>();
                responder.respond(audio::serve(&client, &offline, &request).await);
            });
        })
        .setup(|app| {
            // The override lets a test run without touching the real library.
            let directory = match std::env::var_os("KAISER_DATA_DIR") {
                Some(directory) => directory.into(),
                None => app.path().app_data_dir()?,
            };
            app.state::<kaiser_api::Client>()
                .keep_visitor_in(directory.join("visitor.json"));
            #[cfg(target_os = "android")]
            android::remember(app.handle(), &directory);
            #[cfg(target_os = "ios")]
            {
                ios::play_as_music();
                if let Some(window) = app.get_webview_window("main") {
                    ios::fill_the_screen(&window);
                }
            }
            let vault = Arc::new(vault::Vault::new(directory.clone()));
            app.manage(spotify::Spotify::new(vault.clone()));
            app.manage(google::Google::new(vault.clone()));
            app.manage(youtube::Youtube::new(
                vault,
                &app.state::<kaiser_api::Client>(),
            ));
            app.manage(commands::Saved::open(directory.join("library.json"))?);
            app.manage(kaiser_api::offline::Offline::open(
                directory.join("offline"),
            ));
            app.manage(kaiser_api::import::Matches::open(
                directory.join("matches.json"),
            ));
            #[cfg(desktop)]
            {
                let place = window_state::WindowState::open(directory.join("window.json"));
                if let Some(window) = app.get_webview_window("main") {
                    place.restore(&window);
                }
                app.manage(place);
                if let Err(error) = tray::create(app) {
                    eprintln!("no tray icon: {error}");
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::suggestions,
            commands::search_songs,
            commands::search_artists,
            commands::search_albums,
            commands::more_songs,
            commands::more_artists,
            commands::more_albums,
            commands::home,
            commands::explore,
            commands::charts,
            commands::category,
            commands::more_feed,
            commands::album,
            commands::artist,
            commands::playlist,
            commands::more_playlist_tracks,
            commands::radio,
            commands::more_radio,
            commands::lyrics,
            commands::stream,
            commands::forget_stream,
            commands::set_window_icon,
            commands::set_close_to_tray,
            commands::toggle_hidden,
            commands::library,
            commands::offline_list,
            commands::offline_download,
            commands::offline_remove,
            commands::offline_clear,
            commands::offline_listened,
            commands::offline_plan,
            outputs::name_outputs,
            commands::toggle_like,
            commands::toggle_saved,
            commands::toggle_pinned,
            commands::toggle_album,
            commands::toggle_playlist,
            commands::add_recent,
            commands::import_link,
            commands::import_file,
            commands::find_song,
            commands::add_local,
            commands::remove_local,
            commands::add_to_local,
            commands::remove_from_local,
            discord::discord_presence,
            spotify::spotify_status,
            spotify::spotify_connect,
            spotify::spotify_cancel,
            spotify::spotify_disconnect,
            spotify::spotify_playlists,
            spotify::spotify_songs,
            youtube::youtube_status,
            youtube::youtube_paste,
            youtube::open_youtube_music,
            google::google_status,
            google::google_connect,
            google::google_cancel,
            google::google_disconnect,
            google::google_playlists,
            google::google_songs,
            youtube::youtube_disconnect,
            youtube::youtube_playlists,
        ])
        .run(tauri::generate_context!())
        .expect("could not start the window");
}
