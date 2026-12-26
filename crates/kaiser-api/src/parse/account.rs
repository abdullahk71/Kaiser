//! Pages only a signed in user is shown.

use serde_json::Value;

use super::tree;
use super::two_row::Card;
use crate::model::{AccountInfo, Page, PlaylistCard};

/// The account menu names whoever is signed in; `None` when nobody is.
pub fn menu(response: &Value) -> Option<AccountInfo> {
    let header = tree::find_first(response, "activeAccountHeaderRenderer")?;
    let name: String = tree::runs(&header["accountName"])
        .into_iter()
        .map(|run| run.text)
        .collect();
    (!name.is_empty()).then(|| AccountInfo {
        name,
        photo: tree::thumbnails(&header["accountPhoto"]),
    })
}

/// A page of the library's playlists.
pub fn playlists(response: &Value) -> Page<PlaylistCard> {
    let items = tree::find_all(response, "musicTwoRowItemRenderer")
        .into_iter()
        // The grid can also hold a "New playlist" button.
        .filter(|card| {
            card["navigationEndpoint"]["browseEndpoint"]["browseId"]
                .as_str()
                .is_some_and(|id| id.starts_with("VL"))
        })
        .filter_map(|card| Card::new(card).playlist())
        .collect();
    let token = |key: &str, field: &str| {
        tree::find_first(response, key)
            .and_then(|found| found[field].as_str())
            .map(str::to_owned)
    };
    Page {
        items,
        continuation: token("nextContinuationData", "continuation")
            .or_else(|| token("continuationCommand", "token")),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    // Written in the shape of the anonymous pages' renderers; no signed in
    // response has been recorded.

    #[test]
    fn names_the_account_only_when_signed_in() {
        let menu_of = |header: Value| {
            json!({"actions": [{"openPopupAction": {"popup": {
            "multiPageMenuRenderer": {"header": header}}}}]})
        };
        let signed = menu_of(json!({"activeAccountHeaderRenderer": {
            "accountName": {"runs": [{"text": "A Listener"}]},
            "accountPhoto": {"thumbnails": [{"url": "https://yt3.ggpht.com/a", "width": 108, "height": 108}]},
        }}));
        let account = menu(&signed).unwrap();
        assert_eq!(account.name, "A Listener");
        assert_eq!(account.photo.len(), 1);
        assert_eq!(menu(&menu_of(json!({}))), None);
    }

    #[test]
    fn reads_playlists_and_skips_the_new_playlist_button() {
        let card = |id: &str, title: &str| {
            json!({"musicTwoRowItemRenderer": {
                "title": {"runs": [{"text": title}]},
                "subtitle": {"runs": [{"text": "12 songs"}]},
                "navigationEndpoint": {"browseEndpoint": {"browseId": id}},
            }})
        };
        let page = playlists(&json!({"gridRenderer": {
            "items": [
                {"musicTwoRowItemRenderer": {"title": {"runs": [{"text": "New playlist"}]},
                    "navigationEndpoint": {"createPlaylistEndpoint": {}}}},
                card("VLLM", "Liked Music"),
                card("VLPLabc", "Gym"),
            ],
            "continuations": [{"nextContinuationData": {"continuation": "more"}}],
        }}));
        let ids: Vec<&str> = page.items.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["LM", "PLabc"]);
        assert_eq!(page.continuation.as_deref(), Some("more"));
    }
}
