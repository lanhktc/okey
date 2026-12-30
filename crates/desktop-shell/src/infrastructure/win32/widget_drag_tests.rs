//! Moving shortcuts with the mouse, and items from other windows, with the whole host behind
//! them. Nothing appears on the screen; the mouse is not touched.

use super::*;

/// Tells the widget that the user starts dragging shortcut `index`.
pub(super) fn start_drag(widget: HWND, index: i32) {
    use windows_sys::Win32::UI::Controls::{LVN_BEGINDRAG, NMLISTVIEW};
    use windows_sys::Win32::UI::WindowsAndMessaging::WM_NOTIFY;
    let mut event = NMLISTVIEW::default();
    event.hdr.code = LVN_BEGINDRAG;
    event.iItem = index;
    let number = usize::try_from(GRID).unwrap();
    send(widget, WM_NOTIFY, number, (&raw const event) as isize);
}

/// Drops shortcut `index` with the mouse at `point`, held in its middle.
fn drop_at(widget: HWND, index: i32, point: POINT) {
    start_drag(widget, index);
    with_widget(|w| w.hold_in_the_middle());
    with_widget(|w| w.drag_ends(point));
    pump();
}

fn width_of(window: HWND) -> i32 {
    let mut rect = windows_sys::Win32::Foundation::RECT::default();
    // SAFETY: `rect` is valid for writes.
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect(window, &mut rect) };
    rect.right - rect.left
}

/// Whether no shortcut is on its way.
fn rests() -> bool {
    !with_widget(|w| w.board_parts()).unwrap().is_moving
}

fn center(index: usize) -> POINT {
    with_widget(|w| w.center_of(index)).flatten().unwrap()
}

/// Corners of the shortcuts, in the order of the grid.
fn corners(widget: HWND) -> Vec<(i32, i32)> {
    use windows_sys::Win32::UI::Controls::LVM_GETITEMPOSITION;
    let grid = item(widget, GRID);
    let count = usize::try_from(item_count(widget)).unwrap();
    let corner = |i| {
        let mut point = POINT::default();
        send(grid, LVM_GETITEMPOSITION, i, (&raw mut point) as isize);
        (point.x, point.y)
    };
    (0..count).map(corner).collect()
}

#[test]
fn a_shortcut_dragged_inside_the_grid_is_moved_and_never_lost() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{WM_CAPTURECHANGED, WM_LBUTTONUP};
    let r = running("OkeyHostTest30");
    let widget = open_widget(&r);
    drop_programs(&["a", "b", "c"]);
    // Something else takes the mouse: nothing moves.
    start_drag(widget, 0);
    send(widget, WM_CAPTURECHANGED, 0, 0);
    send(widget, WM_LBUTTONUP, 0, 0);
    pump();
    assert_eq!(grid_names(&r), ["a", "b", "c"]);
    // Released on the last place, then far outside, which cancels.
    drop_at(widget, 0, center(2));
    assert_eq!(
        grid_names(&r),
        ["b", "c", "a"],
        "saved before it has arrived"
    );
    let outside = POINT {
        x: -30_000,
        y: -30_000,
    };
    drop_at(widget, 0, outside);
    assert_eq!(grid_names(&r), ["b", "c", "a"]);
    wait_until(rests);
    test_api::finish();
}

#[test]
fn the_others_glide_aside_and_the_shortcut_lands_in_the_empty_place() {
    let r = running("OkeyHostTest40");
    let widget = open_widget(&r);
    drop_programs(&["a", "b", "c", "d"]);
    let places = corners(widget);
    let third = center(2);
    start_drag(widget, 0);
    with_widget(|w| w.hold_in_the_middle());
    assert_eq!(corners(widget), places, "picking it up moves nothing");
    with_widget(|w| w.drag_moves(third));
    let aside = [places[0], places[1], places[3]];
    assert_ne!(corners(widget)[1..], aside, "not at once: on the way");
    wait_until(|| corners(widget)[1..] == aside);
    assert!(!rests(), "still held");
    // Out of the board: back again.
    with_widget(|w| w.drag_moves(POINT { x: -9_000, y: 0 }));
    wait_until(|| corners(widget)[1..] == places[1..]);
    with_widget(|w| w.drag_ends(third));
    pump();
    assert_eq!(grid_names(&r), ["b", "c", "a", "d"]);
    wait_until(rests);
    assert_eq!(corners(widget), places, "every place taken again");
    let names = with_widget(|w| w.names_in_the_grid()).unwrap();
    assert_eq!(names, ["b", "c", "a", "d"]);
    test_api::finish();
}

