//! The window comes back where, and as large as, it was left.

use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{PhysicalPosition, PhysicalSize, WebviewWindow, Window};

/// Position and size in screen pixels. While maximized they stay those of the
/// window before it was, which is what un-maximizing goes back to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    maximized: bool,
}

pub struct WindowState {
    file: PathBuf,
    place: Mutex<Option<Place>>,
}

impl WindowState {
    pub fn open(file: PathBuf) -> Self {
        let saved = std::fs::read(&file)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok());
        Self {
            file,
            place: Mutex::new(saved),
        }
    }

    pub fn restore(&self, window: &WebviewWindow) {
        let Some(place) = self.place.lock().ok().and_then(|p| *p) else {
            return;
        };
        let screens: Vec<_> = window
            .available_monitors()
            .unwrap_or_default()
            .iter()
            .map(|m| {
                let (at, size) = (m.position(), m.size());
                (at.x, at.y, size.width, size.height)
            })
            .collect();
        // A screen that has since been unplugged must not hide the window.
        if fits(place, &screens) {
            let _ = window.set_size(PhysicalSize::new(place.width, place.height));
            let _ = window.set_position(PhysicalPosition::new(place.x, place.y));
        }
        if place.maximized {
            let _ = window.maximize();
        }
    }

    /// Note where the window is now. Called as it moves, so nothing is written.
    pub fn track(&self, window: &Window) {
        if window.is_minimized().unwrap_or(false) {
            return;
        }
        let maximized = window.is_maximized().unwrap_or(false);
        let (Ok(at), Ok(size)) = (window.outer_position(), window.inner_size()) else {
            return;
        };
        // While maximizing, Windows reports the move before it says the window
        // is maximized, so a window as wide as its screen counts as that too.
        let whole = window
            .current_monitor()
            .ok()
            .flatten()
            .is_some_and(|screen| size.width >= screen.size().width);
        let now = Place {
            x: at.x,
            y: at.y,
            width: size.width,
            height: size.height,
            maximized,
        };
        if let Ok(mut place) = self.place.lock() {
            *place = Some(match *place {
                Some(before) if maximized || whole => Place {
                    maximized,
                    ..before
                },
                _ => now,
            });
        }
    }

    pub fn save(&self) {
        let Some(place) = self.place.lock().ok().and_then(|p| *p) else {
            return;
        };
        // Losing where the window was is not worth a message.
        if let Ok(bytes) = serde_json::to_vec(&place) {
            let _ = std::fs::create_dir_all(self.file.parent().unwrap_or(&self.file));
            let _ = std::fs::write(&self.file, bytes);
        }
    }
}

/// Whether enough of the top edge is on a screen to take hold of the window.
fn fits(place: Place, screens: &[(i32, i32, u32, u32)]) -> bool {
    const GRIP: i64 = 100;
    screens.iter().any(|&(x, y, width, height)| {
        let left = i64::from(place.x).max(i64::from(x));
        let right =
            (i64::from(place.x) + i64::from(place.width)).min(i64::from(x) + i64::from(width));
        // Windows puts a window's frame a few pixels above the screen.
        let top = i64::from(place.y) - i64::from(y);
        right - left >= GRIP && (-16..i64::from(height) - GRIP / 2).contains(&top)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: i32, y: i32) -> Place {
        Place {
            x,
            y,
            width: 1100,
            height: 720,
            maximized: false,
        }
    }

    #[test]
    fn keeps_off_screens_that_are_gone() {
        let one = [(0, 0, 1920, 1080)];
        assert!(fits(at(100, 100), &one));
        assert!(fits(at(-8, -8), &one));
        assert!(fits(at(1800, 500), &one));
        // Where a second screen used to be.
        assert!(!fits(at(2500, 100), &one));
        assert!(!fits(at(100, 1070), &one));
        assert!(!fits(at(100, -600), &one));
        assert!(fits(at(2500, 100), &[one[0], (1920, 0, 1920, 1080)]));
    }
}
