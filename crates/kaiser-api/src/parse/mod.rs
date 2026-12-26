//! Turning response JSON into [`crate::model`] types. No network access here,
//! so everything can be tested against the files in `tests/fixtures`.
//!
//! Renderers are located by name rather than by their full path, so that a new
//! wrapper around them does not break parsing.

pub mod account;
pub mod album;
pub mod artist;
pub mod config;
pub mod export;
pub mod feed;
pub mod google;
mod header;
mod item;
pub mod link;
pub mod lyrics;
pub mod oauth;
pub mod player;
pub mod playlist;
pub mod radio;
pub mod search;
pub mod spotify;
pub mod spotify_web;
pub mod stream;
pub mod suggestions;
mod tree;
mod two_row;
