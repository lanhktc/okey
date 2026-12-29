//! # windows-input-integration
//!
//! Bridge between Windows and `typing-engine`: receives keys system-wide, works out where they
//! are going (application, field kind, full screen, privilege) and delivers the engine's
//! replacements safely. Keys always reach the application when anything is slow, fails or is
//! uncertain.
//!
//! - `domain`, `application`: pure coordination core — no `unsafe`, no OS call, no clock
//!   (time comes through the `Clock` port); tested on every OS with fake adapters.
//! - `infrastructure::win32` (Windows only): low-level hooks, `SendInput`, WinEvent, process
//!   and token queries, UI Automation. The only place with `unsafe`.
//!
//! ```
//! use windows_input_integration::application::{InputCoordinatorFactory, StartConfig};
//! use windows_input_integration::infrastructure::product_profiles::builtin_profiles;
//!
//! let (coordinator, rejected) =
//!     InputCoordinatorFactory::create(StartConfig::default(), &builtin_profiles())?;
//! assert!(rejected.is_empty());
//! assert_eq!(coordinator.mode(), typing_engine::InputMode::Vietnamese);
//! # Ok::<(), windows_input_integration::application::StartError>(())
//! ```

#![deny(unsafe_code)]
#![warn(missing_docs)]

pub mod application;
pub mod domain;
pub mod infrastructure;
