//! Clicks on the shortcuts, on the way they really take: through the message loop of OKey into
//! the grid of Windows. Nothing appears on the screen and nothing is opened.

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::UI::Controls::{
    LVM_EDITLABELW, LVM_GETEDITCONTROL, LVM_GETITEMRECT, LVN_ITEMACTIVATE, NMITEMACTIVATE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    PostMessageW, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_NOTIFY,
};

use super::*;
use crate::application::widget::ItemAction;
use crate::domain::launcher::ShortcutId;
use crate::infrastructure::win32::host::OPENED;

/// What was opened since the last time.
fn opened() -> Vec<ShortcutId> {
    OPENED.with_borrow_mut(std::mem::take)
}

fn ids(r: &Running) -> Vec<ShortcutId> {
    let saved = r.saved.borrow();
    saved.launcher.shortcuts().iter().map(|s| s.id).collect()
}

/// The middle of the picture of a shortcut.
fn on_shortcut(grid: HWND, index: usize) -> (i32, i32) {
    let mut rect = RECT::default();
    send(grid, LVM_GETITEMRECT, index, (&raw mut rect) as isize);
    ((rect.left + rect.right) / 2, rect.top + 20)
}

/// The mouse button goes down (`kind`) and up again at a point of the grid.
fn press(grid: HWND, kind: u32, (x, y): (i32, i32)) {
    let place = isize::try_from(x | y << 16).unwrap();
    // The grid waits for the button to come up while it handles the first message.
    // SAFETY: plain values; window of this thread.
    unsafe { PostMessageW(grid, WM_LBUTTONUP, 0, place) };
    let down = MSG {
        hwnd: grid,
        message: kind,
        wParam: 1,
        lParam: place,
        ..MSG::default()
    };
    if !test_api::translate(&down) {
        // SAFETY: message built above.
        unsafe { DispatchMessageW(&down) };
    }
    pump();
}

#[test]
fn one_click_opens_the_shortcut_under_the_mouse_and_a_double_click_opens_it_once() {
    let r = running("OkeyClickTest1");
    let grid = item(open_widget(&r), GRID);
    drop_programs(&["a", "b", "c"]);
    opened();
    let ids = ids(&r);
    for index in [1, 0, 2] {
        press(grid, WM_LBUTTONDOWN, on_shortcut(grid, index));
        assert_eq!(opened(), [ids[index]], "the first click counts");
    }
    // Again, too slowly for a double click.
    press(grid, WM_LBUTTONDOWN, on_shortcut(grid, 2));
    assert_eq!(opened(), [ids[2]]);
    // A habit from Explorer.
    press(grid, WM_LBUTTONDOWN, on_shortcut(grid, 0));
    press(grid, WM_LBUTTONDBLCLK, on_shortcut(grid, 0));
    assert_eq!(opened(), [ids[0]], "not twice");
    press(grid, WM_LBUTTONDOWN, (390, 200));
    assert_eq!(opened(), [], "nothing is there");
    test_api::finish();
}

#[test]
fn a_screen_reader_can_still_open_a_shortcut() {
    let r = running("OkeyClickTest2");
    let widget = open_widget(&r);
    drop_programs(&["a", "b"]);
    opened();
    // What the grid sends for the default action of an entry.
    let mut event = NMITEMACTIVATE::default();
    event.hdr.code = LVN_ITEMACTIVATE;
    event.iItem = 1;
    let number = usize::try_from(GRID).unwrap();
    send(widget, WM_NOTIFY, number, (&raw const event) as isize);
    pump();
    assert_eq!(opened(), [ids(&r)[1]]);
    test_api::finish();
}

#[test]
fn a_name_is_edited_only_when_the_user_asks_for_it() {
    let r = running("OkeyClickTest3");
    let widget = open_widget(&r);
    let grid = item(widget, GRID);
    drop_programs(&["a", "b"]);
    // What the grid does by itself some time after a second, slow click.
    for _ in 0..5 {
        set_focus(grid);
        let edit = send(grid, LVM_EDITLABELW, 0, 0) as HWND;
        assert!(edit.is_null(), "a click opens");
    }
    let id = ids(&r)[0];
    let is_editing = || send(grid, LVM_GETEDITCONTROL, 0, 0) != 0;
    let ask = || {
        set_focus(grid);
        with_widget(|w| w.item_action(id, ItemAction::Rename));
    };
    repeat_until(ask, is_editing);
    test_api::finish();
}

#[test]
fn a_click_that_ends_typing_a_name_opens_nothing() {
    let r = running("OkeyClickTest4");
    let grid = item(open_widget(&r), GRID);
    drop_programs(&["a", "b"]);
    opened();
    with_widget(|w| w.press_on_grid(true));
    press_without_loop(grid, on_shortcut(grid, 1));
    assert_eq!(opened(), [], "it only leaves the box");
    press(grid, WM_LBUTTONDOWN, on_shortcut(grid, 1));
    assert_eq!(opened(), [ids(&r)[1]], "the next one counts");
    test_api::finish();
}

/// A click whose way through the message loop was already taken.
fn press_without_loop(grid: HWND, (x, y): (i32, i32)) {
    let place = isize::try_from(x | y << 16).unwrap();
    // SAFETY: plain values; window of this thread.
    unsafe { PostMessageW(grid, WM_LBUTTONUP, 0, place) };
    send(grid, WM_LBUTTONDOWN, 1, place);
    pump();
}
