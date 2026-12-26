//! `musicTwoRowItemRenderer`, the square cards in carousels.

use serde_json::Value;

use super::item::{artist_refs, join};
use super::tree::{self, Run};
use crate::model::{Album, Artist, PlaylistCard, Song, Thumbnail};

pub struct Card<'a> {
    renderer: &'a Value,
    title: Vec<Run>,
}

impl<'a> Card<'a> {
    pub fn new(renderer: &'a Value) -> Self {
        Self {
            renderer,
            title: tree::runs(&renderer["title"]),
        }
    }

    pub fn page_type(&self) -> Option<&str> {
        self.browse()["browseEndpointContextSupportedConfigs"]
            ["browseEndpointContextMusicConfig"]["pageType"]
            .as_str()
            .or_else(|| self.title.first()?.page_type.as_deref())
    }

    fn browse(&self) -> &'a Value {
        &self.renderer["navigationEndpoint"]["browseEndpoint"]
    }

    fn id(&self) -> Option<String> {
        self.browse()["browseId"]
            .as_str()
            .map(str::to_owned)
            .or_else(|| self.title.first()?.browse_id.clone())
    }

    fn name(&self) -> Option<String> {
        let name = join(&self.title);
        (!name.is_empty()).then_some(name)
    }

    fn subtitle(&self) -> Vec<String> {
        tree::runs(&self.renderer["subtitle"])
            .split(|r| r.text == " \u{2022} ")
            .map(join)
            .filter(|part| !part.is_empty())
            .collect()
    }

    fn thumbnails(&self) -> Vec<Thumbnail> {
        tree::thumbnails(&self.renderer["thumbnailRenderer"])
    }

    /// The subtitle reads "2013" or "Single • 2024".
    pub fn album(&self) -> Option<Album> {
        let subtitle = self.subtitle();
        let year = subtitle.last().and_then(|part| part.parse().ok());
        let kind = (subtitle.len() > 1).then(|| subtitle[0].clone());
        Some(Album {
            id: self.id()?,
            title: self.name()?,
            kind,
            artists: Vec::new(),
            year,
            playlist_id: tree::find_first(&self.renderer["thumbnailOverlay"], "playlistId")
                .and_then(Value::as_str)
                .map(str::to_owned),
            explicit: tree::find_all(&self.renderer["subtitleBadges"], "iconType")
                .iter()
                .any(|v| v.as_str() == Some("MUSIC_EXPLICIT_BADGE")),
            thumbnails: self.thumbnails(),
        })
    }

    /// A card that plays a video when clicked.
    pub fn song(&self) -> Option<Song> {
        let video_id = self.renderer["navigationEndpoint"]["watchEndpoint"]["videoId"].as_str()?;
        // "Artists • 1.2M views"
        let runs = tree::runs(&self.renderer["subtitle"]);
        let mut groups = runs.split(|r| r.text == " \u{2022} ");
        Some(Song {
            video_id: video_id.to_owned(),
            title: self.name()?,
            artists: groups.next().map(artist_refs).unwrap_or_default(),
            album: None,
            duration_seconds: None,
            plays: groups.next().map(join),
            explicit: false,
            available: true,
            thumbnails: self.thumbnails(),
        })
    }

    pub fn playlist(&self) -> Option<PlaylistCard> {
        let id = self.id()?;
        Some(PlaylistCard {
            id: id.strip_prefix("VL").unwrap_or(&id).to_owned(),
            title: self.name()?,
            subtitle: join(&tree::runs(&self.renderer["subtitle"])),
            thumbnails: self.thumbnails(),
        })
    }

    pub fn artist(&self) -> Option<Artist> {
        Some(Artist {
            id: self.id()?,
            name: self.name()?,
            audience: self.subtitle().into_iter().next(),
            thumbnails: self.thumbnails(),
        })
    }
}
