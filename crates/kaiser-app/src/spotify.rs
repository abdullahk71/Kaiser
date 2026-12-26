//! The connected Spotify account. The user signs in on Spotify's own site in
//! their browser.

use std::sync::Arc;

use kaiser_api::model::{AccountPlaylist, ImportList};
use kaiser_api::{Client, spotify_account};
use tauri::State;

use crate::linked::{Account, Linked, Status};
use crate::loopback::{Callback, browse};
use crate::vault::Vault;

/// Spotify wants the address registered in the user's app, port and all.
const PORT: u16 = 8898;
const PATH: &str = "/callback";

pub struct Spotify(Linked);

impl Spotify {
    pub fn new(vault: Arc<Vault>) -> Self {
        Self(Linked::new(vault, "spotify"))
    }

    async fn status(&self) -> Status {
        self.0
            .status(format!("http://127.0.0.1:{PORT}{PATH}"))
            .await
    }

    async fn access(&self, client: &Client) -> Result<String, String> {
        self.0
            .access(|account| async move {
                client
                    .spotify_refresh(&account.client_id, &account.refresh)
                    .await
            })
            .await
    }

    async fn sign_in(&self, client: &Client, client_id: &str) -> Result<(), String> {
        let callback = Callback::bind(PORT, PATH).await?;
        let login =
            spotify_account::login(client_id, &callback.redirect).map_err(|e| e.to_string())?;
        let (code, visit) = callback.code(&login, "Spotify", browse).await?;

        let signed = async {
            let tokens = client
                .spotify_sign_in(client_id, &code, &callback.redirect, &login.verifier)
                .await
                .map_err(|e| e.to_string())?;
            let account = Account {
                client_id: client_id.into(),
                secret: String::new(),
                refresh: tokens
                    .refresh
                    .clone()
                    .ok_or("Spotify sent no way to stay signed in.")?,
                name: client
                    .spotify_name(&tokens.access)
                    .await
                    .map_err(|e| e.to_string())?,
                photo: Vec::new(),
            };
            self.0.keep(account, &tokens).await
        }
        .await;
        visit
            .finish(match signed {
                Ok(()) => "Spotify is connected. You can close this tab and go back to Kaiser.",
                Err(_) => "Connecting did not work. Kaiser says why.",
            })
            .await;
        signed
    }
}

#[tauri::command]
pub async fn spotify_status(spotify: State<'_, Spotify>) -> Result<Status, String> {
    Ok(spotify.status().await)
}

#[tauri::command]
pub async fn spotify_connect(
    spotify: State<'_, Spotify>,
    client: State<'_, Client>,
    client_id: String,
) -> Result<Status, String> {
    let client_id = client_id.trim();
    if client_id.is_empty() || !client_id.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err("A Client ID is letters and digits only.".into());
    }
    spotify
        .0
        .waiting(spotify.sign_in(&client, client_id))
        .await?;
    Ok(spotify.status().await)
}

/// Stops waiting for the browser.
#[tauri::command]
pub fn spotify_cancel(spotify: State<'_, Spotify>) {
    spotify.0.cancel();
}

#[tauri::command]
pub async fn spotify_disconnect(spotify: State<'_, Spotify>) -> Result<Status, String> {
    spotify.0.forget().await?;
    Ok(spotify.status().await)
}

#[tauri::command]
pub async fn spotify_playlists(
    spotify: State<'_, Spotify>,
    client: State<'_, Client>,
) -> Result<Vec<AccountPlaylist>, String> {
    let access = spotify.access(&client).await?;
    client
        .spotify_playlists(&access)
        .await
        .map_err(|e| e.to_string())
}

/// The songs of one playlist, or the liked songs without an `id`.
#[tauri::command]
pub async fn spotify_songs(
    spotify: State<'_, Spotify>,
    client: State<'_, Client>,
    id: Option<String>,
    name: String,
) -> Result<ImportList, String> {
    let access = spotify.access(&client).await?;
    client
        .spotify_songs(&access, id.as_deref(), &name)
        .await
        .map_err(|e| e.to_string())
}
