//! For tests: how a window that never appears would look, drawn into memory. With the
//! environment variable `OKEY_PICTURES` set to a folder, the pictures are kept there for a
//! person to look at.

use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{COLORREF, HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, GdiFlush, GetDC, HDC, MapWindowPoints, RDW_ALLCHILDREN,
    RDW_ERASE, RDW_FRAME, RDW_INVALIDATE, RDW_UPDATENOW, RedrawWindow, ReleaseDC, SRCCOPY,
    SelectObject,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetClientRect, GetWindowLongPtrW, GetWindowRect, LWA_ALPHA, SWP_HIDEWINDOW,
    SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SetLayeredWindowAttributes,
    SetWindowLongPtrW, SetWindowPos, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TRANSPARENT,
};

use super::{system, wide};

/// Description of a manifest (`ACTCTXW`); declared here because only tests need it.
#[repr(C)]
struct ActivationContext {
    size: u32,
    flags: u32,
    source: *const u16,
    architecture: u16,
    language: u16,
    directory: *const u16,
    resource: *const u16,
    application: *const u16,
    module: *const core::ffi::c_void,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateActCtxW(context: *const ActivationContext) -> *mut core::ffi::c_void;
    fn ActivateActCtx(context: *mut core::ffi::c_void, cookie: *mut usize) -> i32;
}

/// Gives this thread the standard controls of `okey.exe` (version 6). A test program has no
/// manifest; a file of Windows holds one that asks for just that.
pub(super) fn use_current_controls() {
    const RESOURCE_IS_VALID: u32 = 0x8;
    let file = system::system_folder().unwrap().join("shell32.dll");
    let file = wide(&file.display().to_string());
    let context = ActivationContext {
        size: u32::try_from(size_of::<ActivationContext>()).unwrap(),
        flags: RESOURCE_IS_VALID,
        source: file.as_ptr(),
        architecture: 0,
        language: 0,
        directory: null(),
        resource: std::ptr::without_provenance(124),
        application: null(),
        module: null(),
    };
    let mut cookie = 0;
    // SAFETY: complete description that outlives the call; it stays active until the test
    // program ends.
    unsafe {
        let handle = CreateActCtxW(&context);
        assert_ne!(handle.addr(), usize::MAX, "no manifest in this Windows");
        assert_ne!(ActivateActCtx(handle, &mut cookie), 0);
    }
}

/// A picture: 0x00RRGGBB per pixel.
pub(super) struct Picture {
    pub(super) width: i32,
    pub(super) height: i32,
    pixels: Vec<u32>,
}

impl PartialEq for Picture {
    fn eq(&self, other: &Self) -> bool {
        self.width == other.width && self.pixels == other.pixels
    }
}

/// Lets `draw` draw a picture.
pub(super) fn drawn(width: i32, height: i32, draw: impl FnOnce(HDC)) -> Picture {
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: u32::try_from(size_of::<BITMAPINFOHEADER>()).unwrap(),
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..BITMAPINFOHEADER::default()
        },
        ..BITMAPINFO::default()
    };
    let count = usize::try_from(width * height).unwrap();
    let mut bits = null_mut();
    // SAFETY: the bitmap holds `count` pixels and is read before it is deleted; every object
    // is released once.
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        assert!(!bitmap.is_null());
        let previous = SelectObject(dc, bitmap);
        draw(dc);
        GdiFlush();
        let pixels = std::slice::from_raw_parts(bits.cast::<u32>(), count).to_vec();
        SelectObject(dc, previous);
        DeleteObject(bitmap);
        DeleteDC(dc);
        Picture {
            width,
            height,
            pixels,
        }
    }
}

/// Position of a child inside its parent.
pub(super) fn area_in(parent: HWND, window: HWND) -> RECT {
    let mut rect = RECT::default();
    // SAFETY: `rect` is valid for writes and is two points in memory.
    unsafe {
        GetWindowRect(window, &mut rect);
        MapWindowPoints(null_mut(), parent, (&raw mut rect).cast(), 2);
    }
    rect
}

/// Whether values side by side are blocks of their own: the ground of the window between them,
/// and the color of a button where nothing is chosen.
pub(super) fn are_blocks(window: HWND, picture: &Picture, values: &[HWND]) -> bool {
    use super::controls::is_checked;
    let colors = super::paint::Colors::now();
    let middle = |a: &RECT| (a.top + a.bottom) / 2;
    let areas: Vec<_> = values.iter().map(|v| (*v, area_in(window, *v))).collect();
    let apart = areas.windows(2).all(|pair| {
        let [(_, a), (_, b)] = pair else { return false };
        picture.at((a.right + b.left) / 2, middle(a)) == colors.face
    });
    let mut free = areas.iter().filter(|(v, _)| !is_checked(*v));
    apart && free.all(|(_, a)| picture.at(a.left + 12, middle(a)) == colors.button[0])
}

/// Whether the mouse over `control` looks as if it could click.
pub(super) fn is_hand_on(window: HWND, control: HWND) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetCursor, IDC_ARROW, IDC_HAND, LoadCursorW, SetCursor, WM_SETCURSOR,
    };
    // SAFETY: shared cursors of Windows; the one of this thread, which has no visible window.
    unsafe {
        let before = SetCursor(LoadCursorW(null_mut(), IDC_ARROW));
        let answer = super::controls::send(window, WM_SETCURSOR, control as usize, 0);
        let is_hand = GetCursor() == LoadCursorW(null_mut(), IDC_HAND);
        SetCursor(before);
        assert_eq!(is_hand, answer != 0, "Windows would change it again");
        is_hand
    }
}