#[test]
fn a_new_drag_or_a_key_does_not_wait_for_the_drag_before() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_RBUTTONDOWN,
    };
    let r = running("OkeyHostTest46");
    let widget = open_widget(&r);
    drop_programs(&["a", "b", "c"]);
    let last = center(2);
    drop_at(widget, 0, last);
    assert!(!rests());
    // The grid still counts as before: its number 1 is "b".
    drop_at(widget, 1, last);
    wait_until(rests);
    assert_eq!(grid_names(&r), ["c", "a", "b"]);
    drop_at(widget, 0, last);
    key(item(widget, GRID), WM_KEYDOWN, 0x41);
    assert!(rests(), "the key means what the user sees next");
    // The mouse too: the grid finds the shortcut in the order that is shown.
    for button in [WM_LBUTTONDOWN, WM_RBUTTONDOWN, WM_LBUTTONDBLCLK] {
        drop_at(widget, 0, last);
        assert!(!rests());
        let press = MSG {
            hwnd: item(widget, GRID),
            message: button,
            ..MSG::default()
        };
        test_api::translate(&press);
        assert!(rests());
        let names = with_widget(|w| w.names_in_the_grid()).unwrap();
        assert_eq!(names, grid_names(&r));
    }
    test_api::finish();
}

#[test]
fn a_scrolled_board_stays_where_it_is_after_a_drop() {
    use windows_sys::Win32::UI::Controls::{LVM_GETORIGIN, LVM_SCROLL};
    let r = running("OkeyHostTest47");
    let widget = open_widget(&r);
    let names: Vec<_> = (0..40).map(|i| format!("p{i}")).collect();
    drop_programs(&names.iter().map(String::as_str).collect::<Vec<_>>());
    let grid = item(widget, GRID);
    let origin = || {
        let mut point = POINT::default();
        send(grid, LVM_GETORIGIN, 0, (&raw mut point) as isize);
        point.y
    };
    send(grid, LVM_SCROLL, 0, 130);
    let seen = origin();
    assert!(seen > 100, "scrolled: {seen}");
    // A row that is seen whole: the grid scrolls to one that is not.
    drop_at(widget, 15, center(17));
    wait_until(rests);
    assert_eq!(origin(), seen);
    assert_eq!(grid_names(&r)[15..18], ["p16", "p17", "p15"]);
    test_api::finish();
}

#[test]
fn a_menu_acts_on_its_own_shortcut_whatever_is_selected() {
    use crate::application::widget::ItemAction;
    let r = running("OkeyHostTest48");
    let widget = open_widget(&r);
    drop_programs(&["a", "b", "c"]);
    let mut first = None;
    test_api::with_app(|app| first = Some(app.widget_view().unwrap().shortcuts[0].id));
    drop_at(widget, 1, center(2));
    wait_until(rests);
    with_widget(|w| w.item_action(first.unwrap(), ItemAction::MoveAfter));
    pump();
    assert_eq!(grid_names(&r), ["c", "a", "b"], "b is the selected one");
    test_api::finish();
}

#[test]
fn esc_ends_the_drag_and_not_the_widget() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_DELETE, VK_ESCAPE};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL,
    };
    let r = running("OkeyHostTest41");
    let widget = open_widget(&r);
    drop_programs(&["a", "b", "c"]);
    let grid = item(widget, GRID);
    let places = corners(widget);
    start_drag(widget, 0);
    with_widget(|w| w.hold_in_the_middle());
    with_widget(|w| w.drag_moves(center_of(w, 2)));
    key(grid, WM_KEYDOWN, VK_DELETE);
    assert_eq!(grid_names(&r).len(), 3, "keys wait until the drag is over");
    let wheel = MSG {
        hwnd: grid,
        message: WM_MOUSEWHEEL,
        ..MSG::default()
    };
    assert!(
        test_api::translate(&wheel),
        "the places stay where they are"
    );
    key(grid, WM_KEYDOWN, VK_ESCAPE);
    assert_eq!(test_api::widget_window(), Some(widget), "still open");
    // The button is still down: moving and releasing it means nothing any more.
    send(widget, WM_MOUSEMOVE, 0, 0);
    send(widget, WM_LBUTTONUP, 0, 0);
    pump();
    assert_eq!(grid_names(&r), ["a", "b", "c"]);
    wait_until(rests);
    assert_eq!(corners(widget), places);
    // The next Esc collapses the widget as always.
    key(grid, WM_KEYDOWN, VK_ESCAPE);
    assert_eq!(test_api::widget_window(), None);
    test_api::finish();
}

