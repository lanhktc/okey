//! The floating button and the widget with the whole host behind them. Nothing appears on the
//! screen and nothing is opened.

use windows_sys::Win32::Foundation::{POINT, RECT};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowRect, WM_TIMER};

use super::*;
use crate::application::launching::OpenFailure;
use crate::application::menu::MenuCommand;
use crate::domain::language::UiLanguage;
use crate::infrastructure::win32::host::with_widget;
use crate::infrastructure::win32::widget_clock::TIMER_CLOCK;
use crate::infrastructure::win32::widget_window::{WidgetWindow, next_input};

const ENGLISH: i32 = 12;
const TELEX: i32 = 13;
const VNI: i32 = 14;
const GRID: i32 = 15;
const SETTINGS: i32 = 17;
const TEXT_TOOLS: i32 = 18;
const DATES: i32 = 19;
const HOME: i32 = 20;
const ADD: i32 = 21;

fn open_widget(r: &Running) -> HWND {
    send(
        r.window,
        crate::infrastructure::win32::host::WM_OKEY_SHOW,
        0,
        0,
    );
    let widget = test_api::widget_window().expect("widget open");
    // SAFETY: valid window.
    assert_eq!(unsafe { IsWindowVisible(widget) }, 0, "hidden in tests");
    widget
}

/// Repeats a step that needs the keyboard focus until it worked: another program coming to
/// the front can interrupt it at any moment.
#[track_caller]
fn repeat_until(mut step: impl FnMut(), done: impl Fn() -> bool) {
    for _ in 0..20 {
        step();
        if done() {
            return;
        }
    }
    panic!("the step never worked");
}

fn drop_programs(names: &[&str]) {
    let items = names
        .iter()
        .map(|n| DroppedItem::Path {
            path: format!(r"C:\okey-test\{n}.exe"),
            is_folder: false,
            icon: None,
        })
        .collect();
    test_api::with_app(|app| app.items_dropped(items));
    pump();
}

fn grid_names(r: &Running) -> Vec<String> {
    let saved = r.saved.borrow();
    let shortcuts = saved.launcher.shortcuts();
    shortcuts
        .iter()
        .map(|s| s.label.as_str().to_owned())
        .collect()
}

/// A key as the message loop sees it.
fn key(target: HWND, message: u32, vk: u16) {
    let message = MSG {
        hwnd: target,
        message,
        wParam: usize::from(vk),
        ..MSG::default()
    };
    if !test_api::translate(&message) {
        // SAFETY: message built above. As in the real loop, a key becomes a character.
        unsafe {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    pump();
}

/// Whether the widget waits for the next minute; it no longer does afterwards.
fn stop_clock(widget: HWND) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::KillTimer;
    // SAFETY: plain values.
    unsafe { KillTimer(widget, TIMER_CLOCK) != 0 }
}

/// Asserts that the first line of the widget says what time it is now.
#[track_caller]
#[allow(clippy::disallowed_methods, reason = "waits for a timer")]
fn assert_time_is_right(language: UiLanguage) {
    use crate::application::clock::clock_line;
    use crate::infrastructure::win32::system::local_time;
    let is_right = || {
        let told = with_widget(|w| w.time_told()).unwrap();
        // A minute may begin in between.
        let before = told == clock_line(&local_time(), language);
        before || told == clock_line(&local_time(), language)
    };
    if !is_right() {
        // The minute began a moment ago: the widget looks at the clock 30 ms later.
        for _ in 0..20 {
            std::thread::sleep(std::time::Duration::from_millis(10));
            pump();
        }
    }
    let told = with_widget(|w| w.time_told()).unwrap();
    assert!(is_right(), "{told:?}");
}

#[test]
fn the_time_is_told_again_every_minute_and_when_the_clock_jumps() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        PBT_APMRESUMEAUTOMATIC, WM_POWERBROADCAST, WM_TIMECHANGE,
    };
    let r = running("OkeyClockTest1");
    let widget = open_widget(&r);
    assert_time_is_right(UiLanguage::Vietnamese);
    let resumed = PBT_APMRESUMEAUTOMATIC as usize;
    for (message, wparam) in [
        (WM_TIMER, TIMER_CLOCK),
        (WM_TIMECHANGE, 0),
        (WM_POWERBROADCAST, resumed),
    ] {
        assert!(stop_clock(widget), "waits for the next minute");
        with_widget(|w| w.pretend_time("old"));
        send(widget, message, wparam, 0);
        pump();
        assert_time_is_right(UiLanguage::Vietnamese);
    }
    assert!(stop_clock(widget));
    // In the middle of something else: soon after.
    test_api::with_app(|_| {
        send(widget, WM_TIMER, TIMER_CLOCK, 0);
    });
    assert!(stop_clock(widget));
    // Going to sleep is no reason to look at the clock.
    send(widget, WM_POWERBROADCAST, 0, 0);
    pump();
    assert!(!stop_clock(widget));
    test_api::with_app(|app| app.widget_used(WidgetInput::Collapse));
    assert!(test_api::widget_window().is_none(), "and its timer with it");
    test_api::finish();
}

