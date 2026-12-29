//! Infrastructure layer: settings files, icon pixels and Win32.

pub mod icon_raster;
pub mod storage;
#[cfg(windows)]
pub mod win32;
