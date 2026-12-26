//! A user's own YouTube library through Google's official YouTube Data API,
//! signed in with OAuth in their browser. It is read only: playlists and liked
//! music, to be copied into Kaiser.
//!
//! The user brings their own OAuth client ("Desktop app") from the Google
//! Cloud console. Each call costs one unit of its daily quota.

use std::collections::HashMap;

use serde_json::Value;

use crate::model::{AccountInfo, AccountPlaylist, ImportList, ImportTrack, Song, Tokens};
use crate::oauth::{self, Login, form};
use crate::parse::google as parse;
use crate::{Client, Error, Result};

const AUTHORIZE_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const REVOKE_URL: &str = "https://oauth2.googleapis.com/revoke";
const API: &str = "https://www.googleapis.com/youtube/v3";
const SCOPE: &str = "https://www.googleapis.com/auth/youtube.readonly";
/// Fifty entries a page. YouTube itself stops liked videos at 1,000.
const PAGES: usize = 100;
const BATCH: usize = 50;

/// `redirect` is a loopback address; desktop clients need not register it.
pub fn login(client_id: &str, redirect: &str) -> Result<Login> {
    oauth::login(
        AUTHORIZE_URL,
        &[
            ("client_id", client_id),
            ("redirect_uri", redirect),
            ("scope", SCOPE),
        ],
    )
}

impl Client {
    async fn google_tokens(&self, pairs: &[(&str, &str)]) -> Result<Tokens> {
        let reply = self.transport().oauth_post(TOKEN_URL, form(pairs)).await?;
        crate::parse::oauth::tokens("Google", reply.status, &reply.body)
    }

    /// Trades the code of a finished [`login`] for tokens.
    pub async fn google_sign_in(
        &self,
        client_id: &str,
        secret: &str,
        code: &str,
        redirect: &str,
        verifier: &str,
    ) -> Result<Tokens> {
        self.google_tokens(&[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect),
            ("client_id", client_id),
            ("client_secret", secret),
            ("code_verifier", verifier),
        ])
        .await
    }

    pub async fn google_refresh(
        &self,
        client_id: &str,
        secret: &str,
        refresh: &str,
    ) -> Result<Tokens> {
        self.google_tokens(&[
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh),
            ("client_id", client_id),
            ("client_secret", secret),
        ])
        .await
    }

    /// Takes back the permission the user gave.
    pub async fn google_revoke(&self, refresh: &str) -> Result<()> {
        let body = form(&[("token", refresh)]);
        self.transport().oauth_post(REVOKE_URL, body).await?;
        Ok(())
    }

    async fn google_read(&self, path: &str, access: &str) -> Result<Value> {
        let url = format!("{API}/{path}");
        let reply = self.transport().oauth_get(API, &url, access).await?;
        let said = reply.body["error"]["message"].as_str().unwrap_or_default();
        match reply.status {
            200 => Ok(reply.body),
            401 => Err(Error::SignedOut("Google")),
            // Says which: the API not switched on, the quota used up, or the
            // permission not ticked.
            403 => Err(Error::Account(format!("Google said no: {said}"))),
            404 => Err(Error::Account("YouTube cannot find that playlist".into())),
            status => Err(Error::Status {
                endpoint: "YouTube Data API",
                status,
                body: said.into(),
            }),
        }
    }

    pub async fn google_channel(&self, access: &str) -> Result<AccountInfo> {
        parse::channel(
            &self
                .google_read("channels?part=snippet&mine=true", access)
                .await?,
        )
    }

    pub async fn google_playlists(&self, access: &str) -> Result<Vec<AccountPlaylist>> {
        let path = "playlists?part=snippet,contentDetails&mine=true&maxResults=50";
        let mut found = Vec::new();
        let mut token = String::new();
        for _ in 0..PAGES {
            let body = self.google_read(&format!("{path}{token}"), access).await?;
            let page = parse::playlists(&body)?;
            found.extend(page.items);
            let Some(next) = page.next else { break };
            token = format!("&{}", form(&[("pageToken", &next)]));
        }
        Ok(found)
    }

    /// The songs of the playlist `id`, or the liked music without it. They
    /// are YouTube videos already, so nothing needs matching.
    pub async fn google_songs(
        &self,
        access: &str,
        id: Option<&str>,
        name: &str,
    ) -> Result<ImportList> {
        let (songs, truncated) = match id {
            Some(id) => self.google_playlist(access, id).await?,
            None => self.google_liked(access).await?,
        };
        Ok(ImportList {
            name: name.into(),
            truncated,
            tracks: songs.into_iter().map(track).collect(),
        })
    }

    async fn google_liked(&self, access: &str) -> Result<(Vec<Song>, bool)> {
        let path = "videos?part=snippet,contentDetails&myRating=like&maxResults=50";
        let mut songs = Vec::new();
        let mut token = String::new();
        for _ in 0..PAGES {
            let body = self.google_read(&format!("{path}{token}"), access).await?;
            let page = parse::videos(&body, true)?;
            songs.extend(page.items);
            let Some(next) = page.next else {
                return Ok((songs, false));
            };
            token = format!("&{}", form(&[("pageToken", &next)]));
        }
        Ok((songs, true))
    }

    async fn google_playlist(&self, access: &str, id: &str) -> Result<(Vec<Song>, bool)> {
        if !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err(Error::Account("not a YouTube playlist id".into()));
        }
        let path = format!("playlistItems?part=contentDetails&playlistId={id}&maxResults=50");
        let mut ids = Vec::new();
        let mut token = String::new();
        let mut truncated = true;
        for _ in 0..PAGES {
            let body = self.google_read(&format!("{path}{token}"), access).await?;
            let page = parse::entries(&body)?;
            ids.extend(page.items);
            let Some(next) = page.next else {
                truncated = false;
                break;
            };
            token = format!("&{}", form(&[("pageToken", &next)]));
        }

        // Deleted and private videos are simply not returned here.
        let mut found = HashMap::new();
        for batch in ids.chunks(BATCH) {
            let path = format!(
                "videos?part=snippet,contentDetails&id={}",
                batch.join("%2C")
            );
            let page = parse::videos(&self.google_read(&path, access).await?, false)?;
            found.extend(page.items.into_iter().map(|s| (s.video_id.clone(), s)));
        }
        let songs = ids.iter().filter_map(|id| found.get(id).cloned()).collect();
        Ok((songs, truncated))
    }
}

fn track(song: Song) -> ImportTrack {
    ImportTrack {
        title: song.title.clone(),
        artists: song.artists.iter().map(|a| a.name.clone()).collect(),
        video_id: Some(song.video_id.clone()),
        duration_seconds: song.duration_seconds,
        song: Some(song),
        ..ImportTrack::default()
    }
}
