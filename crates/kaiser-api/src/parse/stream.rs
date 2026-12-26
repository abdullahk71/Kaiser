//! Things that can be read from a media URL itself.

/// Unix time after which the URL stops working, from its `expire` parameter.
pub fn expiry(url: &str) -> Option<u64> {
    let (_, query) = url.split_once('?')?;
    query
        .split('&')
        .find_map(|pair| pair.strip_prefix("expire="))?
        .parse()
        .ok()
}

/// A `Content-Range` header, `bytes first-last/total`.
pub fn content_range(header: &str) -> Option<(u64, u64, u64)> {
    let (range, total) = header.strip_prefix("bytes ")?.split_once('/')?;
    let (first, last) = range.split_once('-')?;
    let (first, last, total) = (first.parse().ok()?, last.parse().ok()?, total.parse().ok()?);
    (first <= last && last < total).then_some((first, last, total))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_which_part_of_a_file_came_back() {
        assert_eq!(content_range("bytes 0-99/500"), Some((0, 99, 500)));
        assert_eq!(content_range("bytes 500-599/500"), None);
        assert_eq!(content_range("bytes */500"), None);
    }

    #[test]
    fn reads_the_expire_parameter() {
        let url = "https://example.invalid/videoplayback?a=1&expire=1800000000&itag=140";
        assert_eq!(expiry(url), Some(1_800_000_000));
        assert_eq!(expiry("https://example.invalid/videoplayback"), None);
    }
}