#[test]
fn switched_off_nothing_waits_for_a_minute_and_the_shortcuts_get_the_room() {
    use crate::application::settings_form::{FieldId, FieldInput};
    let r = running("OkeyClockTest2");
    let widget = open_widget(&r);
    let grid_top = || {
        let mut rect = RECT::default();
        // SAFETY: `rect` is valid for writes; valid window.
        unsafe { GetWindowRect(item(widget, GRID), &mut rect) };
        rect.top
    };
    let with_clock = grid_top();
    let switch = |on| {
        test_api::with_app(|app| {
            app.open_settings();
            app.page_selected(4);
            app.field_used(FieldId::WidgetClock, FieldInput::Toggled(on));
        });
    };
    switch(false);
    assert!(!stop_clock(widget));
    assert_eq!(with_widget(|w| w.time_told()).unwrap(), "");
    assert!(grid_top() < with_clock);
    // A minute that was already on its way starts nothing again.
    send(widget, WM_TIMER, TIMER_CLOCK, 0);
    pump();
    assert!(!stop_clock(widget));
    switch(true);
    assert_time_is_right(UiLanguage::Vietnamese);
    assert!(stop_clock(widget));
    assert_eq!(grid_top(), with_clock);
    test_api::finish();
}

fn item_count(widget: HWND) -> isize {
    use windows_sys::Win32::UI::Controls::LVM_GETITEMCOUNT;
    send(item(widget, GRID), LVM_GETITEMCOUNT, 0, 0)
}

#[test]
fn the_button_opens_and_collapses_the_widget_and_never_takes_the_keyboard() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP,
    };
    let r = running("OkeyHostTest20");
    let button = test_api::button_window();
    assert_eq!(text_of(button), "OKey — Tiếng Việt · Telex · Unicode");
    let press = |down| {
        // No move in between: it would read where the user has the real mouse pointer.
        send(button, down, 1, 0);
        send(button, WM_LBUTTONUP, 0, 0);
        pump();
        assert_ne!(focus(), button);
    };
    press(WM_LBUTTONDOWN);
    assert!(test_api::widget_window().is_some());
    press(WM_LBUTTONDOWN);
    assert!(test_api::widget_window().is_none());
    // A double click is not even reported by this kind of window; forged, it is one click.
    press(WM_LBUTTONDBLCLK);
    assert!(test_api::widget_window().is_some());
    press(WM_LBUTTONDOWN);
    // What a screen reader sends to press it.
    send(button, BM_CLICK, 0, 0);
    pump();
    assert!(test_api::widget_window().is_some());
    assert_ne!(focus(), button);
    test_api::with_app(|app| app.widget_used(WidgetInput::Collapse));
    // A release without a press (the press belonged to something else) does nothing.
    send(button, WM_LBUTTONUP, 0, 0);
    pump();
    assert!(test_api::widget_window().is_none());
    assert_eq!(r.saved.borrow().settings.floating.position, None);
    test_api::finish();
}