fn center_of(widget: &WidgetWindow, index: usize) -> POINT {
    widget.center_of(index).unwrap()
}

#[test]
fn shortcuts_that_come_or_go_during_a_drag_are_not_lost() {
    let r = running("OkeyHostTest42");
    let widget = open_widget(&r);
    drop_programs(&["a", "b"]);
    let mut first = None;
    test_api::with_app(|app| first = Some(app.widget_view().unwrap().shortcuts[0].id));
    start_drag(widget, 1);
    drop_programs(&["c"]);
    assert!(!rests(), "another shortcut appeared: goes on");
    assert_eq!(item_count(widget), 2, "and is shown afterwards");
    with_widget(WidgetWindow::cancel_drag);
    wait_until(rests);
    assert_eq!(item_count(widget), 3);
    pump();
    assert_eq!(with_widget(|w| w.pictures_missing()), Some(false));
    start_drag(widget, 0);
    // The question about deleting is answered yes in tests.
    test_api::with_app(|app| app.widget_used(WidgetInput::Delete(first.unwrap())));
    pump();
    assert_eq!(grid_names(&r), ["b", "c"]);
    assert!(rests());
    test_api::finish();
}

#[test]
fn an_item_from_another_window_lights_the_board_up() {
    use crate::infrastructure::win32::paint::Colors;
    use crate::infrastructure::win32::test_picture::{area_in, picture_of, use_current_controls};
    use_current_controls();
    let r = running("OkeyHostTest43");
    let widget = open_widget(&r);
    let parts = || with_widget(|w| w.board_parts()).unwrap();
    assert!(width_of(parts().hint) > 0, "an empty board explains itself");
    assert!(
        width_of(parts().new_place) > 0,
        "and there is a place to click"
    );
    drop_programs(&["a"]);
    assert_eq!(width_of(parts().hint), 0);
    let picture = |on| {
        with_widget(|w| w.item_over(on));
        picture_of(widget)
    };
    let (rest, over) = (picture(false), picture(true));
    let place = area_in(widget, parts().new_place);
    let accent = Colors::now().accent;
    assert!(over.share(place, accent) > rest.share(place, accent));
    test_api::finish();
}

#[test]
fn the_place_with_the_plus_follows_the_last_shortcut_and_asks_for_more() {
    use crate::infrastructure::win32::test_picture::{area_in, picture_of, use_current_controls};
    use windows_sys::Win32::UI::WindowsAndMessaging::WM_VSCROLL;
    use_current_controls();
    let r = running("OkeyHostTest51");
    let widget = open_widget(&r);
    let place = || {
        let place = with_widget(|w| w.board_parts()).unwrap().new_place;
        area_in(widget, place)
    };
    let first = place();
    picture_of(widget).keep("widget-18-cong-trong");
    let hint = with_widget(|w| w.board_parts()).unwrap().hint;
    let hint = area_in(widget, hint);
    assert!(first.right <= hint.left || first.bottom <= hint.top);
    drop_programs(&["a", "b"]);
    let third = place();
    assert!(third.left > first.right && (third.top - first.top).abs() < 6);
    assert_eq!(third.right - third.left, first.right - first.left);
    picture_of(widget).keep("widget-19-cong");
    // In tests no dialog opens, and OKey says so.
    let message = || with_widget(|w| w.message_shown()).unwrap();
    assert!(!message().contains("hộp chọn"));
    click(widget, ADD);
    assert!(message().contains("hộp chọn"), "{}", message());
    // More than a row, and more than the widget shows at once.
    let names: Vec<_> = (0..7).map(|i| format!("c{i}")).collect();
    drop_programs(&names.iter().map(String::as_str).collect::<Vec<_>>());
    let next_row = place();
    assert!(next_row.top > third.top);
    picture_of(widget).keep("widget-20-cong-hang-hai");
    let names: Vec<_> = (0..30).map(|i| format!("d{i}")).collect();
    drop_programs(&names.iter().map(String::as_str).collect::<Vec<_>>());
    let hidden = place();
    assert!(hidden.right == hidden.left, "below what is shown");
    assert!(!is_enabled(item(widget, ADD)), "nor for the Tab key");
    // Scrolled to the end it is there.
    let grid = item(widget, GRID);
    // SB_BOTTOM, as the End of the scroll bar.
    send(grid, WM_VSCROLL, 7, 0);
    pump();
    let last = place();
    let around = area_in(widget, grid);
    assert!(last.right > last.left && last.bottom <= around.bottom && last.top >= around.top);
    // While a page is open it is out of the way, scrolled or not.
    click(widget, DATES);
    assert!(!is_enabled(item(widget, ADD)));
    send(grid, WM_VSCROLL, 7, 0);
    assert!(!is_enabled(item(widget, ADD)));
    click(widget, DATES);
    send(grid, WM_VSCROLL, 7, 0);
    assert!(is_enabled(item(widget, ADD)));
    test_api::finish();
}

