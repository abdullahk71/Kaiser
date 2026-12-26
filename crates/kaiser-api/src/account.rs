//! A signed in YouTube account. Signing in is optional; without it everything
//! is anonymous.

use serde_json::json;

use crate::model::{AccountInfo, PlaylistCard};
use crate::parse::account as parse;
use crate::{Client, Error, Result};

/// Pages of library playlists read at most.
const PAGES: usize = 10;

impl Client {
    /// `cookie` is the `Cookie` header of a signed in music.youtube.com. From
    /// then on pages, searches and radios are the account's own. Audio is
    /// still fetched anonymously.
    pub fn sign_in(&self, cookie: &str) -> Result<()> {
        if self.transport().set_login(Some(cookie)) {
            Ok(())
        } else {
            Err(Error::Account(
                "those are not the cookies of a signed in YouTube account".into(),
            ))
        }
    }

    pub fn sign_out(&self) {
        self.transport().set_login(None);
    }

    /// Who is signed in, or `None` if YouTube does not think anybody is.
    pub async fn account(&self) -> Result<Option<AccountInfo>> {
        let response = self
            .transport()
            .post("account/account_menu", "", json!({}))
            .await?;
        Ok(parse::menu(&response))
    }

    /// The playlists in the account's library.
    pub async fn library_playlists(&self) -> Result<Vec<PlaylistCard>> {
        let first = self.transport().browse("FEmusic_liked_playlists").await?;
        let mut page = parse::playlists(&first);
        let mut found = std::mem::take(&mut page.items);
        for _ in 1..PAGES {
            let Some(token) = page.continuation.take() else {
                break;
            };
            page = parse::playlists(&self.transport().feed_continuation(&token).await?);
            found.append(&mut page.items);
        }
        Ok(found)
    }
}
