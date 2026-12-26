//! The full YouTube Music session, for those who want their own home page and
//! radios in the app. No official way gives that, so the user copies the cookies
//! of their browser; they are kept in the [`Vault`].

use std::sync::Arc;
use std::sync::Mutex;

use kaiser_api::Client;
use kaiser_api::model::{PlaylistCard, Thumbnail};
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::loopback::browse;
use crate::vault::Vault;

const NAME: &str = "youtube";
const SITE: &str = "https://music.youtube.com";

#[derive(Serialize, Deserialize)]
struct Kept {
    cookie: String,
    name: String,
}

pub struct Youtube {
    vault: Arc<Vault>,
    /// Name of the connected account.
    name: Mutex<Option<String>>,
}

#[derive(Serialize)]
pub struct Status {
    name: Option<String>,
    photo: Vec<Thumbnail>,
}

impl Youtube {
    /// Signs `client` in again with what was kept.
    pub fn new(vault: Arc<Vault>, client: &Client) -> Self {
        let name = vault
            .load::<Kept>(NAME)
            .filter(|kept| client.sign_in(&kept.cookie).is_ok())
            .map(|kept| kept.name);
        Self {
            vault,
            name: Mutex::new(name),
        }
    }

    fn name(&self) -> Option<String> {
        self.name.lock().ok()?.clone()
    }

    /// Checks that the cookies work before keeping them.
    async fn take(&self, client: &Client, cookie: &str) -> Result<Status, String> {
        client.sign_in(cookie).map_err(|e| e.to_string())?;
        let account = match client.account().await {
            Ok(Some(account)) => account,
            other => {
                self.restore(client);
                return Err(match other {
                    Err(error) => error.to_string(),
                    Ok(_) => "YouTube does not accept those cookies; sign in again.".into(),
                });
            }
        };
        let kept = Kept {
            cookie: cookie.trim().into(),
            name: account.name.clone(),
        };
        self.vault
            .save(NAME, &kept)
            .map_err(|e| format!("could not save the sign-in: {e}"))?;
        *self.name.lock().map_err(|e| e.to_string())? = Some(kept.name.clone());
        Ok(Status {
            name: Some(kept.name),
            photo: account.photo,
        })
    }

    /// Back to the account from before a sign-in that failed, if any.
    fn restore(&self, client: &Client) {
        client.sign_out();
        if let Some(kept) = self.vault.load::<Kept>(NAME) {
            let _ = client.sign_in(&kept.cookie);
        }
    }
}

#[tauri::command]
pub async fn youtube_status(
    youtube: State<'_, Youtube>,
    client: State<'_, Client>,
) -> Result<Status, String> {
    let name = youtube.name();
    // The picture is nice to have; being offline is not being signed out.
    let photo = match name {
        Some(_) => client.account().await.ok().flatten(),
        None => None,
    };
    let photo = photo.map(|account| account.photo).unwrap_or_default();
    Ok(Status { name, photo })
}

/// The `Cookie` header, pasted by the user from their browser.
#[tauri::command]
pub async fn youtube_paste(
    youtube: State<'_, Youtube>,
    client: State<'_, Client>,
    cookie: String,
) -> Result<Status, String> {
    youtube.take(&client, &cookie).await
}

/// Where those cookies come from, in the user's own browser.
#[tauri::command]
pub fn open_youtube_music() -> Result<(), String> {
    browse(SITE).map_err(|e| format!("could not open the browser: {e}"))
}

#[tauri::command]
pub fn youtube_disconnect(
    youtube: State<'_, Youtube>,
    client: State<'_, Client>,
) -> Result<Status, String> {
    client.sign_out();
    youtube
        .vault
        .remove(NAME)
        .map_err(|e| format!("could not delete the sign-in: {e}"))?;
    *youtube.name.lock().map_err(|e| e.to_string())? = None;
    Ok(Status {
        name: None,
        photo: Vec::new(),
    })
}

#[tauri::command]
pub async fn youtube_playlists(client: State<'_, Client>) -> Result<Vec<PlaylistCard>, String> {
    client.library_playlists().await.map_err(|e| e.to_string())
}