/// The widget with the controls of the real program, as Windows paints it.
#[test]
fn the_widget_shows_what_is_chosen_and_nothing_jumps_when_a_shortcut_is_picked_up() {
    use crate::infrastructure::win32::paint::{Colors, is_high_contrast};
    use crate::infrastructure::win32::test_picture::{area_in, picture_of, use_current_controls};
    use windows_sys::Win32::UI::WindowsAndMessaging::{SW_HIDE, ShowWindow};
    use_current_controls();
    let r = running("OkeyHostTest44");
    let widget = open_widget(&r);
    let colors = Colors::now();
    if is_high_contrast() {
        test_api::finish();
        return;
    }
    let picture = picture_of(widget);
    picture.keep("widget-1-trong");
    let share = |id| picture.share(area_in(widget, item(widget, id)), colors.accent);
    assert!(share(TELEX) > 50, "chosen");
    assert!(share(ENGLISH) < 20 && share(VNI) < 20, "not chosen");
    // What OKey is for comes first and is larger than everything else in the widget.
    let area = |id| area_in(widget, item(widget, id));
    let height = |r: RECT| r.bottom - r.top;
    for id in [TELEX, VNI, ENGLISH] {
        assert!(area(id).bottom <= area(DATES).top, "above the dates");
        assert!(height(area(id)) > height(area(SETTINGS)));
    }
    // Each way to type is a block of its own: white unless chosen, with the ground between.
    let [telex, vni, english] = [TELEX, VNI, ENGLISH].map(area);
    let middle = (telex.top + telex.bottom) / 2;
    for (a, b) in [(telex, vni), (vni, english)] {
        assert_eq!(picture.at((a.right + b.left) / 2, middle), colors.face);
    }
    for block in [vni, english] {
        assert_eq!(picture.at(block.left + 12, middle), colors.paper);
    }
    // The card with the dates keeps its round corners behind the button on it.
    let button = area(DATES);
    assert_eq!(picture.at(button.left - 2, button.top + 4), colors.paper);
    assert_ne!(picture.at(409, 91), colors.paper, "a square corner");
    // The group is there for screen readers only.
    let group = with_widget(|w| w.group()).unwrap();
    // SAFETY: valid window of this thread.
    unsafe { ShowWindow(group, SW_HIDE) };
    assert!(picture == picture_of(widget));
    let folder = crate::infrastructure::win32::system::system_folder().unwrap();
    let files = [
        "notepad.exe",
        "cmd.exe",
        "charmap.exe",
        "drivers",
        "mmc.exe",
        "control.exe",
    ];
    let items = files.map(|n| RawItem::Path(folder.join(n).display().to_string()));
    crate::infrastructure::win32::host::dropped(items.to_vec());
    wait_until(|| grid_names(&r).len() == 6);
    pump();
    // The background was colored before, as after any drag from another window.
    with_widget(|w| w.item_over(true));
    with_widget(|w| w.item_over(false));
    let before = picture_of(widget);
    before.keep("widget-2-loi-tat");
    let to = center(3);
    start_drag(widget, 1);
    let ghost = with_widget(|w| w.board_parts()).unwrap().ghost.unwrap();
    // SAFETY: valid window.
    assert_eq!(unsafe { IsWindowVisible(ghost) }, 0, "hidden in tests");
    // The picture under the mouse starts exactly where the grid drew it.
    let lifted = picture_of(widget);
    let (pixels, side) = with_widget(|w| w.picture_in_the_grid(1)).unwrap().unwrap();
    let place = area_in(widget, ghost);
    let clear = pixels.iter().filter(|p| **p == 0).count();
    assert!(clear > 50, "no box around the picture: {clear}");
    assert_eq!(place.right - place.left, side);
    let part = |color: u32, shift: u32| (color >> shift) & 0xFF;
    for (i, pixel) in (0..).zip(&pixels) {
        let (x, y) = (place.left + i % side, place.top + i / side);
        let (seen, below) = (before.at(x, y), lifted.at(x, y));
        // Red, green, blue: in another order in a picture than in a color.
        for (in_pixel, in_color) in [(16, 0), (8, 8), (0, 16)] {
            let through = part(below, in_color) * (255 - part(*pixel, 24)) / 255;
            let mixed = part(*pixel, in_pixel) + through;
            assert!(mixed.abs_diff(part(seen, in_color)) < 12, "at {x}, {y}");
        }
    }
    with_widget(|w| w.hold_in_the_middle());
    with_widget(|w| w.drag_moves(to));
    let at = corners(widget);
    wait_until(|| corners(widget)[2] == at[1] && corners(widget)[3] == at[2]);
    picture_of(widget).keep("widget-3-da-dat-ra");
    with_widget(|w| w.drag_ends(to));
    wait_until(rests);
    let after = picture_of(widget);
    after.keep("widget-4-da-tha");
    // It is selected now, and its picture has the same colors as before.
    let grid = area_in(widget, item(widget, GRID));
    let moved = corners(widget)[3].0 - corners(widget)[1].0;
    let mut compared = 0;
    for (i, pixel) in (0..).zip(&pixels) {
        let (x, y) = (place.left + i % side, place.top + i / side);
        if part(*pixel, 24) == 255 {
            assert_eq!(before.at(x, y), after.at(x + moved, y), "at {x}, {y}");
            compared += 1;
        }
    }
    assert!(compared > 100 && moved > 0 && grid.right > place.right + moved);
    with_widget(|w| w.item_over(true));
    picture_of(widget).keep("widget-5-keo-tu-ngoai");
    test_api::finish();
}

