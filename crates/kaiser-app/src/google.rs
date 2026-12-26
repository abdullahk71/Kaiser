//! The connected Google account, for copying the user's YouTube playlists and
//! liked music. They sign in on Google's own page in their browser, where they
//! usually are signed in already, and allow reading only.

use std::sync::Arc;

use kaiser_api::model::{AccountPlaylist, ImportList};
use kaiser_api::{Client, google_account};
use tauri::State;

use crate::linked::{Account, Linked, Status};
use crate::loopback::{Callback, browse};
use crate::vault::Vault;

pub struct Google(Linked);

impl Google {
    pub fn new(vault: Arc<Vault>) -> Self {
        Self(Linked::new(vault, "google"))
    }

    async fn status(&self) -> Status {
        self.0.status(String::new()).await
    }

    async fn access(&self, client: &Client) -> Result<String, String> {
        self.0
            .access(|account| async move {
                client
                    .google_refresh(&account.client_id, &account.secret, &account.refresh)
                    .await
            })
            .await
    }

    async fn sign_in(&self, client: &Client, client_id: &str, secret: &str) -> Result<(), String> {
        // Desktop clients may come back on any port.
        let callback = Callback::bind(0, "").await?;
        let login =
            google_account::login(client_id, &callback.redirect).map_err(|e| e.to_string())?;
        let (code, visit) = callback.code(&login, "Google", browse).await?;

        let signed = async {
            let tokens = client
                .google_sign_in(
                    client_id,
                    secret,
                    &code,
                    &callback.redirect,
                    &login.verifier,
                )
                .await
                .map_err(|e| e.to_string())?;
            let channel = client
                .google_channel(&tokens.access)
                .await
                .map_err(|e| e.to_string())?;
            let account = Account {
                client_id: client_id.into(),
                secret: secret.into(),
                refresh: tokens
                    .refresh
                    .clone()
                    .ok_or("Google sent no way to stay signed in.")?,
                name: channel.name,
                photo: channel.photo,
            };
            self.0.keep(account, &tokens).await
        }
        .await;
        visit
            .finish(match signed {
                Ok(()) => "YouTube is connected. You can close this tab and go back to Kaiser.",
                Err(_) => "Connecting did not work. Kaiser says why.",
            })
            .await;
        signed
    }
}

#[tauri::command]
pub async fn google_status(google: State<'_, Google>) -> Result<Status, String> {
    Ok(google.status().await)
}

#[tauri::command]
pub async fn google_connect(
    google: State<'_, Google>,
    client: State<'_, Client>,
    client_id: String,
    client_secret: String,
) -> Result<Status, String> {
    let plain = |text: &str| {
        !text.is_empty()
            && text
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    };
    let (client_id, secret) = (client_id.trim(), client_secret.trim());
    if !plain(client_id) || !plain(secret) {
        return Err("Paste the Client ID and the client secret of a Desktop app client.".into());
    }
    google
        .0
        .waiting(google.sign_in(&client, client_id, secret))
        .await?;
    Ok(google.status().await)
}

#[tauri::command]
pub fn google_cancel(google: State<'_, Google>) {
    google.0.cancel();
}

/// Forgets the sign-in here and takes the permission back at Google.
#[tauri::command]
pub async fn google_disconnect(
    google: State<'_, Google>,
    client: State<'_, Client>,
) -> Result<Status, String> {
    if let Some(account) = google.0.forget().await? {
        // Being offline must not keep it connected here.
        let _ = client.google_revoke(&account.refresh).await;
    }
    Ok(google.status().await)
}

#[tauri::command]
pub async fn google_playlists(
    google: State<'_, Google>,
    client: State<'_, Client>,
) -> Result<Vec<AccountPlaylist>, String> {
    let access = google.access(&client).await?;
    client
        .google_playlists(&access)
        .await
        .map_err(|e| e.to_string())
}

/// The songs of one playlist, or the liked music without an `id`.
#[tauri::command]
pub async fn google_songs(
    google: State<'_, Google>,
    client: State<'_, Client>,
    id: Option<String>,
    name: String,
) -> Result<ImportList, String> {
    let access = google.access(&client).await?;
    client
        .google_songs(&access, id.as_deref(), &name)
        .await
        .map_err(|e| e.to_string())
}
