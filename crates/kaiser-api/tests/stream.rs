mod common;

use common::fixture;
use kaiser_api::parse::player;
use serde_json::json;

#[test]
fn ready_url_needs_nothing_more() {
    let stream = player::ready_stream(&fixture("player_direct.json"), 140).unwrap();
    assert_eq!(stream.itag, 140);
    assert_eq!(stream.container, "m4a");
    assert_eq!(stream.codec.as_deref(), Some("mp4a.40.2"));
    assert_eq!(stream.content_length, Some(5_466_181));
    assert!(stream.expires_at.unwrap() > 1_700_000_000);
    assert!(stream.url.contains("c=VISIONOS"));
}

#[test]
fn ciphered_url_is_not_ready() {
    let response = json!({
        "playabilityStatus": {"status": "OK"},
        "streamingData": {"adaptiveFormats": [{"itag": 140, "signatureCipher": "s=a&sp=sig&url=b"}]},
    });
    let error = player::ready_stream(&response, 140).unwrap_err();
    assert_eq!(
        error.to_string(),
        "not playable: the URL has to be deciphered"
    );
}

#[test]
fn refused_player_response_reports_the_reason() {
    let response = json!({"playabilityStatus": {
        "status": "UNPLAYABLE",
        "reason": "The page needs to be reloaded."
    }});
    let error = player::ready_stream(&response, 140).unwrap_err();
    assert_eq!(
        error.to_string(),
        "not playable: The page needs to be reloaded."
    );
}