/// The inside of a window as Windows really paints it: "shown" for a moment, but completely
/// transparent, so that nobody sees it and the mouse goes through it; without the keyboard and
/// without a button in the taskbar. Then it is hidden again.
///
/// WHY not `WM_PRINT`, which needs no visible window: some standard controls also draw outside
/// of that message, and then the picture is better than what the user sees.
pub(super) fn picture_of(window: HWND) -> Picture {
    let keep_size = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
    let (mut client, mut place) = (RECT::default(), RECT::default());
    // SAFETY: both are valid for writes; window of this thread, put back as it was.
    unsafe {
        GetClientRect(window, &mut client);
        GetWindowRect(window, &mut place);
        let style = GetWindowLongPtrW(window, GWL_EXSTYLE);
        let quiet = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let quiet = isize::try_from(quiet).unwrap();
        SetWindowLongPtrW(window, GWL_EXSTYLE, style | quiet);
        assert_ne!(SetLayeredWindowAttributes(window, 0, 0, LWA_ALPHA), 0);
        let flags = keep_size | SWP_SHOWWINDOW;
        // On the first screen: Windows does not paint what lies outside of all of them.
        SetWindowPos(window, null_mut(), 0, 0, 0, 0, flags);
        let all = RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN | RDW_UPDATENOW;
        RedrawWindow(window, null(), null_mut(), all);
        let picture = drawn(client.right, client.bottom, |dc| {
            let source = GetDC(window);
            BitBlt(dc, 0, 0, client.right, client.bottom, source, 0, 0, SRCCOPY);
            ReleaseDC(window, source);
        });
        let flags = keep_size | SWP_HIDEWINDOW;
        SetWindowPos(window, null_mut(), place.left, place.top, 0, 0, flags);
        SetWindowLongPtrW(window, GWL_EXSTYLE, style);
        picture
    }
}

/// "Shows" a window like [`picture_of`] while `f` runs: completely transparent.
pub(super) fn while_shown(window: HWND, f: impl FnOnce()) {
    let flags = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
    // SAFETY: window of this thread, put back as it was.
    unsafe {
        let style = GetWindowLongPtrW(window, GWL_EXSTYLE);
        let quiet = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let quiet = isize::try_from(quiet).unwrap();
        SetWindowLongPtrW(window, GWL_EXSTYLE, style | quiet);
        assert_ne!(SetLayeredWindowAttributes(window, 0, 0, LWA_ALPHA), 0);
        SetWindowPos(window, null_mut(), 0, 0, 0, 0, flags | SWP_SHOWWINDOW);
        f();
        SetWindowPos(window, null_mut(), 0, 0, 0, 0, flags | SWP_HIDEWINDOW);
        SetWindowLongPtrW(window, GWL_EXSTYLE, style);
    }
}

/// What is on the screen of a window now, without drawing any of it again; see [`while_shown`].
pub(super) fn on_the_screen(window: HWND) -> Picture {
    let mut client = RECT::default();
    // SAFETY: `client` is valid for writes.
    unsafe { GetClientRect(window, &mut client) };
    let (width, height) = (client.right, client.bottom);
    drawn(width, height, |dc| {
        // SAFETY: valid window; its device context is given back.
        unsafe {
            let from = GetDC(window);
            assert_ne!(BitBlt(dc, 0, 0, width, height, from, 0, 0, SRCCOPY), 0);
            ReleaseDC(window, from);
        }
    })
}

impl Picture {
    /// Color of a pixel.
    pub(super) fn at(&self, x: i32, y: i32) -> COLORREF {
        assert!((0..self.width).contains(&x) && (0..self.height).contains(&y));
        let pixel = self.pixels[usize::try_from(y * self.width + x).unwrap()];
        (pixel >> 16) & 0xFF | pixel & 0xFF00 | (pixel & 0xFF) << 16
    }

    /// Share of the pixels of `area` with this color, in percent.
    pub(super) fn share(&self, area: RECT, color: COLORREF) -> i32 {
        self.share_in_thousandths(area, color) / 10
    }

    /// The same for something small.
    pub(super) fn share_in_thousandths(&self, area: RECT, color: COLORREF) -> i32 {
        let mut found = 0;
        for y in area.top..area.bottom {
            found += (area.left..area.right)
                .filter(|x| self.at(*x, y) == color)
                .count();
        }
        let all = (area.right - area.left) * (area.bottom - area.top);
        i32::try_from(found).unwrap() * 1000 / all.max(1)
    }

    /// Keeps the picture for a person, when asked to.
    #[allow(
        clippy::disallowed_methods,
        reason = "a tool for tests; it writes only where the person running them says"
    )]
    pub(super) fn keep(&self, name: &str) {
        let Some(folder) = std::env::var_os("OKEY_PICTURES") else {
            return;
        };
        let size = u32::try_from(self.pixels.len() * 4).unwrap();
        let mut file = b"BM".to_vec();
        for value in [size + 54, 0, 54, 40] {
            file.extend(value.to_le_bytes());
        }
        file.extend(self.width.to_le_bytes());
        file.extend((-self.height).to_le_bytes());
        file.extend([1, 0, 32, 0]);
        for value in [0, size, 0, 0, 0, 0] {
            file.extend(u32::to_le_bytes(value));
        }
        file.extend(self.pixels.iter().flat_map(|p| p.to_le_bytes()));
        let path = std::path::Path::new(&folder).join(format!("{name}.bmp"));
        std::fs::write(path, file).unwrap();
    }
}
