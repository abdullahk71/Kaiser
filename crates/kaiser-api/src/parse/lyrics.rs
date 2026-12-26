//! Lyrics: `/next` names a page, `/browse` returns it. Asked as the web player
//! the page is plain text; asked as the mobile app it has a time for each line.

use serde_json::Value;

use super::item::join;
use super::tree;
use crate::model::{LyricLine, Lyrics};

/// The browse id behind the "Lyrics" tab of a `/next` response, if the song
/// has one.
pub fn browse_id(next_response: &Value) -> Option<String> {
    tree::find_all(next_response, "tabRenderer")
        .into_iter()
        .filter_map(|tab| tab["endpoint"]["browseEndpoint"]["browseId"].as_str())
        .find(|id| id.starts_with("MPLY"))
        .map(str::to_owned)
}

/// `None` when the page says there are no lyrics.
pub fn lyrics(browse_response: &Value) -> Option<Lyrics> {
    let shelf = tree::find_first(browse_response, "musicDescriptionShelfRenderer")?;
    let text = join(&tree::runs(&shelf["description"]));
    let source = join(&tree::runs(&shelf["footer"]));
    (!text.is_empty()).then(|| Lyrics {
        text,
        source: (!source.is_empty()).then_some(source),
        lines: Vec::new(),
    })
}

/// `None` when the mobile response carries no timings.
pub fn timed(browse_response: &Value) -> Option<Lyrics> {
    let data = tree::find_first(browse_response, "lyricsData")?;
    let millis = |time: &Value| time.as_str()?.parse::<u64>().ok();
    let lines: Vec<LyricLine> = data["timedLyricsData"]
        .as_array()?
        .iter()
        .filter_map(|line| {
            Some(LyricLine {
                start_ms: millis(&line["cueRange"]["startTimeMilliseconds"])?,
                end_ms: millis(&line["cueRange"]["endTimeMilliseconds"])?,
                text: line["lyricLine"].as_str()?.to_owned(),
            })
        })
        .collect();
    if lines.is_empty() {
        return None;
    }
    let text: Vec<&str> = lines.iter().map(|line| line.text.as_str()).collect();
    Some(Lyrics {
        text: text.join("\n"),
        source: data["sourceMessage"].as_str().map(str::to_owned),
        lines,
    })
}
