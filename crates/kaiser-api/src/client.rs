use std::sync::Arc;

use crate::import::Pace;
use crate::model::{
    Album, AlbumDetails, Artist, ArtistDetails, Charts, Chunk, Feed, Lyrics, Page, PlaylistDetails,
    Song, Stream, Suggestions,
};
use crate::request::{Transport, search::Filter};
use crate::stream::{Direct, StreamCache, StreamResolver};
use crate::{Error, Result, parse};

/// YouTube Music client.
pub struct Client {
    transport: Arc<Transport>,
    resolver: Box<dyn StreamResolver>,
    /// The resolver a new client starts with.
    direct: Arc<Direct>,
    streams: StreamCache,
    pub(crate) pace: Pace,
}

impl Client {
    pub fn new() -> Result<Self> {
        let transport = Arc::new(Transport::new()?);
        let direct = Arc::new(Direct::new(transport.clone()));
        Ok(Self {
            resolver: Box::new(direct.clone()),
            direct,
            transport,
            streams: StreamCache::default(),
            pace: Pace::default(),
        })
    }

    /// Keep in `file` the visitor that served a song, for the next start.
    pub fn keep_visitor_in(&self, file: std::path::PathBuf) {
        self.direct.remember_in(file);
    }

    /// Choose where stream URLs come from.
    pub fn with_resolver(mut self, resolver: impl StreamResolver + 'static) -> Self {
        self.resolver = Box::new(resolver);
        self.streams = StreamCache::default();
        self
    }

    /// Direct access to unparsed responses, for debugging and new fixtures.
    pub fn transport(&self) -> &Arc<Transport> {
        &self.transport
    }

    /// A temporary audio URL for a song. Remembered until it expires, and
    /// callers asking for the same song at once share the work.
    pub async fn stream(&self, video_id: &str) -> Result<Stream> {
        check_video_id(video_id)?;
        self.streams
            .get_or_resolve(video_id, async { self.resolver.resolve(video_id).await })
            .await
    }

    /// The URL of a song if it has been found already and is still good. Nothing
    /// is asked of YouTube.
    pub fn known_stream(&self, video_id: &str) -> Option<Stream> {
        self.streams.get(video_id)
    }

    /// Remembers a URL found by another process of the same app, so that it is
    /// not asked for again. One that has expired is looked up anew.
    pub fn keep_stream(&self, video_id: &str, stream: Stream) {
        self.streams.keep(video_id, stream);
    }

    /// Part of a song's audio, for a player that cannot fetch the stream URL
    /// itself. A URL that has stopped working is replaced once.
    pub async fn audio(&self, video_id: &str, start: u64, length: u64) -> Result<Chunk> {
        let stream = self.stream(video_id).await?;
        match self.transport.media(&stream, start, length).await {
            Err(Error::Status { .. }) => {
                self.forget_stream(video_id);
                let stream = self.stream(video_id).await?;
                self.transport.media(&stream, start, length).await
            }
            other => other,
        }
    }

    /// Call after a stream URL failed to play, so the next call looks again.
    pub fn forget_stream(&self, video_id: &str) {
        self.streams.forget(video_id);
    }

    pub async fn search_songs(&self, query: &str) -> Result<Page<Song>> {
        parse::search::songs(&self.transport.search(query, Filter::Songs).await?)
    }

    pub async fn search_artists(&self, query: &str) -> Result<Page<Artist>> {
        parse::search::artists(&self.transport.search(query, Filter::Artists).await?)
    }

    pub async fn search_albums(&self, query: &str) -> Result<Page<Album>> {
        parse::search::albums(&self.transport.search(query, Filter::Albums).await?)
    }

    pub async fn more_songs(&self, continuation: &str) -> Result<Page<Song>> {
        parse::search::songs(&self.transport.search_continuation(continuation).await?)
    }

    pub async fn more_artists(&self, continuation: &str) -> Result<Page<Artist>> {
        parse::search::artists(&self.transport.search_continuation(continuation).await?)
    }

