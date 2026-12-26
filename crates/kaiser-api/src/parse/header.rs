//! `musicResponsiveHeaderRenderer`, the top of album and playlist pages.

use serde_json::Value;

use super::item::{artist_refs, join};
use super::tree::{self, Run};
use crate::model::{ArtistRef, Thumbnail};
use crate::{Error, Result};

pub struct Header<'a>(&'a Value);

impl<'a> Header<'a> {
    pub fn find(response: &'a Value) -> Result<Self> {
        tree::find_first(response, "musicResponsiveHeaderRenderer")
            .map(Self)
            .ok_or_else(|| Error::parse("page has no header"))
    }

    pub fn title(&self) -> Result<String> {
        self.text("title")
            .ok_or_else(|| Error::parse("page header has no title"))
    }

    fn text(&self, field: &str) -> Option<String> {
        let text = join(&tree::runs(&self.0[field]));
        (!text.is_empty()).then_some(text)
    }

    /// The bullet separated parts of a line such as "Album • 2013".
    pub fn parts(&self, field: &str) -> Vec<String> {
        tree::runs(&self.0[field])
            .split(|r: &Run| r.text == " \u{2022} ")
            .filter(|group| !group.is_empty())
            .map(join)
            .collect()
    }

    pub fn artists(&self) -> Vec<ArtistRef> {
        artist_refs(&tree::runs(&self.0["straplineTextOne"]))
    }

    /// Shown next to the avatar on playlists.
    pub fn author(&self) -> Option<String> {
        self.0["facepile"]["avatarStackViewModel"]["text"]["content"]
            .as_str()
            .map(str::to_owned)
    }

    pub fn description(&self) -> Option<String> {
        let shelf = &self.0["description"]["musicDescriptionShelfRenderer"];
        let text = join(&tree::runs(&shelf["description"]));
        (!text.is_empty()).then_some(text)
    }

    /// The playlist started by the big play button.
    pub fn play_playlist_id(&self) -> Option<String> {
        let button = tree::find_first(self.0, "musicPlayButtonRenderer")?;
        tree::find_first(button, "playlistId")?
            .as_str()
            .map(str::to_owned)
    }

    pub fn thumbnails(&self) -> Vec<Thumbnail> {
        tree::thumbnails(&self.0["thumbnail"])
    }
}
