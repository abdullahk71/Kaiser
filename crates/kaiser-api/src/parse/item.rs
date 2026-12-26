//! `musicResponsiveListItemRenderer`, the row used by almost every list.

use serde_json::Value;

use super::tree::{self, Run};
use crate::model::{AlbumRef, ArtistRef, Song, Thumbnail};

pub(super) const SEPARATOR: &str = " • ";
pub(super) const ARTIST_PAGE: &str = "MUSIC_PAGE_TYPE_ARTIST";
const ALBUM_PAGE: &str = "MUSIC_PAGE_TYPE_ALBUM";

/// A row reduced to the parts we care about.
pub struct Item<'a> {
    pub renderer: &'a Value,
    /// Text columns, left to right. The first is the title.
    pub columns: Vec<Vec<Run>>,
}

impl<'a> Item<'a> {
    pub fn new(renderer: &'a Value) -> Self {
        let columns = renderer["flexColumns"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|c| tree::runs(&c["musicResponsiveListItemFlexColumnRenderer"]["text"]))
            .collect();
        Self { renderer, columns }
    }

    pub fn title(&self) -> Option<String> {
        let title: String = self
            .columns
            .first()?
            .iter()
            .map(|r| r.text.as_str())
            .collect();
        (!title.is_empty()).then_some(title)
    }

    /// A column split at the bullet separators.
    pub fn groups(&self, column: usize) -> Vec<&[Run]> {
        self.columns
            .get(column)
            .map(|runs| {
                runs.split(|r| r.text == SEPARATOR)
                    .filter(|g| !g.is_empty())
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn video_id(&self) -> Option<String> {
        self.renderer["playlistItemData"]["videoId"]
            .as_str()
            .map(str::to_owned)
            .or_else(|| {
                self.columns
                    .first()?
                    .iter()
                    .find_map(|r| r.video_id.clone())
            })
    }

    /// Where clicking the row leads (artists and albums).
    pub fn browse_id(&self) -> Option<String> {
        self.renderer["navigationEndpoint"]["browseEndpoint"]["browseId"]
            .as_str()
            .map(str::to_owned)
    }

    /// The playlist started by the play button on the thumbnail.
    pub fn overlay_playlist_id(&self) -> Option<String> {
        tree::find_first(&self.renderer["overlay"], "playlistId")?
            .as_str()
            .map(str::to_owned)
    }

    pub fn explicit(&self) -> bool {
        tree::find_all(&self.renderer["badges"], "iconType")
            .iter()
            .any(|v| v.as_str() == Some("MUSIC_EXPLICIT_BADGE"))
    }

    pub fn thumbnails(&self) -> Vec<Thumbnail> {
        tree::thumbnails(&self.renderer["thumbnail"])
    }

    /// Text of the narrow right-hand columns, where lists put the duration.
    fn fixed_duration(&self) -> Option<u32> {
        let column = &self.renderer["fixedColumns"][0];
        let text = &column["musicResponsiveListItemFixedColumnRenderer"]["text"];
        tree::duration(&join(&tree::runs(text)))
    }

    fn greyed_out(&self) -> bool {
        self.renderer["musicItemRendererDisplayPolicy"].as_str()
            == Some("MUSIC_ITEM_RENDERER_DISPLAY_POLICY_GREY_OUT")
    }

    /// Read the row as a song. `None` if there is no video behind it.
    ///
    /// Search results put "artists • album • duration" in column 1. Album and
    /// playlist pages spread these over separate columns.
    pub fn song(&self) -> Option<Song> {
        let mut artists = Vec::new();
        let mut album = None;
        let mut duration_seconds = self.fixed_duration();
        let mut plays = None;
        for column in 1..self.columns.len() {
            for (index, group) in self.groups(column).into_iter().enumerate() {
                let text = join(group);
                if let Some(run) = group
                    .iter()
                    .find(|r| r.page_type.as_deref() == Some(ALBUM_PAGE))
                {
                    album = run.browse_id.clone().map(|id| AlbumRef {
                        name: run.text.clone(),
                        id,
                    });
                } else if let Some(seconds) = tree::duration(&text) {
                    duration_seconds = Some(seconds);
                } else if text.ends_with(" plays") || text.ends_with(" views") {
                    // Some rows name no artist, only how often they were seen.
                    plays = Some(text);
                } else if column == 1 && index == 0 {
                    artists = artist_refs(group);
                }
            }
        }
        Some(Song {
            video_id: self.video_id()?,
            title: self.title()?,
            artists,
            album,
            duration_seconds,
            plays,
            explicit: self.explicit(),
            available: !self.greyed_out(),
            thumbnails: self.thumbnails(),
        })
    }
}

pub fn join(runs: &[Run]) -> String {
    runs.iter().map(|r| r.text.as_str()).collect()
}

/// Names in one group, without the `, ` and ` & ` between them.
pub fn artist_refs(group: &[Run]) -> Vec<ArtistRef> {
    group
        .iter()
        .filter(|r| {
            r.page_type.as_deref() == Some(ARTIST_PAGE) || !matches!(r.text.trim(), "," | "&" | "")
        })
        .map(|r| ArtistRef {
            name: r.text.clone(),
            id: r.browse_id.clone(),
        })
        .collect()
}