    pub async fn more_albums(&self, continuation: &str) -> Result<Page<Album>> {
        parse::search::albums(&self.transport.search_continuation(continuation).await?)
    }

    /// Completions and direct results for a partly typed search.
    pub async fn suggestions(&self, input: &str) -> Result<Suggestions> {
        let response = self.transport.search_suggestions(input).await?;
        Ok(parse::suggestions::suggestions(&response))
    }

    pub async fn home(&self) -> Result<Feed> {
        self.feed("FEmusic_home").await
    }

    pub async fn explore(&self) -> Result<Feed> {
        self.feed("FEmusic_explore").await
    }

    /// Charts for a country, by its two letter code, or the ones YouTube picks.
    pub async fn charts(&self, country: Option<&str>) -> Result<Charts> {
        parse::feed::charts(&self.transport.charts(country).await?)
    }

    /// Playlists for a mood or genre from [`Client::explore`].
    pub async fn category(&self, params: &str) -> Result<Feed> {
        let response = self
            .transport
            .browse_with("FEmusic_moods_and_genres_category", params)
            .await?;
        parse::feed::feed(&response)
    }

    pub async fn more_feed(&self, continuation: &str) -> Result<Feed> {
        parse::feed::feed(&self.transport.feed_continuation(continuation).await?)
    }

    async fn feed(&self, browse_id: &str) -> Result<Feed> {
        parse::feed::feed(&self.transport.browse(browse_id).await?)
    }

    /// An album page, by its `MPREb_…` id.
    pub async fn album(&self, id: &str) -> Result<AlbumDetails> {
        parse::album::details(&self.transport.browse(id).await?, id)
    }

    /// An artist page, by its `UC…` channel id.
    pub async fn artist(&self, id: &str) -> Result<ArtistDetails> {
        parse::artist::details(&self.transport.browse(id).await?, id)
    }

    /// A playlist page, by playlist id with or without the `VL` prefix.
    pub async fn playlist(&self, id: &str) -> Result<PlaylistDetails> {
        let id = id.strip_prefix("VL").unwrap_or(id);
        let response = self.transport.browse(&format!("VL{id}")).await?;
        parse::playlist::details(&response, id)
    }

    pub async fn more_playlist_tracks(&self, continuation: &str) -> Result<Page<Song>> {
        parse::playlist::continuation(&self.transport.browse_continuation(continuation).await?)
    }

    /// An endless mix starting with the given song. Later pages can repeat
    /// songs from earlier ones.
    pub async fn radio(&self, video_id: &str) -> Result<Page<Song>> {
        check_video_id(video_id)?;
        parse::radio::queue(&self.transport.next(video_id).await?)
    }

    pub async fn more_radio(&self, continuation: &str) -> Result<Page<Song>> {
        parse::radio::queue(&self.transport.next_continuation(continuation).await?)
    }

    /// `None` if YouTube Music has no lyrics for the song.
    pub async fn lyrics(&self, video_id: &str) -> Result<Option<Lyrics>> {
        check_video_id(video_id)?;
        let next = self.transport.next(video_id).await?;
        let Some(page) = parse::lyrics::browse_id(&next) else {
            return Ok(None);
        };
        // Timed lines are a bonus: if that request fails, plain text will do.
        if let Ok(response) = self.transport.timed_lyrics(&page).await
            && let Some(found) = parse::lyrics::timed(&response)
        {
            return Ok(Some(found));
        }
        Ok(parse::lyrics::lyrics(&self.transport.browse(&page).await?))
    }
}

fn check_video_id(id: &str) -> Result<()> {
    let valid = id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if valid {
        Ok(())
    } else {
        Err(Error::InvalidVideoId(id.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_well_formed_video_ids() {
        assert!(check_video_id("khnokW3Mw24").is_ok());
        assert!(check_video_id("-_hnokW3Mw2").is_ok()); // ids may start with a dash
        assert!(check_video_id("khnokW3Mw244").is_err());
        assert!(check_video_id("khnokW3Mw2&").is_err());
        assert!(check_video_id("").is_err());
    }
}
