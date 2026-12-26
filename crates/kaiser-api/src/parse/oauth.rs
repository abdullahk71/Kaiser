//! The answer to a request for tokens, which OAuth fixes for every service.

use serde_json::Value;

use crate::model::Tokens;
use crate::{Error, Result};

pub fn tokens(service: &'static str, status: u16, body: &Value) -> Result<Tokens> {
    if status != 200 {
        // The one answer that means the sign-in itself is no longer good.
        if body["error"] == "invalid_grant" {
            return Err(Error::SignedOut(service));
        }
        let why = body["error_description"]
            .as_str()
            .or(body["error"].as_str())
            .unwrap_or("no reason given");
        return Err(Error::Account(format!(
            "{service} refused the sign-in: {why}"
        )));
    }
    Ok(Tokens {
        access: body["access_token"]
            .as_str()
            .ok_or_else(|| Error::parse(format!("{service} sent no access token")))?
            .into(),
        refresh: body["refresh_token"].as_str().map(str::to_owned),
        expires_in: body["expires_in"].as_u64().unwrap_or(3600),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn reads_tokens_and_tells_an_expired_sign_in_apart() {
        let body = json!({"access_token": "a", "refresh_token": "r", "expires_in": 3600});
        let good = tokens("Spotify", 200, &body).unwrap();
        assert_eq!(
            (good.access.as_str(), good.refresh.as_deref()),
            ("a", Some("r"))
        );

        let expired = tokens("Google", 400, &json!({"error": "invalid_grant"}));
        assert!(matches!(expired, Err(Error::SignedOut("Google"))));
        let other = tokens("Google", 401, &json!({"error": "invalid_client"}));
        assert!(matches!(other, Err(Error::Account(why)) if why.contains("invalid_client")));
    }
}