#[test]
fn mode_method_and_settings_are_reached_from_the_widget() {
    let r = running("OkeyHostTest21");
    let widget = open_widget(&r);
    click(widget, ENGLISH);
    assert_eq!(test_api::glyph(), TrayGlyph::English);
    click(widget, VNI);
    assert_eq!(test_api::glyph(), TrayGlyph::Vietnamese, "one click");
    assert_eq!(
        r.saved.borrow().settings.input.typing.input_method,
        InputMethod::Vni
    );
    click(widget, TEXT_TOOLS);
    assert!(
        test_api::widget_window().is_some(),
        "another process, not started in tests"
    );
    test_api::with_app(|app| app.text_tools_opened(Ok(())));
    click(widget, SETTINGS);
    assert!(test_api::settings_window().is_some());
    test_api::finish();
}

#[test]
fn one_of_the_three_ways_to_type_is_always_chosen_and_nothing_else_changes() {
    use self::widget_page_tests::is_shown;
    use crate::infrastructure::win32::controls::is_checked;
    use crate::infrastructure::win32::test_picture::{area_in, picture_of, use_current_controls};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GWL_STYLE, GetWindowLongPtrW, WS_TABSTOP};
    use_current_controls();
    let r = running("OkeyHostTest49");
    let widget = open_widget(&r);
    let all = [TELEX, VNI, ENGLISH].map(|id| item(widget, id));
    let places = || {
        all.map(|c| {
            let a = area_in(widget, c);
            (a.left, a.top, a.right, a.bottom)
        })
    };
    let before = places();
    let is_only = |chosen: i32| {
        for (id, c) in [TELEX, VNI, ENGLISH].into_iter().zip(all) {
            assert!(is_shown(c) && is_enabled(c));
            assert_eq!(is_checked(c), id == chosen, "{id}, chosen {chosen}");
            // The keyboard coming to another one would choose it.
            // SAFETY: valid window of this thread.
            let style = unsafe { GetWindowLongPtrW(c, GWL_STYLE) };
            assert_eq!(style & WS_TABSTOP as isize != 0, id == chosen, "{id}");
        }
        assert_eq!(places(), before, "nothing moves under the mouse");
    };
    is_only(TELEX);
    click(widget, ENGLISH);
    is_only(ENGLISH);
    picture_of(widget).keep("widget-tieng-anh");
    click(widget, VNI);
    is_only(VNI);
    picture_of(widget).keep("widget-vni");
    // As the shortcut key and the tray menu do.
    let choose = |command| test_api::with_app(|app| app.menu_command(command));
    choose(MenuCommand::SetMode(InputMode::English));
    pump();
    is_only(ENGLISH);
    choose(MenuCommand::SetMode(InputMode::Vietnamese));
    pump();
    is_only(VNI);
    click(widget, TELEX);
    is_only(TELEX);
    test_api::finish();
}

#[test]
fn drops_are_accepted_as_long_as_the_widget_is_open_whatever_window_is_in_front() {
    use windows_sys::Win32::UI::WindowsAndMessaging::WM_ACTIVATE;
    let r = running("OkeyHostTest22");
    let widget = open_widget(&r);
    assert!(!test_api::accepts_drops(), "the widget appears first");
    pump();
    assert!(test_api::accepts_drops());
    // Another window gets the keyboard, as when the user looks for a file.
    send(widget, WM_ACTIVATE, 0, 0);
    pump();
    assert_eq!(test_api::widget_window(), Some(widget));
    assert!(test_api::accepts_drops());
    test_api::with_app(|app| app.widget_used(WidgetInput::Collapse));
    assert_eq!(test_api::widget_window(), None);
    // SAFETY: plain value.
    assert_eq!(unsafe { IsWindow(widget) }, 0);
    test_api::finish();
}

