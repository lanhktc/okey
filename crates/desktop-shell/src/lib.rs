//! # desktop-shell
//!
//! The desktop face of OKey: tray icon and menu, settings window in Vietnamese and English,
//! settings kept in readable files, a single running instance.
//!
//! - `domain`, `application`: pure core — decides what is shown and saved; no `unsafe`, no OS
//!   call; tested on every OS with fake adapters.
//! - `infrastructure::storage`: TOML files replaced as a whole.
//! - `infrastructure::win32` (Windows only): windows, tray, message loop. The only place with
//!   `unsafe`.

#![deny(unsafe_code)]
#![warn(missing_docs)]

pub mod application;
pub mod domain;
pub mod infrastructure;
