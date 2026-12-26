//! Our own `/player` request, asked as YouTube's visionOS app. Its URLs come
//! ready to play: there is no player script to run and no other program to
//! call, so this works on every platform.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use super::visitor::Keeper;
use super::{AUDIO_ITAG, Resolving, StreamResolver, memory};
use crate::model::Stream;
use crate::request::{DEVICE_AGENT, Guest, Transport, Way};
use crate::{Error, Result, parse};

/// Some visitors are doubted or served only the start of a file, and it shows
/// on their first song. Each try after such a one is as somebody new.
const TRIES: u32 = 4;
/// How long one request may take before it is given up on and sent again.
const PATIENCE: Duration = Duration::from_secs(10);
const CUT: &str = "the URL stops part way";
/// Said in place of YouTube's "Sign in to confirm you're not a bot", which
/// reads as if an account were wanted. None is: these requests carry none.
const BLOCKED: &str = "YouTube is blocking this connection for now. Turn off any VPN or try \
                       another network; signing in will not help";

/// What to do about a failure.
#[derive(Debug, PartialEq, Eq)]
enum Next {
    /// Ask again: it was bad luck.
    Again,
    /// Ask as somebody new: this visitor is no longer welcome.
    Afresh,
    /// Asking again would get the same answer.
    GiveUp,
}

pub struct Direct {
    transport: Arc<Transport>,
    /// Shared by every song.
    guest: Keeper<Guest>,
    /// Whether the next visitor is to come by a call rather than the page.
    by_call: AtomicBool,
    /// Where a visitor that served a song is kept.
    file: OnceLock<PathBuf>,
}

impl Direct {
    pub fn new(transport: Arc<Transport>) -> Self {
        Self {
            transport,
            guest: Keeper::default(),
            by_call: AtomicBool::new(false),
            file: OnceLock::new(),
        }
    }

    /// Start with the visitor kept in `file`, and keep the next good one there.
    /// The first file named stays.
    pub fn remember_in(&self, file: PathBuf) {
        let _ = self.file.set(file);
    }

    async fn guest(&self) -> Result<Arc<Guest>> {
        self.guest.get(self.introduce()).await
    }

    /// One way of becoming a visitor, and the other if that is turned away.
    async fn introduce(&self) -> Result<Guest> {
        if let Some(kept) = self.file.get().and_then(|file| memory::recall(file)) {
            return Ok(kept);
        }
        let way = if self.by_call.load(Ordering::Relaxed) {
            Way::Call
        } else {
            Way::Page
        };
        match patient(self.transport.guest(way)).await {
            Ok(guest) => Ok(guest),
            Err(_) => patient(self.transport.guest(way.other())).await,
        }
    }

    /// The next one comes the other way: what doubted this one may well go by
    /// how it came.
    async fn doubt(&self, guest: &Arc<Guest>) {
        self.by_call
            .store(guest.way.other() == Way::Call, Ordering::Relaxed);
        self.guest.doubt(guest).await;
        if let Some(file) = self.file.get() {
            memory::forget(file);
        }
    }

    async fn ask(&self, video_id: &str, guest: &Guest) -> Result<Stream> {
        let response = patient(self.transport.device_player(video_id, guest)).await?;
        let mut stream = parse::player::ready_stream(&response, AUDIO_ITAG)?;
        stream.user_agent = Some(DEVICE_AGENT.to_owned());
        // A URL that stops part way would cut the song off, so ask for the end.
        let last = stream.content_length.unwrap_or(1).saturating_sub(1);
        let whole = patient(
            self.transport
                .serves_byte(&stream.url, last, Some(DEVICE_AGENT)),
        );
        if !whole.await? {
            return Err(Error::Unplayable(CUT.into()));
        }
        Ok(stream)
    }

    async fn stream(&self, video_id: &str) -> Result<Stream> {
        let mut attempt = 1;
        loop {
            let mut visitor = None;
            let result = match self.guest().await {
                Ok(guest) => {
                    let result = self.ask(video_id, &guest).await;
                    visitor = Some(guest);
                    result
                }
                Err(error) => Err(error),
            };
            let error = match result {
                Ok(stream) => {
                    if let (Some(file), Some(guest)) = (self.file.get(), &visitor) {
                        memory::keep(file, guest.as_ref());
                    }
                    return Ok(stream);
                }
                Err(error) => error,
            };
            let next = after(&error);
            if next == Next::Afresh
                && let Some(guest) = visitor
            {
                self.doubt(&guest).await;
            }
            if next == Next::GiveUp || attempt == TRIES {
                return Err(explain(error));
            }
            attempt += 1;
        }
    }
}

/// A request that has not answered in [`PATIENCE`] is dropped.
async fn patient<T>(request: impl Future<Output = Result<T>>) -> Result<T> {
    tokio::time::timeout(PATIENCE, request)
        .await
        .unwrap_or_else(|_| Err(Error::Io(std::io::ErrorKind::TimedOut.into())))
}

fn after(error: &Error) -> Next {
    match error {
        // YouTube now and then hangs up, or never answers.
        Error::Http(error) if error.is_connect() || error.is_timeout() || error.is_request() => {
            Next::Again
        }
        Error::Io(error) if error.kind() == std::io::ErrorKind::TimedOut => Next::Again,
        Error::Status { status: 500.., .. } => Next::Again,
        Error::Status {
            status: 400 | 401 | 403,
            ..
        } => Next::Afresh,
        Error::Unplayable(reason)
            if reason == CUT || bot_check(reason) || reason.contains("reloaded") =>
        {
            Next::Afresh
        }
        // Taken down, private, age restricted and the like.
        _ => Next::GiveUp,
    }
}

fn explain(error: Error) -> Error {
    match error {
        Error::Unplayable(reason) if bot_check(&reason) => Error::Unplayable(BLOCKED.into()),
        Error::Unplayable(reason) if reason == CUT => {
            Error::Unplayable("YouTube would only hand over part of this song; try it again".into())
        }
        Error::Io(error) if error.kind() == std::io::ErrorKind::TimedOut => {
            Error::Unplayable("YouTube did not answer in time".into())
        }
        other => other,
    }
}

fn bot_check(reason: &str) -> bool {
    reason.contains("not a bot")
}

impl StreamResolver for Direct {
    fn resolve<'a>(&'a self, video_id: &'a str) -> Resolving<'a> {
        Box::pin(self.stream(video_id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refused(reason: &str) -> Error {
        Error::Unplayable(reason.into())
    }

    #[test]
    fn knows_which_failures_are_worth_another_try() {
        assert_eq!(after(&refused(CUT)), Next::Afresh);
        assert_eq!(
            after(&refused("Sign in to confirm you\u{2019}re not a bot")),
            Next::Afresh
        );
        assert_eq!(
            after(&refused("The page needs to be reloaded.")),
            Next::Afresh
        );
        assert_eq!(after(&refused("Sign in to confirm your age")), Next::GiveUp);
        assert_eq!(after(&refused("This video is unavailable")), Next::GiveUp);
        assert_eq!(after(&Error::Throttled), Next::GiveUp);
    }

    #[test]
    fn a_bot_check_is_not_shown_as_a_sign_in() {
        let said = explain(refused("Sign in to confirm you\u{2019}re not a bot")).to_string();
        assert!(said.contains("blocking this connection"), "{said}");
        assert_eq!(
            explain(refused("Sign in to confirm your age")).to_string(),
            "not playable: Sign in to confirm your age"
        );
    }
}
