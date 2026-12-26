//! What YouTube Music offers under the search box: completions of what is
//! typed, and the songs and artists it would open directly.

use serde_json::Value;

use super::item::{ARTIST_PAGE, Item, SEPARATOR, join};
use super::tree;
use crate::model::{Artist, Card, Suggestions};

pub fn suggestions(response: &Value) -> Suggestions {
    Suggestions {
        queries: queries(response),
        results: tree::find_all(response, "musicResponsiveListItemRenderer")
            .into_iter()
            .filter_map(result)
            .collect(),
    }
}

fn queries(response: &Value) -> Vec<String> {
    tree::find_all(response, "searchSuggestionRenderer")
        .into_iter()
        .filter_map(|s| s["navigationEndpoint"]["searchEndpoint"]["query"].as_str())
        .map(str::to_owned)
        .collect()
}

fn result(row: &Value) -> Option<Card> {
    let mut item = Item::new(row);
    let page = &row["navigationEndpoint"]["browseEndpoint"]["browseEndpointContextSupportedConfigs"]
        ["browseEndpointContextMusicConfig"]["pageType"];
    if page.as_str() == Some(ARTIST_PAGE) {
        return Some(Card::Artist(Artist {
            id: item.browse_id()?,
            name: item.title()?,
            audience: item.groups(1).first().map(|g| join(g)),
            thumbnails: item.thumbnails(),
        }));
    }
    // Column 1 starts with the kind here: "Song • Daft Punk • 500M plays".
    if let Some(about) = item.columns.get_mut(1)
        && about.get(1).is_some_and(|run| run.text == SEPARATOR)
    {
        about.drain(..2);
    }
    item.song().map(Card::Song)
}
