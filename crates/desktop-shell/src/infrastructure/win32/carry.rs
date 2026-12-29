//! Dragging the floating button and the open widget: whichever the user holds, both move. Only the place of the button is remembered.

use std::cell::Cell;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, GetWindowRect, IDC_SIZEALL, LoadCursorW, SM_CXDRAG, SM_CYDRAG,
    SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetCursor, SetWindowPos,
};

use super::controls::work_area;
use super::host;
use crate::domain::floating::{Block, shifts_inside};

/// A window that follows the mouse, and its corner before.
type Carried = (HWND, (i32, i32));

/// A press that may become a click or a drag.
#[derive(Clone, Copy)]
struct Press {
    cursor: POINT,
    /// The window the user holds, then the other one if it is there.
    windows: [Option<Carried>; 2],
    dragging: bool,
}

/// How a press ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Release {
    /// There was none.
    Nothing,
    /// The mouse hardly moved.
    Click,
    /// The windows are at their new place.
    Dragged,
}

thread_local! {
    static PRESS: Cell<Option<Press>> = const { Cell::new(None) };
}

fn rect_of(window: HWND) -> RECT {
    let mut rect = RECT::default();
    // SAFETY: `rect` is valid for writes.
    unsafe { GetWindowRect(window, &mut rect) };
    rect
}

fn move_to(window: HWND, (x, y): (i32, i32)) {
    let flags = SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER;
    // SAFETY: plain values; the window is not activated.
    unsafe { SetWindowPos(window, null_mut(), x, y, 0, 0, flags) };
}

/// The mouse button went down at `cursor` on `held`, the button or the ground of the widget.
pub(super) fn press(held: HWND, cursor: POINT) {
    let with_corner = |window| {
        let rect = rect_of(window);
        (window, (rect.left, rect.top))
    };
    let other = host::button_and_widget()
        .into_iter()
        .flatten()
        .find(|w| *w != held);
    // WHY first: whoever had the mouse is told at once that it lost it, and that would end the
    // press remembered below.
    // SAFETY: window of this thread. Mouse capture is not the keyboard focus.
    unsafe { SetCapture(held) };
    PRESS.set(Some(Press {
        cursor,
        windows: [Some(held), other].map(|w| w.map(with_corner)),
        dragging: false,
    }));
}

/// Whether the user is moving the windows. The place under the mouse then wins over the
/// remembered one.
pub(super) fn is_dragging() -> bool {
    PRESS.get().is_some_and(|p| p.dragging)
}

/// The mouse is at `now`; `false` when nothing is held. The windows follow once it left the
/// small area that still counts as a click.
pub(super) fn moves(now: POINT) -> bool {
    let Some(press) = PRESS.get() else {
        return false;
    };
    let (dx, dy) = (now.x - press.cursor.x, now.y - press.cursor.y);
    if !press.dragging {
        // SAFETY: plain values.
        let slack = unsafe { (GetSystemMetrics(SM_CXDRAG), GetSystemMetrics(SM_CYDRAG)) };
        if dx.abs() <= slack.0 && dy.abs() <= slack.1 {
            return true;
        }
        PRESS.set(Some(Press {
            dragging: true,
            ..press
        }));
        // Stays until the mouse is released: Windows does not ask for another one meanwhile.
        // SAFETY: a cursor of Windows, never destroyed.
        unsafe { SetCursor(LoadCursorW(null_mut(), IDC_SIZEALL)) };
    }
    for (window, (x, y)) in press.windows.into_iter().flatten() {
        move_to(window, (x + dx, y + dy));
    }
    true
}

/// The mouse button was released at `now`.
pub(super) fn release(now: POINT) -> Release {
    let Some(press) = PRESS.take() else {
        return Release::Nothing;
    };
    // SAFETY: no arguments; the capture is the one of `press`.
    unsafe { ReleaseCapture() };
    settle(press, now)
}

/// Something else took the mouse: the drag ends where the windows are.
pub(super) fn lost(now: POINT) -> Release {
    PRESS
        .take()
        .map_or(Release::Nothing, |press| settle(press, now))
}

/// Esc, or the widget goes away: both are where they were before, nothing is remembered.
pub(super) fn cancel() {
    let Some(press) = PRESS.take() else {
        return;
    };
    // SAFETY: no arguments; the capture is the one of `press`.
    unsafe { ReleaseCapture() };
    if press.dragging {
        for (window, corner) in press.windows.into_iter().flatten() {
            move_to(window, corner);
        }
    }
}

fn settle(press: Press, now: POINT) -> Release {
    if !press.dragging {
        return Release::Click;
    }
    let block = |r: RECT| Block {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    };
    let windows = press
        .windows
        .into_iter()
        .flatten()
        .map(|(window, _)| window);
    let blocks: Vec<_> = windows.clone().map(|w| block(rect_of(w))).collect();
    // On the screen the user dropped them on.
    let shifts = shifts_inside(&blocks, block(work_area(now)));
    for ((window, place), (dx, dy)) in windows.zip(blocks).zip(shifts) {
        if (dx, dy) != (0, 0) {
            move_to(window, (place.left + dx, place.top + dy));
        }
    }
    host::carried();
    Release::Dragged
}
