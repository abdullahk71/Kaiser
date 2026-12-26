//! Signing in through the user's own browser: the authorization code flow with
//! PKCE (RFC 7636), which needs no secret to be kept from the user.

use sha2::{Digest, Sha256};

use crate::{Error, Result};

/// A sign-in under way: the address to open and what to check it against.
pub struct Login {
    pub url: String,
    pub state: String,
    pub verifier: String,
}

/// `parameters` are those particular to the service and the app.
pub(crate) fn login(authorize: &str, parameters: &[(&str, &str)]) -> Result<Login> {
    let verifier = random::<48>()?;
    let state = random::<16>()?;
    let challenge = challenge(&verifier);
    let mut all = vec![
        ("response_type", "code"),
        ("state", state.as_str()),
        ("code_challenge_method", "S256"),
        ("code_challenge", challenge.as_str()),
    ];
    all.extend_from_slice(parameters);
    let url = format!("{authorize}?{}", form(&all));
    Ok(Login {
        url,
        state,
        verifier,
    })
}

/// The code in the query string the browser was sent back with.
pub fn redirect_code(query: &str, state: &str, service: &str) -> Result<String> {
    let value = |name: &str| {
        query
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .find(|(key, _)| *key == name)
            .map(|(_, value)| decode(value))
    };
    // Anything else on this computer can also knock on the door.
    if value("state").as_deref() != Some(state) {
        return Err(Error::Account("that was not the sign-in we started".into()));
    }
    if let Some(why) = value("error") {
        return Err(Error::Account(format!(
            "{service} did not sign you in: {why}"
        )));
    }
    value("code")
        .filter(|code| !code.is_empty())
        .ok_or_else(|| Error::Account(format!("{service} sent no code")))
}

fn challenge(verifier: &str) -> String {
    base64url(&Sha256::digest(verifier.as_bytes()))
}

fn random<const N: usize>() -> Result<String> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes)
        .map_err(|e| Error::Account(format!("no random numbers from the system: {e}")))?;
    Ok(base64url(&bytes))
}

/// Base64 with the URL alphabet and no padding.
fn base64url(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for group in bytes.chunks(3) {
        let mut word = [0; 4];
        word[1..=group.len()].copy_from_slice(group);
        let word = u32::from_be_bytes(word);
        for i in 0..=group.len() {
            out.push(LETTERS[(word >> (18 - 6 * i) & 63) as usize].into());
        }
    }
    out
}

/// `application/x-www-form-urlencoded`.
pub(crate) fn form(pairs: &[(&str, &str)]) -> String {
    let encode = |text: &str| {
        text.bytes()
            .map(|b| match b {
                b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                    char::from(b).to_string()
                }
                _ => format!("%{b:02X}"),
            })
            .collect::<String>()
    };
    pairs
        .iter()
        .map(|(key, value)| format!("{key}={}", encode(value)))
        .collect::<Vec<_>>()
        .join("&")
}

/// Undoes percent-encoding. Google's codes hold a `/`, which arrives as `%2F`.
fn decode(text: &str) -> String {
    let mut bytes = text.bytes();
    let mut out = Vec::with_capacity(text.len());
    while let Some(byte) = bytes.next() {
        let escaped = (byte == b'%')
            .then(|| {
                let mut rest = bytes.clone();
                let hex = [rest.next()?, rest.next()?];
                let value = u8::from_str_radix(std::str::from_utf8(&hex).ok()?, 16).ok()?;
                bytes = rest;
                Some(value)
            })
            .flatten();
        out.push(escaped.unwrap_or(if byte == b'+' { b' ' } else { byte }));
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The worked example of RFC 7636, appendix B.
    #[test]
    fn makes_the_challenge_the_standard_describes() {
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
        assert_eq!(base64url(b"f"), "Zg");
        assert_eq!(base64url(b"fo"), "Zm8");
        assert_eq!(base64url(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn builds_an_address_that_carries_no_secret() {
        let login = login("https://example.invalid/authorize", &[("client_id", "a b")]).unwrap();
        assert!(
            login
                .url
                .starts_with("https://example.invalid/authorize?response_type=code&")
        );
        assert!(login.url.ends_with("&client_id=a%20b"));
        assert!((43..=128).contains(&login.verifier.len()));
        assert!(!login.url.contains(&login.verifier));
    }

    #[test]
    fn takes_the_code_only_from_the_sign_in_it_started() {
        let code = |query| redirect_code(query, "s1", "Google");
        assert_eq!(code("code=4%2F0Ab-c&state=s1&scope=x").unwrap(), "4/0Ab-c");
        assert!(code("code=xyz&state=other").is_err());
        assert!(code("error=access_denied&state=s1").is_err());
        assert!(code("state=s1").is_err());
        assert_eq!(decode("100%+%2"), "100% %2");
    }
}
