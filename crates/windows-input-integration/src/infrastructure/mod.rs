//! Infrastructure layer: built-in data and the Win32 adapters.

pub mod product_profiles;
#[cfg(windows)]
pub mod win32;
