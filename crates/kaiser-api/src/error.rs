#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("could not use the disk: {0}")]
    Io(#[from] std::io::Error),

    #[error("network error: {0}")]
    Http(reqwest::Error),

    #[error("{endpoint} returned HTTP {status}: {body}")]
    Status {
        endpoint: &'static str,
        status: u16,
        body: String,
    },

    /// The response arrived but did not look like we expected. Usually means
    /// YouTube changed something and [`crate::parse`] needs an update.
    #[error("could not read the response: {0}")]
    Parse(String),

    #[error(
        "YouTube is asking this network to slow down; try again in a few minutes, or use another \
         network"
    )]
    Throttled,

    /// Something about the link or file being imported.
    #[error("{0}")]
    Import(String),

    /// Something about a connected account.
    #[error("{0}")]
    Account(String),

    #[error("the {0} sign-in has expired; connect again in Settings")]
    SignedOut(&'static str),

    #[error("not a YouTube video id: {0:?}")]
    InvalidVideoId(String),

    /// YouTube answered, but will not let this client play the song.
    #[error("not playable: {0}")]
    Unplayable(String),
}

pub type Result<T> = std::result::Result<T, Error>;

impl From<reqwest::Error> for Error {
    /// Google sends a caller it has had too much of to a page called "sorry".
    fn from(error: reqwest::Error) -> Self {
        let sorry = error.url().is_some_and(|u| u.path().starts_with("/sorry"));
        if sorry || error.status().is_some_and(|s| s.as_u16() == 429) {
            Self::Throttled
        } else {
            Self::Http(error.without_url())
        }
    }
}

impl Error {
    pub(crate) fn parse(message: impl Into<String>) -> Self {
        Self::Parse(message.into())
    }
}
