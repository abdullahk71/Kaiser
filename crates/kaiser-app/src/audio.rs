//! Songs served from the app's own address, `stream://`. The equalizer may only
//! work on audio the page is allowed to read, and YouTube's media server grants
//! that to its own site alone, so the bytes come through here. Downloaded
//! songs, and their covers as `<id>.jpg`, are served the same way.

use kaiser_api::Client;
use kaiser_api::model::Chunk;
use kaiser_api::offline::Offline;
use tauri::http::{Request, Response, StatusCode, header};

/// The most sent at once. The player asks again for what follows.
const PIECE: u64 = 512 * 1024;

pub async fn serve(
    client: &Client,
    offline: &Offline,
    request: &Request<Vec<u8>>,
) -> Response<Vec<u8>> {
    let video_id = request.uri().path().trim_start_matches('/');
    if let Some(video_id) = video_id.strip_suffix(".jpg") {
        return cover(offline.cover(video_id));
    }
    let range = request.headers().get(header::RANGE);
    let (start, length) = wanted(range.and_then(|v| v.to_str().ok()));
    // From the device if it is there; a file that cannot be read is fetched.
    if let Ok(Some(chunk)) = offline.read(video_id, start, length) {
        return part(chunk);
    }
    match client.audio(video_id, start, length).await {
        Ok(chunk) => part(chunk),
        Err(error) => reply(StatusCode::BAD_GATEWAY)
            .body(error.to_string().into_bytes())
            .unwrap_or_default(),
    }
}

/// Where to start and how much to send for a `Range: bytes=first-last` header,
/// whose end may be left open.
fn wanted(range: Option<&str>) -> (u64, u64) {
    let asked = range.and_then(|r| r.strip_prefix("bytes="));
    let Some((first, last)) = asked.and_then(|r| r.split_once('-')) else {
        return (0, PIECE);
    };
    let start: u64 = first.parse().unwrap_or(0);
    let length = last
        .parse::<u64>()
        .ok()
        .map_or(PIECE, |last| last.saturating_sub(start).saturating_add(1));
    (start, length.clamp(1, PIECE))
}

fn reply(status: StatusCode) -> tauri::http::response::Builder {
    Response::builder()
        .status(status)
        // The page is at another address than this one.
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header(header::CACHE_CONTROL, "no-store")
}

fn cover(picture: Option<Vec<u8>>) -> Response<Vec<u8>> {
    match picture {
        Some(bytes) => reply(StatusCode::OK)
            .header(header::CONTENT_TYPE, "image/jpeg")
            .body(bytes),
        None => reply(StatusCode::NOT_FOUND).body(Vec::new()),
    }
    .unwrap_or_default()
}

fn part(chunk: Chunk) -> Response<Vec<u8>> {
    let last = chunk.start + (chunk.bytes.len() as u64).saturating_sub(1);
    reply(StatusCode::PARTIAL_CONTENT)
        .header(header::CONTENT_TYPE, "audio/mp4")
        .header(header::ACCEPT_RANGES, "bytes")
        .header(
            header::CONTENT_RANGE,
            format!("bytes {}-{last}/{}", chunk.start, chunk.total),
        )
        .header(header::CONTENT_LENGTH, chunk.bytes.len())
        .body(chunk.bytes)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_range_header() {
        assert_eq!(wanted(None), (0, PIECE));
        assert_eq!(wanted(Some("bytes=0-")), (0, PIECE));
        assert_eq!(wanted(Some("bytes=100-199")), (100, 100));
        assert_eq!(wanted(Some("bytes=5-99999999")), (5, PIECE));
        assert_eq!(wanted(Some("nonsense")), (0, PIECE));
    }

    #[test]
    fn says_which_part_it_is_sending() {
        let response = part(Chunk {
            bytes: vec![0; 10],
            start: 20,
            total: 100,
        });
        assert_eq!(response.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(response.headers()[header::CONTENT_RANGE], "bytes 20-29/100");
        assert_eq!(response.headers()[header::ACCESS_CONTROL_ALLOW_ORIGIN], "*");
    }
}
