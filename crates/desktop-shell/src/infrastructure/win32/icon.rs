//! Pixels → `HICON`.

use windows_sys::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, DestroyIcon, HICON, ICONINFO,
};

use crate::domain::tray::TrayIcon;
use crate::infrastructure::icon_raster::rasterize;

/// An icon destroyed on drop.
pub(super) struct Icon(HICON);

impl Icon {
    /// Draws `icon` at `size` × `size` pixels.
    pub(super) fn draw(icon: TrayIcon, size: u32) -> Option<Self> {
        Self::of(&rasterize(icon, size), size)
    }

    /// An icon of `size` × `size` pixels, alpha in the highest byte.
    pub(super) fn of(pixels: &[u32], size: u32) -> Option<Self> {
        let count = usize::try_from(size.checked_mul(size)?).ok()?;
        let side = i32::try_from(size).ok().filter(|s| *s > 0)?;
        if pixels.len() != count {
            return None;
        }
        // A mask of zeros: transparency comes from the alpha channel. Rows are 16-bit aligned.
        let mask = vec![0_u8; usize::try_from(size.div_ceil(16) * 2 * size).ok()?];
        // SAFETY: `pixels` holds size × size 32-bit pixels (checked above) and `mask` size
        // rows of 1-bit pixels, both read during the calls only.
        let (color, mask) = unsafe {
            (
                CreateBitmap(side, side, 1, 32, pixels.as_ptr().cast()),
                CreateBitmap(side, side, 1, 1, mask.as_ptr().cast()),
            )
        };
        let info = ICONINFO {
            fIcon: 1,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: color,
        };
        // SAFETY: the icon copies both bitmaps (a null one makes the call fail); they are
        // deleted once right after.
        let handle = unsafe {
            let handle = CreateIconIndirect(&info);
            DeleteObject(color);
            DeleteObject(mask);
            handle
        };
        (!handle.is_null()).then_some(Self(handle))
    }

    pub(super) fn handle(&self) -> HICON {
        self.0
    }
}

impl Drop for Icon {
    fn drop(&mut self) {
        // SAFETY: created by `draw`, destroyed once.
        unsafe { DestroyIcon(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::tray::{TaskbarTheme, TrayGlyph};

    #[test]
    fn every_picture_becomes_an_icon() {
        for glyph in [
            TrayGlyph::Vietnamese,
            TrayGlyph::English,
            TrayGlyph::Unsupported,
            TrayGlyph::Failed,
        ] {
            for theme in [TaskbarTheme::Light, TaskbarTheme::Dark] {
                for size in [16, 20, 33] {
                    let icon = Icon::draw(TrayIcon { glyph, theme }, size).unwrap();
                    assert!(!icon.handle().is_null());
                }
            }
        }
        let icon = TrayIcon {
            glyph: TrayGlyph::Failed,
            theme: TaskbarTheme::Dark,
        };
        assert!(Icon::draw(icon, 0).is_none());
    }
}
