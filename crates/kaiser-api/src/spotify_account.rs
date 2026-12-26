//! A user's own Spotify account, through the official Web API: signing in,
//! listing their playlists and reading the songs to import.

use std::time::Duration;

use serde_json::Value;

use crate::model::{AccountPlaylist, ImportList, Tokens};
use crate::oauth::{self, Login, form};
use crate::parse::spotify_web as parse;
use crate::{Client, Error, Result};

const AUTHORIZE_URL: &str = "https://accounts.spotify.com/authorize";
const TOKEN_URL: &str = "https://accounts.spotify.com/api/token";
const API: &str = "https://api.spotify.com/v1";
/// Read their playlists, private ones included, and their saved songs.
const SCOPES: &str = "playlist-read-private user-library-read";
/// Longer waits than this are left to the user.
const LONGEST_WAIT: u64 = 30;
const PLAYLIST_PAGES: usize = 20;
const SONG_PAGES: usize = 200;

/// `client_id` is that of an app the user made in Spotify's dashboard, with
/// `redirect` registered for it.
pub fn login(client_id: &str, redirect: &str) -> Result<Login> {
    oauth::login(
        AUTHORIZE_URL,
        &[
            ("client_id", client_id),
            ("redirect_uri", redirect),
            ("scope", SCOPES),
        ],
    )
}

impl Client {
    async fn spotify_tokens(&self, pairs: &[(&str, &str)]) -> Result<Tokens> {
        let reply = self.transport().oauth_post(TOKEN_URL, form(pairs)).await?;
        crate::parse::oauth::tokens("Spotify", reply.status, &reply.body)
    }

    /// Trades the code of a finished [`login`] for tokens.
    pub async fn spotify_sign_in(
        &self,
        client_id: &str,
        code: &str,
        redirect: &str,
        verifier: &str,
    ) -> Result<Tokens> {
        self.spotify_tokens(&[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect),
            ("client_id", client_id),
            ("code_verifier", verifier),
        ])
        .await
    }

    /// A new access token. Keep the new refresh token if one comes with it.
    pub async fn spotify_refresh(&self, client_id: &str, refresh: &str) -> Result<Tokens> {
        self.spotify_tokens(&[
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh),
            ("client_id", client_id),
        ])
        .await
    }

    async fn spotify_read(&self, url: &str, access: &str) -> Result<Value> {
        for attempt in 0.. {
            let reply = self.transport().oauth_get(API, url, access).await?;
            let said = reply.body["error"]["message"].as_str().unwrap_or_default();
            return match (reply.status, reply.retry_after) {
                (200, _) => Ok(reply.body),
                (401, _) => Err(Error::SignedOut("Spotify")),
                (403, _) => Err(Error::Account(format!(
                    "Spotify said no ({said}). Your Spotify app needs its owner to have Premium, \
                     and your account listed under its User Management"
                ))),
                (404, _) => Err(Error::Account(
                    "Spotify does not let apps read this playlist".into(),
                )),
                (429, Some(seconds)) if seconds <= LONGEST_WAIT && attempt < 3 => {
                    tokio::time::sleep(Duration::from_secs(seconds + 1)).await;
                    continue;
                }
                (429, _) => Err(Error::Account(
                    "Spotify asks for a longer pause; try again later".into(),
                )),
                (status, _) => Err(Error::Status {
                    endpoint: "Spotify",
                    status,
                    body: said.into(),
                }),
            };
        }
        unreachable!("the loop only ends by returning")
    }

    /// The name of the account `access` belongs to.
    pub async fn spotify_name(&self, access: &str) -> Result<String> {
        parse::profile(&self.spotify_read(&format!("{API}/me"), access).await?)
    }

    pub async fn spotify_playlists(&self, access: &str) -> Result<Vec<AccountPlaylist>> {
        let mut found = Vec::new();
        let mut next = Some(format!("{API}/me/playlists?limit=50"));
        for _ in 0..PLAYLIST_PAGES {
            let Some(url) = next.take() else { break };
            let page = parse::playlists(&self.spotify_read(&url, access).await?)?;
            found.extend(page.items);
            next = page.next;
        }
        Ok(found)
    }

    /// The songs of the playlist `id`, or the saved ("liked") songs without it,
    /// ready to be matched like any other import.
    pub async fn spotify_songs(
        &self,
        access: &str,
        id: Option<&str>,
        name: &str,
    ) -> Result<ImportList> {
        let mut next = Some(match id {
            Some(id) if id.bytes().all(|b| b.is_ascii_alphanumeric()) => {
                format!("{API}/playlists/{id}/items?limit=100")
            }
            Some(_) => return Err(Error::Account("not a Spotify playlist id".into())),
            None => format!("{API}/me/tracks?limit=50"),
        });
        let mut tracks = Vec::new();
        for _ in 0..SONG_PAGES {
            let Some(url) = next.take() else { break };
            let page = parse::tracks(&self.spotify_read(&url, access).await?)?;
            tracks.extend(page.items);
            next = page.next;
        }
        Ok(ImportList {
            name: name.into(),
            tracks,
            truncated: next.is_some(),
        })
    }
}