#[test]
fn shortcuts_are_moved_renamed_and_deleted_with_the_keyboard() {
    use windows_sys::Win32::UI::Controls::{LVM_GETEDITCONTROL, LVN_ENDLABELEDITW, NMLVDISPINFOW};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_DELETE, VK_F2, VK_RIGHT};
    use windows_sys::Win32::UI::WindowsAndMessaging::{WM_KEYDOWN, WM_NOTIFY, WM_SYSKEYDOWN};
    let r = running("OkeyHostTest23");
    let widget = open_widget(&r);
    drop_programs(&["a", "b", "c"]);
    assert_eq!(item_count(widget), 3);
    let grid = item(widget, GRID);
    let take_focus = || {
        // SAFETY: window of this thread.
        unsafe { SetActiveWindow(widget) };
        set_focus(null_mut());
        set_focus(widget); // selects the first one
        focus()
    };
    undisturbed(take_focus, grid);
    // Alt + right arrow: once, or not at all when the focus was just lost.
    let first = |name: &str| grid_names(&r).first().is_some_and(|n| n == name);
    repeat_until(
        || {
            take_focus();
            key(grid, WM_SYSKEYDOWN, VK_RIGHT);
        },
        || first("b"),
    );
    assert_eq!(grid_names(&r), ["b", "a", "c"]);
    let rename = || {
        take_focus();
        send(grid, WM_KEYDOWN, usize::from(VK_F2), 0);
        let edit = send(grid, LVM_GETEDITCONTROL, 0, 0) as HWND;
        if !edit.is_null() {
            assert_eq!(text_of(edit), "a", "the selected one, without its state");
            set_text(edit, "Ứng dụng A");
            // WHY: the grid cancels a rename by itself while its window is invisible, as here;
            // this is what it sends after Enter in a visible one.
            let mut text = wide("Ứng dụng A");
            let mut done = NMLVDISPINFOW::default();
            done.hdr.code = LVN_ENDLABELEDITW;
            done.item.iItem = 1;
            done.item.pszText = text.as_mut_ptr();
            let number = usize::try_from(GRID).unwrap();
            send(widget, WM_NOTIFY, number, (&raw const done) as isize);
            pump();
        }
    };
    repeat_until(rename, || grid_names(&r) == ["b", "Ứng dụng A", "c"]);
    send(grid, WM_KEYDOWN, usize::from(VK_DELETE), 0);
    pump(); // the question is answered yes in tests
    assert_eq!(grid_names(&r), ["b", "c"]);
    assert_eq!(item_count(widget), 2);
    test_api::finish();
}

/// Opens the widget and lets `close` make it go away, 50 times, and compares what the process
/// holds.
fn nothing_stays_behind(instance: &'static str, close: impl Fn(&Running, HWND)) {
    use windows_sys::Win32::System::Threading::GetProcessHandleCount;
    let counts = || {
        let mut handles = 0;
        // SAFETY: pseudo-handle of this process; `handles` is valid for writes.
        unsafe {
            let me = GetCurrentProcess();
            GetProcessHandleCount(me, &mut handles);
            (GetGuiResources(me, 0), GetGuiResources(me, 1), handles)
        }
    };
    let r = running(instance);
    open_widget(&r);
    drop_programs(&["a", "b", "c", "d", "e", "f", "g", "h"]);
    let cycle = || {
        let widget = open_widget(&r);
        pump();
        close(&r, widget);
        assert_eq!(test_api::widget_window(), None);
    };
    (0..5).for_each(|_| cycle());
    let before = counts();
    (0..50).for_each(|_| cycle());
    let after = counts();
    for (kind, before, after) in [
        ("GDI objects", before.0, after.0),
        ("windows and menus", before.1, after.1),
        ("handles", before.2, after.2),
    ] {
        assert!(after <= before + 2, "{kind}: {before} → {after}");
    }
    test_api::finish();
}

