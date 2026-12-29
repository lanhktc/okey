//! Pictures with transparency: made from memory, and shown in a window of any shape.

use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{HWND, POINT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GdiFlush, GetDC,
    HDC, ReleaseDC, SelectObject,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow};

/// The memory of a picture: `count` pixels, row by row from the top.
///
/// WHY not a slice: Windows draws into the same memory behind the back of the compiler.
#[derive(Clone, Copy)]
struct Pixels {
    start: *mut u32,
    count: usize,
}

impl Pixels {
    /// Replaces the first pixels.
    fn set(self, colors: impl Iterator<Item = u32>) {
        for (i, color) in colors.take(self.count).enumerate() {
            // SAFETY: inside the picture, which exists while [`with_picture`] runs its `work`.
            unsafe { self.start.add(i).write(color) };
        }
    }

    /// Copies all of them, with everything drawn so far.
    fn get(self) -> Vec<u32> {
        // SAFETY: no arguments; what was drawn is in memory afterwards.
        unsafe { GdiFlush() };
        // SAFETY: as in `set`.
        let pixel = |i| unsafe { self.start.add(i).read() };
        (0..self.count).map(pixel).collect()
    }
}

/// Runs `work` with a new picture: its device context and its pixels. The picture is
/// gone afterwards.
fn with_picture<R>((width, height): (i32, i32), work: impl FnOnce(HDC, Pixels) -> R) -> Option<R> {
    if width < 0 {
        return None;
    }
    let count = usize::try_from(width.checked_mul(height)?).ok()?;
    if count == 0 {
        return None;
    }
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: u32::try_from(size_of::<BITMAPINFOHEADER>()).unwrap_or(0),
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..BITMAPINFOHEADER::default()
        },
        ..BITMAPINFO::default()
    };
    // SAFETY: the bitmap has exactly width × height 32-bit pixels and exists while `work` runs.
    // Every object is released once, the bitmap after the previous one is selected again.
    unsafe {
        let screen = GetDC(null_mut());
        let dc = CreateCompatibleDC(screen);
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        let mut result = None;
        if !bitmap.is_null() && !bits.is_null() {
            let previous = SelectObject(dc, bitmap);
            let start = bits.cast::<u32>();
            result = Some(work(dc, Pixels { start, count }));
            SelectObject(dc, previous);
            DeleteObject(bitmap);
        }
        DeleteDC(dc);
        ReleaseDC(null_mut(), screen);
        result
    }
}

/// Gives a layered window this picture: `side` × `side` pixels, alpha in the highest byte, the
/// colors already multiplied by it.
pub(super) fn show_pixels(window: HWND, pixels: &[u32], side: i32) {
    show_picture(window, pixels, (side, side));
}

/// The same for a picture of any width and height.
pub(super) fn show_picture(window: HWND, pixels: &[u32], size: (i32, i32)) {
    let blend = BLENDFUNCTION {
        #[allow(clippy::cast_possible_truncation, reason = "constants below 256")]
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        #[allow(clippy::cast_possible_truncation, reason = "constants below 256")]
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    let extent = SIZE {
        cx: size.0,
        cy: size.1,
    };
    let origin = POINT { x: 0, y: 0 };
    with_picture(size, |dc, target| {
        target.set(pixels.iter().copied());
        // SAFETY: every pointer is valid for the call; the window keeps its own copy.
        unsafe {
            UpdateLayeredWindow(
                window,
                null_mut(),
                null(),
                &extent,
                dc,
                &origin,
                0,
                &blend,
                ULW_ALPHA,
            )
        };
    });
}

/// The colors of what `draw` draws on black.
pub(super) fn drawn_on_black(size: (i32, i32), draw: impl FnOnce(HDC)) -> Vec<u32> {
    // A new picture is black.
    with_picture(size, |dc, pixels| {
        draw(dc);
        pixels.get()
    })
    .unwrap_or_default()
}

/// What `draw` draws, with its transparency, in the form [`show_pixels`] takes.
///
/// WHY drawn twice: Windows draws icons of every kind, but tells their transparency for some
/// kinds only. How much of a white background comes through, compared with a black one, tells
/// it for all.
pub(super) fn drawn_pixels(side: i32, draw: impl Fn(HDC)) -> Vec<u32> {
    let on = |background: u32| {
        with_picture((side, side), |dc, pixels| {
            pixels.set(std::iter::repeat(background));
            draw(dc);
            pixels.get()
        })
        .unwrap_or_default()
    };
    let (black, white) = (on(0), on(0x00FF_FFFF));
    black
        .into_iter()
        .zip(white)
        .map(|(on_black, on_white)| {
            let green = |color: u32| (color >> 8) & 0xFF;
            let through = green(on_white).saturating_sub(green(on_black));
            (255 - through) << 24 | on_black & 0x00FF_FFFF
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use windows_sys::Win32::Foundation::RECT;

    use super::*;
    use crate::infrastructure::win32::paint::{fill, rgb};

    #[test]
    fn what_is_not_drawn_is_transparent() {
        let red = |dc| {
            let half = RECT {
                right: 2,
                bottom: 4,
                ..RECT::default()
            };
            fill(dc, half, rgb(0xFF, 0, 0));
        };
        let pixels = drawn_pixels(4, red);
        assert_eq!(pixels.len(), 16);
        for row in pixels.chunks(4) {
            assert_eq!(row, [0xFFFF_0000, 0xFFFF_0000, 0, 0]);
        }
        assert!(drawn_pixels(0, red).is_empty() && drawn_pixels(-1, red).is_empty());
    }
}
