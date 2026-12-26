//! Values YouTube gives a visitor, in its pages and answers.

use serde_json::Value;

/// Read `INNERTUBE_CLIENT_VERSION` out of the home page.
pub fn client_version(html: &str) -> Option<String> {
    let (_, rest) = html.split_once("\"INNERTUBE_CLIENT_VERSION\":\"")?;
    let (version, _) = rest.split_once('"')?;
    let plausible = !version.is_empty() && version.bytes().all(|b| b.is_ascii_digit() || b == b'.');
    plausible.then(|| version.to_owned())
}

/// A `Cookie` header: `start`, and what the `Set-Cookie` lines of a response
/// add to it. Cookies being cleared are left out.
pub fn cookie_header<'a>(start: &str, set: impl Iterator<Item = &'a str>) -> String {
    let mut header = start.to_owned();
    for line in set {
        let pair = line.split(';').next().unwrap_or_default().trim();
        if pair
            .split_once('=')
            .is_some_and(|(_, value)| !value.is_empty())
        {
            header.push_str("; ");
            header.push_str(pair);
        }
    }
    header
}

/// The anonymous visitor id that `/player` expects back.
pub fn visitor_data(html: &str) -> Option<String> {
    string_value(html, "VISITOR_DATA").map(str::to_owned)
}

/// The same id, as an InnerTube answer names it.
pub fn response_visitor(response: &Value) -> Option<String> {
    let visitor = response["responseContext"]["visitorData"].as_str()?;
    (!visitor.is_empty()).then(|| visitor.to_owned())
}

fn string_value<'a>(html: &'a str, key: &str) -> Option<&'a str> {
    let (_, rest) = html.split_once(&format!("\"{key}\":\""))?;
    let (value, _) = rest.split_once('"')?;
    (!value.is_empty()).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_version() {
        let html = r#"ytcfg.set({"INNERTUBE_CLIENT_VERSION":"1.20261213.16.00","X":1});"#;
        assert_eq!(client_version(html).as_deref(), Some("1.20261213.16.00"));
    }

    #[test]
    fn reads_the_visitor() {
        let html = r#"{"VISITOR_DATA":"Cg%3D%3D"}"#;
        assert_eq!(visitor_data(html).as_deref(), Some("Cg%3D%3D"));
    }

    #[test]
    fn reads_the_visitor_of_an_answer() {
        let answer = serde_json::json!({"responseContext": {"visitorData": "Cgt"}});
        assert_eq!(response_visitor(&answer).as_deref(), Some("Cgt"));
        assert_eq!(response_visitor(&serde_json::json!({})), None);
    }

    #[test]
    fn gathers_cookies() {
        let set = [
            "YSC=abc; Domain=.youtube.com; Secure",
            "GPS=; Max-Age=0",
            "nonsense",
            "VISITOR_INFO1_LIVE=d=e; Path=/",
        ];
        assert_eq!(
            cookie_header("SOCS=CAI", set.into_iter()),
            "SOCS=CAI; YSC=abc; VISITOR_INFO1_LIVE=d=e"
        );
    }

    #[test]
    fn rejects_missing_or_odd_values() {
        assert_eq!(client_version("<html></html>"), None);
        assert_eq!(client_version(r#""INNERTUBE_CLIENT_VERSION":"<x>""#), None);
    }
}