#[test]
fn opening_and_collapsing_the_widget_fifty_times_leaves_nothing_behind() {
    nothing_stays_behind("OkeyHostTest24", |_, widget| click(widget, CLOSE));
}

#[test]
fn collapsing_during_a_movement_fifty_times_leaves_nothing_behind() {
    nothing_stays_behind("OkeyHostTest37", |_, widget| {
        widget_drag_tests::start_drag(widget, 1);
        click(widget, CLOSE);
    });
}

#[test]
fn a_dropped_item_is_looked_at_on_another_thread_and_added() {
    let r = running("OkeyHostTest25");
    open_widget(&r);
    let file = crate::infrastructure::win32::system::system_folder()
        .unwrap()
        .join("notepad.exe");
    let items = vec![
        RawItem::Path(file.display().to_string()),
        RawItem::Address {
            url: "https://a.com".into(),
            title: Some("Trang a".into()),
        },
    ];
    crate::infrastructure::win32::host::dropped(items);
    wait_until(|| grid_names(&r) == ["notepad", "Trang a"]);
    // Web shortcuts have a picture of their own, the same for one site.
    let more = [
        "https://a.com/2",
        "https://b.org",
        "https://docs.example.net",
    ];
    let more = more.map(|url| RawItem::Address {
        url: url.to_owned(),
        title: None,
    });
    crate::infrastructure::win32::host::dropped(more.to_vec());
    wait_until(|| grid_names(&r).len() == 5);
    wait_until(|| !with_widget(|w| w.pictures_missing()).unwrap());
    let picture = |i| with_widget(|w| w.picture_in_the_grid(i)).unwrap().unwrap();
    assert!(picture(1) == picture(2) && picture(1) != picture(3));
    assert!(picture(0) != picture(1) && picture(3) != picture(4));
    crate::infrastructure::win32::test_picture::picture_of(open_widget(&r)).keep("widget-17-web");
    // Then its target is checked, again on another thread.
    wait_until(|| {
        let mut health = None;
        test_api::with_app(|app| {
            health = app.widget_view().and_then(|v| v.shortcuts.first()?.health);
        });
        health == Some(ShortcutHealth::Ok)
    });
    test_api::finish();
}

