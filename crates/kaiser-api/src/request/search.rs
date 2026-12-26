use serde_json::{Value, json};

use super::Transport;
use crate::Result;

/// The filter chips of the search page. The `params` strings were taken from
/// the chips in a real unfiltered search response.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    Songs,
    Artists,
    Albums,
}

impl Filter {
    fn params(self) -> &'static str {
        match self {
            Self::Songs => "EgWKAQIIAWoSEAUQCRAOEAMQBBAKEBUQEBAR",
            Self::Artists => "EgWKAQIgAWoSEAUQCRAOEAMQBBAKEBUQEBAR",
            Self::Albums => "EgWKAQIYAWoSEAUQCRAOEAMQBBAKEBUQEBAR",
        }
    }
}

impl Transport {
    pub async fn search(&self, query: &str, filter: Filter) -> Result<Value> {
        let body = json!({ "query": query, "params": filter.params() });
        self.post("search", "", body).await
    }

    pub async fn search_continuation(&self, token: &str) -> Result<Value> {
        let query = format!("&ctoken={token}&continuation={token}&type=next");
        self.post("search", &query, json!({})).await
    }
}
