//! Remembering URLs until they expire.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use tokio::sync::OnceCell;

use crate::Result;
use crate::model::Stream;

/// A URL this close to expiring is not handed out again.
const MARGIN_SECONDS: u64 = 60;
const LIMIT: usize = 200;

type Cell = Arc<OnceCell<Stream>>;

/// Also makes callers that ask for the same song at once share one lookup,
/// which lets a player fetch the next song ahead of time.
#[derive(Default)]
pub struct StreamCache {
    cells: Mutex<HashMap<String, Cell>>,
}

fn usable(stream: &Stream) -> bool {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    stream.expires_at.is_none_or(|at| at > now + MARGIN_SECONDS)
}

impl StreamCache {
    /// Failures are not remembered.
    pub async fn get_or_resolve(
        &self,
        video_id: &str,
        resolve: impl Future<Output = Result<Stream>>,
    ) -> Result<Stream> {
        let cell = {
            let mut cells = self.cells.lock().expect("lock is never poisoned");
            if cells.len() >= LIMIT {
                cells.retain(|_, cell| cell.get().is_some_and(usable));
                if cells.len() >= LIMIT {
                    cells.clear();
                }
            }
            let cell = cells.entry(video_id.to_owned()).or_default();
            if cell.get().is_some_and(|stream| !usable(stream)) {
                *cell = Cell::default();
            }
            cell.clone()
        };
        cell.get_or_try_init(|| resolve).await.cloned()
    }

    /// The one remembered, if it can still be used.
    pub fn get(&self, video_id: &str) -> Option<Stream> {
        let cells = self.cells.lock().expect("lock is never poisoned");
        let stream = cells.get(video_id)?.get();
        stream.filter(|stream| usable(stream)).cloned()
    }

    /// One found elsewhere. It replaces what was there.
    pub fn keep(&self, video_id: &str, stream: Stream) {
        self.cells
            .lock()
            .expect("lock is never poisoned")
            .insert(video_id.to_owned(), Arc::new(OnceCell::from(stream)));
    }

    /// Call after a URL failed to play.
    pub fn forget(&self, video_id: &str) {
        self.cells
            .lock()
            .expect("lock is never poisoned")
            .remove(video_id);
    }
}