/// Handles messages until `done`; long enough for a computer that is busy with other tests.
#[allow(clippy::disallowed_methods, reason = "test waits for another thread")]
fn wait_until(mut done: impl FnMut() -> bool) {
    for _ in 0..2_000 {
        pump();
        if done() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("not done in time");
}

#[test]
fn a_full_screen_application_hides_the_button_until_it_leaves() {
    let r = running("OkeyHostTest26");
    let visible = || {
        let mut visible = false;
        test_api::with_app(|app| visible = app.button_view().visible);
        visible
    };
    // WM_APP + 7 is what the taskbar sends; 2 is ABN_FULLSCREENAPP, 1 another report.
    let report = |what, value| send(r.window, 0x8000 + 7, what, value);
    report(2, 1);
    assert!(!visible());
    report(1, 0);
    assert!(!visible(), "about something else");
    report(2, 0);
    assert!(visible());
    test_api::finish();
}

/// Sends the widget a notification as the grid does: from this thread, on its stack.
fn notify_as_grid(widget: HWND, code: u32, index: i32) {
    use windows_sys::Win32::UI::Controls::NMLVDISPINFOW;
    use windows_sys::Win32::UI::WindowsAndMessaging::WM_NOTIFY;
    // The item number of every notification used here is read from its own structure; this one
    // is large enough for all of them.
    let mut event = NMLVDISPINFOW::default();
    event.hdr.code = code;
    event.item.iItem = index;
    let number = usize::try_from(GRID).unwrap();
    send(widget, WM_NOTIFY, number, (&raw const event) as isize);
    pump();
}

#[test]
fn a_shortcut_opens_only_when_the_grid_reports_a_double_click_or_enter() {
    use windows_sys::Win32::UI::Controls::LVN_ITEMACTIVATE;
    let r = running("OkeyHostTest31");
    let widget = open_widget(&r);
    drop_programs(&["a", "b"]);
    let opened = || {
        let mut list = Vec::new();
        test_api::with_app(|app| {
            let view = app.widget_view().unwrap();
            let ok = |s: &&crate::application::widget::ShortcutView| {
                s.health == Some(ShortcutHealth::Ok)
            };
            list = view
                .shortcuts
                .iter()
                .filter(ok)
                .map(|s| s.label.clone())
                .collect();
        });
        list
    };
    wait_until(|| {
        // First the check on another thread: these programs do not exist.
        let mut checked = false;
        test_api::with_app(|app| {
            let view = app.widget_view().unwrap();
            checked = view.shortcuts.iter().all(|s| s.health.is_some());
        });
        checked
    });
    assert!(opened().is_empty());
    // Tests pretend that opening worked, which marks the shortcut as fine.
    notify_activation(widget, LVN_ITEMACTIVATE, 1);
    assert_eq!(opened(), ["b"]);
    notify_activation(widget, LVN_ITEMACTIVATE, -1);
    assert_eq!(opened(), ["b"], "a double click beside the shortcuts");
    test_api::finish();
}

fn notify_activation(widget: HWND, code: u32, index: i32) {
    use windows_sys::Win32::UI::Controls::NMITEMACTIVATE;
    use windows_sys::Win32::UI::WindowsAndMessaging::WM_NOTIFY;
    let mut event = NMITEMACTIVATE::default();
    event.hdr.code = code;
    event.iItem = index;
    let on_stack = (event, [0_u64; 32]);
    let number = usize::try_from(GRID).unwrap();
    send(widget, WM_NOTIFY, number, (&raw const on_stack.0) as isize);
    pump();
}

#[test]
fn every_entry_of_the_menu_of_a_shortcut_works() {
    use crate::application::widget::ItemAction;
    use windows_sys::Win32::UI::Controls::{LVN_BEGINLABELEDITW, LVN_ENDLABELEDITW};
    use windows_sys::Win32::UI::WindowsAndMessaging::WM_CONTEXTMENU;
    let r = running("OkeyHostTest32");
    let widget = open_widget(&r);
    let grid = item(widget, GRID);
    assert!(
        with_widget(|w| w.item_menu(grid)).unwrap().is_none(),
        "empty"
    );
    drop_programs(&["a", "b", "c"]);
    set_focus(widget);
    set_focus(grid);
    send(
        widget,
        windows_sys::Win32::UI::WindowsAndMessaging::WM_SETFOCUS,
        0,
        0,
    );
    let menu = with_widget(|w| w.item_menu(grid)).unwrap().unwrap();
    let id = menu.id;
    assert_eq!(menu.entries.len(), 5);
    let button = item(widget, SETTINGS);
    let elsewhere = with_widget(|w| w.item_menu(button)).unwrap();
    assert!(elsewhere.is_none(), "only on the shortcuts");
    let choose = |action| {
        with_widget(|w| w.item_action(id, action));
        pump();
    };
    choose(ItemAction::MoveAfter);
    assert_eq!(grid_names(&r), ["b", "a", "c"]);
    choose(ItemAction::MoveBefore);
    choose(ItemAction::MoveBefore);
    assert_eq!(grid_names(&r), ["a", "b", "c"], "the first one stays first");
    choose(ItemAction::Open);
    choose(ItemAction::Rename);
    choose(ItemAction::Delete);
    assert_eq!(grid_names(&r), ["b", "c"]);
    let next = with_widget(|w| w.item_menu(grid)).unwrap();
    assert!(next.is_some_and(|m| m.id != id), "the next one is selected");
    // Reports without a rename in progress, and the menu itself, which tests never show.
    notify_as_grid(widget, LVN_BEGINLABELEDITW, 0);
    notify_as_grid(widget, LVN_ENDLABELEDITW, 0);
    send(widget, WM_CONTEXTMENU, 0, -1);
    send(widget, WM_CONTEXTMENU, 0, 0x0010_0010);
    assert_eq!(grid_names(&r), ["b", "c"]);
    test_api::finish();
}

#[test]
fn an_open_widget_follows_the_language_and_closes_on_request() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        WM_ACTIVATE, WM_CLOSE, WM_DPICHANGED, WM_KEYDOWN,
    };
    let r = running("OkeyHostTest33");
    let widget = open_widget(&r);
    assert_eq!(text_of(item(widget, CLOSE)), "Thu gọ&n");
    test_api::with_app(|app| {
        app.open_settings();
        app.page_selected(2);
        app.field_used(
            crate::application::settings_form::FieldId::Language,
            crate::application::settings_form::FieldInput::Selected(1),
        );
    });
    assert_eq!(text_of(item(widget, CLOSE)), "&Collapse");
    assert_eq!(text_of(item(widget, SETTINGS)), "&Settings…");
    // Same scale: nothing changes. Unknown keys are left to Windows.
    send(widget, WM_DPICHANGED, usize::MAX, 0x1234);
    key(item(widget, GRID), WM_KEYDOWN, 0x41);
    send(widget, WM_ACTIVATE, 0, 0);
    pump();
    assert_eq!(test_api::widget_window(), Some(widget), "stays open");
    send(widget, WM_CLOSE, 0, 0);
    pump();
    assert_eq!(test_api::widget_window(), None);
    test_api::finish();
}