/// Whether a window, or a control in it, waits to be drawn.
fn waits_to_be_drawn(window: HWND) -> bool {
    use windows_sys::Win32::Graphics::Gdi::GetUpdateRect;
    unsafe extern "system" fn add(child: HWND, list: isize) -> i32 {
        // SAFETY: `list` is the vector passed below.
        unsafe { (*(list as *mut Vec<HWND>)).push(child) };
        1
    }
    let mut all = vec![window];
    // SAFETY: the vector outlives the calls; without a rectangle only the answer counts.
    unsafe {
        EnumChildWindows(window, Some(add), (&raw mut all) as isize);
        all.iter().any(|w| GetUpdateRect(*w, null_mut(), 0) != 0)
    }
}

/// The user saw the whole widget disappear and come back control by control after every drop.
#[test]
fn only_the_board_is_drawn_when_a_shortcut_has_arrived() {
    use crate::infrastructure::win32::test_picture::{
        on_the_screen, use_current_controls, while_shown,
    };
    use windows_sys::Win32::Graphics::Gdi::{
        InvalidateRect, RDW_ALLCHILDREN, RDW_ERASE, RDW_INVALIDATE, RDW_UPDATENOW, RedrawWindow,
    };
    use_current_controls();
    let r = running("OkeyHostTest52");
    let widget = open_widget(&r);
    drop_programs(&["a", "b", "c", "d"]);
    // Picked up while hidden: no picture appears at the mouse of the person at this computer.
    start_drag(widget, 0);
    with_widget(|w| w.hold_in_the_middle());
    while_shown(widget, || {
        pump();
        let held = on_the_screen(widget);
        with_widget(|w| w.drag_ends(w.center_of(2).unwrap()));
        pump();
        assert!(!rests(), "on its way");
        let button = item(widget, SETTINGS);
        // SAFETY: valid control; all of it is drawn again.
        unsafe { InvalidateRect(button, std::ptr::null(), 1) };
        with_widget(WidgetWindow::finish_moving);
        assert!(rests());
        assert!(!waits_to_be_drawn(widget), "nothing is drawn once more");
        let seen = on_the_screen(widget);
        seen.keep("widget-21-vua-tha");
        assert!(seen != held, "the shortcut is in its place");
        let everything = RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_UPDATENOW;
        // SAFETY: valid window of this thread.
        unsafe { RedrawWindow(widget, std::ptr::null(), null_mut(), everything) };
        assert!(seen == on_the_screen(widget), "and nothing old is left");
    });
    assert_eq!(grid_names(&r).len(), 4);
    test_api::finish();
}
