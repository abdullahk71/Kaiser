//! What a pasted link points at.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Link {
    Spotify { kind: &'static str, id: String },
    YoutubePlaylist(String),
}

/// An explanation for the listener when the link cannot be imported.
pub fn parse(link: &str) -> Result<Link, &'static str> {
    let link = link.trim();
    if link.starts_with("spotify:") || link.contains("open.spotify.com/") {
        return spotify(link);
    }
    if link.contains("spotify.link/") {
        return Err(
            "open that short link in a browser and paste the full open.spotify.com address",
        );
    }
    if link.contains("youtube.com/") {
        let id = link
            .split_once(['?', '&'])
            .into_iter()
            .flat_map(|(_, query)| query.split(['&', '#']))
            .find_map(|pair| pair.strip_prefix("list="))
            .filter(|id| is_id(id))
            .ok_or("that YouTube link has no playlist in it")?;
        if id == "LM" || id == "LL" || id == "WL" {
            return Err("that list is private to your account; import a file export instead");
        }
        return Ok(Link::YoutubePlaylist(id.to_owned()));
    }
    Err("paste a Spotify or YouTube Music playlist link")
}

fn spotify(link: &str) -> Result<Link, &'static str> {
    let path = link.split(['?', '#']).next().unwrap_or_default();
    let mut parts = path.split(['/', ':']).filter(|p| !p.is_empty());
    while let Some(part) = parts.next() {
        let kind = match part {
            "playlist" => "playlist",
            "album" => "album",
            "collection" => {
                return Err("Liked Songs are private; import a file export of them instead");
            }
            _ => continue,
        };
        return match parts.next() {
            Some(id) if is_id(id) => Ok(Link::Spotify {
                kind,
                id: id.to_owned(),
            }),
            _ => Err("that Spotify link is incomplete"),
        };
    }
    Err("only Spotify playlist and album links can be imported")
}

fn is_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
