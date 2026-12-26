//! `/next` and search suggestions.

use serde_json::{Value, json};

use super::Transport;
use crate::Result;

impl Transport {
    /// The watch page's side panel for a song, seeded with its radio.
    pub async fn next(&self, video_id: &str) -> Result<Value> {
        // `RDAMVM<id>` is the playlist id of "start radio".
        let body = json!({ "videoId": video_id, "playlistId": format!("RDAMVM{video_id}") });
        self.post("next", "", body).await
    }

    pub async fn next_continuation(&self, token: &str) -> Result<Value> {
        let query = format!("&ctoken={token}&continuation={token}&type=next");
        self.post("next", &query, json!({})).await
    }

    pub async fn search_suggestions(&self, input: &str) -> Result<Value> {
        let body = json!({ "input": input });
        self.post("music/get_search_suggestions", "", body).await
    }
}
