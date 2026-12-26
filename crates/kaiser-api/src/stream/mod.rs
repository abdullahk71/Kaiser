//! Turning a video id into audio.
//!
//! It sits behind [`StreamResolver`]. [`Direct`] is the one in use: our own
//! request, on every platform, with no other program involved.

mod cache;
mod direct;
mod memory;
mod visitor;

use std::future::Future;
use std::pin::Pin;

pub use cache::StreamCache;
pub use direct::Direct;

use crate::Result;
use crate::model::Stream;

/// AAC at about 128 kbit/s in an m4a container.
const AUDIO_ITAG: u32 = 140;

pub type Resolving<'a> = Pin<Box<dyn Future<Output = Result<Stream>> + Send + 'a>>;

pub trait StreamResolver: Send + Sync {
    /// `video_id` has already been checked to be well formed.
    fn resolve<'a>(&'a self, video_id: &'a str) -> Resolving<'a>;
}

impl<T: StreamResolver + ?Sized> StreamResolver for std::sync::Arc<T> {
    fn resolve<'a>(&'a self, video_id: &'a str) -> Resolving<'a> {
        (**self).resolve(video_id)
    }
}
