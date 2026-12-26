//! The visitor that last served a song, kept for the next start. Whether
//! YouTube serves a visitor whole files is settled when it arrives, so one that
//! it does is worth holding on to.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// Seconds after which it is left behind all the same.
const GOOD_FOR: u64 = 24 * 60 * 60;

#[derive(Serialize, Deserialize)]
struct Saved<T> {
    since: u64,
    visitor: T,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// The one kept in `file`, unless it is too old or cannot be read.
pub fn recall<T: DeserializeOwned>(file: &Path) -> Option<T> {
    let text = std::fs::read_to_string(file).ok()?;
    match serde_json::from_str::<Saved<T>>(&text) {
        Ok(saved) if now().saturating_sub(saved.since) < GOOD_FOR => Some(saved.visitor),
        _ => {
            forget(file);
            None
        }
    }
}

/// Keeps `visitor`, unless one is kept already. Failing to is no matter: the
/// next start gets a new one.
pub fn keep<T: Serialize>(file: &Path, visitor: &T) {
    if file.exists() {
        return;
    }
    let saved = Saved {
        since: now(),
        visitor,
    };
    if let Ok(text) = serde_json::to_string(&saved) {
        if let Some(folder) = file.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        let _ = std::fs::write(file, text);
    }
}

pub fn forget(file: &Path) {
    let _ = std::fs::remove_file(file);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_first_until_it_is_forgotten() {
        let file = std::env::temp_dir().join(format!("kaiser-visitor-{}.json", std::process::id()));
        forget(&file);
        assert_eq!(recall::<u32>(&file), None);
        keep(&file, &1);
        keep(&file, &2);
        assert_eq!(recall::<u32>(&file), Some(1));
        forget(&file);
        assert_eq!(recall::<u32>(&file), None);
    }

    #[test]
    fn an_old_or_broken_one_is_left_behind() {
        let file = std::env::temp_dir().join(format!("kaiser-old-{}.json", std::process::id()));
        for text in [r#"{"since":0,"visitor":1}"#, "not json"] {
            std::fs::write(&file, text).unwrap();
            assert_eq!(recall::<u32>(&file), None);
            assert!(!file.exists());
        }
    }
}
