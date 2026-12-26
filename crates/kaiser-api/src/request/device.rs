//! `/player` as YouTube's visionOS app sends it, as seen on the wire. Nothing
//! here is signed in, whatever account is connected.

use reqwest::header::{ACCEPT_LANGUAGE, COOKIE, ORIGIN, SET_COOKIE, USER_AGENT};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{BASE_URL, CLIENT_NAME as MUSIC_NAME, FALLBACK_CLIENT_VERSION, Transport};
use crate::{Error, Result, parse};

const SITE: &str = "https://www.youtube.com";
/// What the app calls itself; also sent when fetching the URLs it is given.
pub(crate) const DEVICE_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) \
     AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";
/// The home page is opened as Chrome. Opened as Firefox, as the rest of this
/// library does, about one URL in four that followed stopped part way.
const BROWSER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) \
     AppleWebKit/537.36 (KHTML, like Gecko) Chrome/156.0.0.0 Safari/537.36";
const CLIENT_NAME: &str = "VISIONOS";
/// The number YouTube knows that name by.
const CLIENT_ID: &str = "101";
const CLIENT_VERSION: &str = "1.02";
/// Set before the first visit, so that no consent page comes in its place.
const CONSENT: &str = "PREF=hl=en&tz=UTC; SOCS=CAI";

/// The ways of becoming a visitor. They do not depend on each other, so that
/// one still works when the other is turned away or doubted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Way {
    /// youtube.com's home page, keeping its cookies.
    Page,
    /// One small request to YouTube Music; no page and no cookies.
    Call,
}

impl Way {
    pub fn other(self) -> Self {
        match self {
            Self::Page => Self::Call,
            Self::Call => Self::Page,
        }
    }
}

/// A visitor YouTube has just been introduced to.
#[derive(Debug, Serialize, Deserialize)]
pub struct Guest {
    visitor: String,
    /// Empty for [`Way::Call`].
    cookie: String,
    pub way: Way,
}

impl Transport {
    pub(crate) async fn guest(&self, way: Way) -> Result<Guest> {
        match way {
            Way::Page => self.guest_of_the_page().await,
            Way::Call => self.guest_of_a_call().await,
        }
    }

    async fn guest_of_the_page(&self) -> Result<Guest> {
        let response = self
            .http
            .get(format!("{SITE}/"))
            .header(USER_AGENT, BROWSER_AGENT)
            .header(ACCEPT_LANGUAGE, "en-US,en;q=0.5")
            .header("Sec-Fetch-Mode", "navigate")
            .header(COOKIE, CONSENT)
            .send()
            .await?
            .error_for_status()?;
        let set = response.headers().get_all(SET_COOKIE).iter();
        let cookie = parse::config::cookie_header(CONSENT, set.filter_map(|v| v.to_str().ok()));
        let visitor = parse::config::visitor_data(&response.text().await?)
            .ok_or_else(|| Error::parse("YouTube's home page names no visitor"))?;
        Ok(Guest {
            visitor,
            cookie,
            way: Way::Page,
        })
    }

    /// Any answer of the service names the visitor it was given to, so the
    /// smallest question will do: completions for nothing typed. Sent without
    /// the account, whatever is connected.
    async fn guest_of_a_call(&self) -> Result<Guest> {
        let body = json!({
            "input": "",
            "context": {
                "client": {
                    "clientName": MUSIC_NAME,
                    "clientVersion": FALLBACK_CLIENT_VERSION,
                    "hl": "en",
                }
            },
        });
        let url = format!("{BASE_URL}/youtubei/v1/music/get_search_suggestions?prettyPrint=false");
        let request = self.http.post(url).header(ORIGIN, BASE_URL).json(&body);
        let response = super::read("visitor", request).await?;
        let visitor = parse::config::response_visitor(&response)
            .ok_or_else(|| Error::parse("YouTube's answer names no visitor"))?;
        Ok(Guest {
            visitor,
            cookie: String::new(),
            way: Way::Call,
        })
    }

    /// What `/player` says about a song, to a new visitor. For debugging and
    /// for new fixtures.
    pub async fn player(&self, video_id: &str) -> Result<Value> {
        let guest = self.guest(Way::Page).await?;
        self.device_player(video_id, &guest).await
    }

    pub(crate) async fn device_player(&self, video_id: &str, guest: &Guest) -> Result<Value> {
        let body = json!({
            "videoId": video_id,
            "contentCheckOk": true,
            "racyCheckOk": true,
            "context": {
                "client": {
                    "clientName": CLIENT_NAME,
                    "clientVersion": CLIENT_VERSION,
                    "deviceMake": "Apple",
                    "deviceModel": "RealityDevice17,1",
                    "userAgent": DEVICE_AGENT,
                    "osName": "visionOS",
                    "osVersion": "26.5.23O471",
                    "hl": "en",
                    "visitorData": guest.visitor,
                }
            },
        });
        let mut request = self
            .http
            .post(format!("{SITE}/youtubei/v1/player?prettyPrint=false"))
            .header(USER_AGENT, DEVICE_AGENT)
            .header(ORIGIN, SITE)
            .header("X-Youtube-Client-Name", CLIENT_ID)
            .header("X-Youtube-Client-Version", CLIENT_VERSION)
            .header("X-Goog-Visitor-Id", &guest.visitor)
            .json(&body);
        if !guest.cookie.is_empty() {
            request = request.header(COOKIE, &guest.cookie);
        }
        super::read("player", request).await
    }
}