#[test]
fn pictures_of_real_files_are_loaded_a_few_at_a_time() {
    let r = running("OkeyHostTest34");
    open_widget(&r);
    let folder = crate::infrastructure::win32::system::system_folder().unwrap();
    let mut items: Vec<_> = ["notepad.exe", "cmd.exe", "shell32.dll", "drivers"]
        .iter()
        .map(|n| RawItem::Path(folder.join(n).display().to_string()))
        .collect();
    items.extend((0..8).map(|i| RawItem::Address {
        url: format!("https://a.com/{i}"),
        title: None,
    }));
    crate::infrastructure::win32::host::dropped(items);
    wait_until(|| grid_names(&r).len() == 12);
    pump();
    let more = crate::infrastructure::win32::host::with_widget(|w| {
        w.load_pictures();
        w.pictures_missing()
    });
    assert_eq!(more, Some(false));
    test_api::finish();
}

#[test]
fn holding_enter_opens_a_shortcut_once() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_RETURN;
    use windows_sys::Win32::UI::WindowsAndMessaging::WM_KEYDOWN;
    let r = running("OkeyHostTest35");
    let widget = open_widget(&r);
    drop_programs(&["a"]);
    let grid = item(widget, GRID);
    let press = |repeated: bool| {
        let message = MSG {
            hwnd: grid,
            message: WM_KEYDOWN,
            wParam: usize::from(VK_RETURN),
            lParam: isize::from(repeated) << 30,
            ..MSG::default()
        };
        set_focus(grid);
        focus() == grid && test_api::translate(&message)
    };
    repeat_until(|| {}, || press(true));
    assert!(next_input().is_none(), "a held key is used up silently");
    repeat_until(|| {}, || press(false));
    assert!(matches!(next_input(), Some(WidgetInput::Open(_))));
    assert!(next_input().is_none());
    pump();
    test_api::finish();
}

#[test]
fn the_version_is_a_button_that_asks_for_the_page_on_github() {
    let r = running("OkeyHostTest38");
    let widget = open_widget(&r);
    let version = item(widget, HOME);
    let texts = text_of(version);
    let texts: Vec<_> = texts.lines().collect();
    assert_eq!(texts, ["v0.1.0", "Trang GitHub của OKey"]);
    // In a test the browser is not started, and the page counts as opened.
    test_api::with_app(|app| app.home_page_opened(Err(OpenFailure::Denied)));
    let message = || with_widget(|w| w.message_shown()).unwrap();
    assert!(message().contains("GitHub"));
    click(widget, HOME);
    assert_eq!(message(), "", "a new attempt");
    test_api::finish();
}

