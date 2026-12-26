//! An account connected with OAuth: what is kept of it, and the short lived
//! token made from that.

use std::future::Future;
use std::sync::Arc;
use std::time::{Duration, Instant};

use kaiser_api::Error;
use kaiser_api::model::{Thumbnail, Tokens};
use serde::{Deserialize, Serialize};
use tokio::sync::{Mutex, Notify};

use crate::vault::Vault;

/// How long a sign-in in the browser is waited for.
const PATIENCE: Duration = Duration::from_secs(5 * 60);

/// What is kept between runs.
#[derive(Clone, Serialize, Deserialize)]
pub struct Account {
    pub client_id: String,
    /// Google gives desktop apps one; Spotify does not.
    #[serde(default)]
    pub secret: String,
    pub refresh: String,
    pub name: String,
    #[serde(default)]
    pub photo: Vec<Thumbnail>,
}

#[derive(Default)]
struct Held {
    account: Option<Account>,
    /// The short lived token and when it runs out.
    access: Option<(String, Instant)>,
}

/// What the page is told: never a token or a secret.
#[derive(Serialize)]
pub struct Status {
    name: Option<String>,
    photo: Vec<Thumbnail>,
    client_id: String,
    redirect: String,
}

pub struct Linked {
    key: &'static str,
    vault: Arc<Vault>,
    held: Mutex<Held>,
    cancel: Notify,
}

fn lasting(tokens: &Tokens) -> (String, Instant) {
    // Renewed a minute early, so that it does not run out on the way.
    let lasts = Duration::from_secs(tokens.expires_in.saturating_sub(60));
    (tokens.access.clone(), Instant::now() + lasts)
}

impl Linked {
    pub fn new(vault: Arc<Vault>, key: &'static str) -> Self {
        let held = Held {
            account: vault.load(key),
            access: None,
        };
        Self {
            key,
            vault,
            held: Mutex::new(held),
            cancel: Notify::new(),
        }
    }

    fn save(&self, held: &mut Held, account: Account, tokens: &Tokens) -> Result<(), String> {
        self.vault
            .save(self.key, &account)
            .map_err(|e| format!("could not save the sign-in: {e}"))?;
        held.account = Some(account);
        held.access = Some(lasting(tokens));
        Ok(())
    }

    fn delete(&self, held: &mut Held) -> Result<(), String> {
        *held = Held::default();
        self.vault
            .remove(self.key)
            .map_err(|e| format!("could not delete the sign-in: {e}"))
    }

    pub async fn keep(&self, account: Account, tokens: &Tokens) -> Result<(), String> {
        self.save(&mut *self.held.lock().await, account, tokens)
    }

    /// Returns what was forgotten, so that it can also be revoked.
    pub async fn forget(&self) -> Result<Option<Account>, String> {
        let mut held = self.held.lock().await;
        let account = held.account.clone();
        self.delete(&mut held)?;
        Ok(account)
    }

    pub async fn status(&self, redirect: String) -> Status {
        let held = self.held.lock().await;
        let account = held.account.as_ref();
        Status {
            name: account.map(|a| a.name.clone()),
            photo: account.map(|a| a.photo.clone()).unwrap_or_default(),
            client_id: account.map(|a| a.client_id.clone()).unwrap_or_default(),
            redirect,
        }
    }

    /// A token that is still good, renewing it with `refresh` when needed.
    pub async fn access<F>(&self, refresh: impl FnOnce(Account) -> F) -> Result<String, String>
    where
        F: Future<Output = kaiser_api::Result<Tokens>>,
    {
        let mut held = self.held.lock().await;
        if let Some((token, until)) = &held.access
            && Instant::now() < *until
        {
            return Ok(token.clone());
        }
        let mut account = held
            .account
            .clone()
            .ok_or("Connect the account in Settings first.")?;
        match refresh(account.clone()).await {
            Ok(tokens) => {
                if let Some(new) = &tokens.refresh {
                    account.refresh = new.clone();
                }
                self.save(&mut held, account, &tokens)?;
                Ok(tokens.access)
            }
            Err(error) => {
                if matches!(error, Error::SignedOut(_)) {
                    self.delete(&mut held)?;
                }
                Err(error.to_string())
            }
        }
    }

    /// Runs a sign-in until it ends, is cancelled or takes too long.
    pub async fn waiting<T>(
        &self,
        signing_in: impl Future<Output = Result<T, String>>,
    ) -> Result<T, String> {
        tokio::select! {
            signed = tokio::time::timeout(PATIENCE, signing_in) => {
                signed.map_err(|_| "Nobody signed in within five minutes.".to_owned())?
            }
            () = self.cancel.notified() => Err("Cancelled.".into()),
        }
    }

    pub fn cancel(&self) {
        self.cancel.notify_waiters();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens(access: &str, refresh: Option<&str>) -> Tokens {
        Tokens {
            access: access.into(),
            refresh: refresh.map(str::to_owned),
            expires_in: 3600,
        }
    }

    #[tokio::test]
    async fn renews_once_and_forgets_a_sign_in_that_expired() {
        let directory = std::env::temp_dir().join(format!("kaiser-linked-{}", std::process::id()));
        let vault = Arc::new(Vault::new(directory.clone()));
        let account = Account {
            client_id: "id".into(),
            secret: String::new(),
            refresh: "old".into(),
            name: "Me".into(),
            photo: Vec::new(),
        };
        vault.save("test", &account).unwrap();
        let linked = Linked::new(vault.clone(), "test");

        let first = linked
            .access(|a| async move {
                assert_eq!(a.refresh, "old");
                Ok(tokens("one", Some("new")))
            })
            .await;
        assert_eq!(first.as_deref(), Ok("one"));
        // Still good: not asked for again, and the new refresh token is kept.
        let again = linked.access(|_| async { panic!("asked again") }).await;
        assert_eq!(again.as_deref(), Ok("one"));
        assert_eq!(vault.load::<Account>("test").unwrap().refresh, "new");

        let linked = Linked::new(vault.clone(), "test");
        let expired = linked
            .access(|_| async { Err(Error::SignedOut("Google")) })
            .await;
        assert!(expired.unwrap_err().contains("expired"));
        assert!(vault.load::<Account>("test").is_none());
        std::fs::remove_dir_all(directory).unwrap();
    }
}
