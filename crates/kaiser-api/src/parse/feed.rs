//! Browsing pages: home, explore, charts, new releases and moods.

use serde_json::Value;

use super::item::{Item, join};
use super::tree;
use super::two_row::Card as TwoRow;
use crate::model::{Artist, Card, Category, Charts, Feed, Section};
use crate::{Error, Result};

/// Reads the first page and continuations alike.
pub fn feed(response: &Value) -> Result<Feed> {
    let list = tree::find_first(response, "sectionListContinuation")
        .or_else(|| tree::find_first(response, "sectionListRenderer"))
        .ok_or_else(|| Error::parse("page has no section list"))?;
    let sections: Vec<Section> = list["contents"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(section)
        .collect();
    let continuation = tree::find_first(&list["continuations"], "continuation")
        .and_then(Value::as_str)
        .map(str::to_owned);
    if sections.is_empty() && continuation.is_none() {
        return Err(Error::parse("no section of the page could be read"));
    }
    Ok(Feed {
        sections,
        continuation,
    })
}

/// The charts page, with the countries its menu offers.
pub fn charts(response: &Value) -> Result<Charts> {
    let choices = tree::find_all(response, "musicFormBooleanChoice");
    let code = |choice: &Value| choice["opaqueToken"].as_str().map(str::to_owned);
    Ok(Charts {
        countries: choices.iter().filter_map(|c| code(c)).collect(),
        selected: choices
            .iter()
            .find(|c| c["selected"].as_bool() == Some(true))
            .and_then(|c| code(c)),
        feed: feed(response)?,
    })
}

/// `None` for rows we show nothing from, such as page navigation buttons.
fn section(entry: &Value) -> Option<Section> {
    let (title, items) = if let Some(c) = entry.get("musicCarouselShelfRenderer") {
        let header = &c["header"]["musicCarouselShelfBasicHeaderRenderer"];
        (&header["title"], &c["contents"])
    } else {
        let grid = entry.get("gridRenderer")?;
        (
            &grid["header"]["gridHeaderRenderer"]["title"],
            &grid["items"],
        )
    };
    let items: Vec<Card> = items.as_array()?.iter().filter_map(card).collect();
    (!items.is_empty()).then(|| Section {
        title: join(&tree::runs(title)),
        items,
    })
}

fn card(entry: &Value) -> Option<Card> {
    if let Some(renderer) = entry.get("musicTwoRowItemRenderer") {
        let card = TwoRow::new(renderer);
        return match card.page_type() {
            Some("MUSIC_PAGE_TYPE_ALBUM") => card.album().map(Card::Album),
            Some("MUSIC_PAGE_TYPE_PLAYLIST") => card.playlist().map(Card::Playlist),
            Some("MUSIC_PAGE_TYPE_ARTIST") => card.artist().map(Card::Artist),
            Some(_) => None,
            None => card.song().map(Card::Song),
        };
    }
    if let Some(renderer) = entry.get("musicResponsiveListItemRenderer") {
        let item = Item::new(renderer);
        // Top charts list artists as rows; anything else with a video is a song.
        return match item.browse_id() {
            Some(id) if id.starts_with("UC") => Some(Card::Artist(Artist {
                id,
                name: item.title()?,
                audience: item.groups(1).first().map(|g| join(g)),
                thumbnails: item.thumbnails(),
            })),
            _ => item.song().map(Card::Song),
        };
    }
    let button = entry.get("musicNavigationButtonRenderer")?;
    let target = &button["clickCommand"]["browseEndpoint"];
    // Only moods and genres; the buttons to other pages are our own UI's job.
    if target["browseId"].as_str()? != "FEmusic_moods_and_genres_category" {
        return None;
    }
    Some(Card::Category(Category {
        title: join(&tree::runs(&button["buttonText"])),
        params: target["params"].as_str()?.to_owned(),
        color: button["solid"]["leftStripeColor"]
            .as_u64()
            .and_then(|c| u32::try_from(c).ok()),
    }))
}