#[test]
fn the_hint_of_an_empty_board_is_not_painted_over_by_the_grid() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GWL_STYLE, GetWindowLongPtrW, WS_CLIPSIBLINGS,
    };
    let r = running("OkeyHostTest36");
    let widget = open_widget(&r);
    // SAFETY: valid window.
    let style = unsafe { GetWindowLongPtrW(item(widget, GRID), GWL_STYLE) };
    assert_ne!(style & isize::try_from(WS_CLIPSIBLINGS).unwrap(), 0);
    test_api::finish();
}

/// What Windows sends when the user presses Ctrl+Alt+H.
fn press_hotkey(r: &Running) {
    use windows_sys::Win32::UI::WindowsAndMessaging::WM_HOTKEY;
    send(r.window, WM_HOTKEY, 1, 0);
    pump();
}

#[test]
fn the_hotkey_destroys_the_widget_and_brings_back_what_was_open() {
    let r = running("OkeyHostTest53");
    let button_shows = || {
        let mut shows = false;
        test_api::with_app(|app| shows = app.button_view().visible);
        shows
    };
    let widget = open_widget(&r);
    drop_programs(&["a", "b"]);
    click(widget, DATES);
    let page = with_widget(|w| w.page_shown()).unwrap();
    assert!(page.is_some());
    press_hotkey(&r);
    assert_eq!(test_api::widget_window(), None);
    // SAFETY: plain value; the window may be gone.
    assert_eq!(unsafe { IsWindow(widget) }, 0, "its memory is given back");
    assert!(!button_shows());
    press_hotkey(&r);
    assert!(button_shows());
    assert_eq!(with_widget(|w| w.page_shown()).unwrap(), page);
    assert_eq!(with_widget(|w| w.names_in_the_grid()).unwrap(), ["a", "b"]);
    // While a shortcut is being moved, too.
    click(test_api::widget_window().unwrap(), DATES);
    widget_drag_tests::start_drag(test_api::widget_window().unwrap(), 0);
    press_hotkey(&r);
    press_hotkey(&r);
    assert_eq!(with_widget(|w| w.names_in_the_grid()).unwrap(), ["a", "b"]);
    test_api::finish();
}

#[test]
fn a_widget_that_comes_back_leaves_the_keyboard_where_it_is() {
    use crate::infrastructure::win32::test_picture::while_shown;
    let r = running("OkeyHostTest54");
    let widget = open_widget(&r);
    while_shown(widget, || {
        // SAFETY: no arguments.
        let before = unsafe { GetFocus() };
        with_widget(|w| w.show_quietly());
        // SAFETY: as above.
        let after = unsafe { GetFocus() };
        assert_eq!(before, after);
        // SAFETY: plain value.
        assert_ne!(unsafe { IsWindowVisible(widget) }, 0);
    });
    test_api::finish();
}

#[test]
fn hiding_and_showing_the_widget_fifty_times_leaves_nothing_behind() {
    nothing_stays_behind("OkeyHostTest55", |r, _| {
        press_hotkey(r);
        assert_eq!(test_api::widget_window(), None);
        press_hotkey(r);
        assert!(test_api::widget_window().is_some());
        press_hotkey(r);
    });
}

#[path = "widget_click_tests.rs"]
mod widget_click_tests;
#[path = "widget_drag_tests.rs"]
mod widget_drag_tests;
#[path = "widget_page_tests.rs"]
mod widget_page_tests;
#[path = "widget_stopwatch_tests.rs"]
mod widget_stopwatch_tests;
#[path = "widget_style_tests.rs"]
mod widget_style_tests;
#[path = "widget_timer_tests.rs"]
mod widget_timer_tests;

#[path = "carry_tests.rs"]
mod carry_tests;
