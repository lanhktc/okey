//! Infrastructure layer: settings files, icon pixels and Win32.

mod grain;
pub mod icon_raster;
pub mod storage;
#[cfg(windows)]
pub mod win32;
