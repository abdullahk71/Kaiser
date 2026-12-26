//! Unofficial YouTube Music API client, anonymous unless an account is
//! connected.
//!
//! When YouTube changes something, the fix should land in one of two places:
//! [`request`] (what we send) or [`parse`] (how we read what comes back).
//! [`model`] holds the types callers see and should rarely need to change.
//! [`stream`] turns a video id into audio, and is the one part that differs
//! between platforms. [`Client`] only glues these together.

mod account;
mod client;
mod error;
pub mod fixture;
pub mod google_account;
pub mod import;
pub mod library;
pub mod model;
pub mod oauth;
pub mod offline;
pub mod parse;
pub mod request;
pub mod spotify_account;
pub mod stream;

pub use client::Client;
pub use error::{Error, Result};
