//! The only part of OKey that connects. It fetches one
//! public file from a published place, hands it over and ends. It knows nothing about the
//! user: `okey.exe`, which receives the keys, has no code for this at all.

pub mod address;
pub mod fetch;
#[cfg(windows)]
pub mod winhttp;
