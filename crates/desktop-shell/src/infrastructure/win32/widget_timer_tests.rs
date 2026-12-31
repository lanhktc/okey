//! The countdown in the widget, with the whole host behind it. Nothing appears on the screen
//! and nothing sounds.

use super::widget_page_tests::{is_shown, under_the_mouse};
use super::*;
use crate::application::countdown::{Now, TimerInput};
use crate::infrastructure::win32::test_picture::{area_in, picture_of, use_current_controls};
use crate::infrastructure::win32::widget_page::Panel;

const BACK: i32 = 28;
const PRESET: i32 = 51;
const BOX: i32 = 54;
const START: i32 = 55;
const STOP: i32 = 56;

/// Time left, what is over, and the note; `None` when the page is not open.
fn told() -> Option<[String; 3]> {
    let told = |w: &mut WidgetWindow| match w.page() {
        Some(Panel::Timer(page)) => Some(page.told()),
        _ => None,
    };
    with_widget(told).unwrap()
}

fn open_page() {
    test_api::with_app(|app| app.widget_used(WidgetInput::Timer(TimerInput::Open)));
    pump();
}

/// Whether the hidden window waits for the end; it no longer does afterwards.
fn stop_waiting(r: &Running) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::KillTimer;
    // SAFETY: plain values.
    unsafe { KillTimer(r.window, test_api::TIMER_COUNTDOWN) != 0 }
}

/// As if `minutes` had passed.
fn let_pass(minutes: u64) {
    let now = crate::infrastructure::win32::system::now();
    let later = Now {
        ticks: now.ticks + minutes * 60_000,
        ..now
    };
    test_api::with_app(|app| app.timer_due(later));
    pump();
}

#[test]
fn a_countdown_is_set_watched_and_stopped_on_its_page() {
    let r = running("OkeyTimerTest1");
    let widget = open_widget(&r);
    open_page();
    assert!(!is_shown(item(widget, GRID)) && is_shown(item(widget, PRESET)));
    assert!(!is_shown(item(widget, STOP)));
    assert!(!stop_waiting(&r));
    click(widget, PRESET + 2);
    let left = || told().unwrap()[0].clone();
    assert!(left().starts_with("25:00\n") || left().starts_with("24:59\n"));
    assert!(left().contains("đặt 25 phút"));
    assert!(is_shown(item(widget, STOP)) && !is_shown(item(widget, BOX)));
    assert!(stop_waiting(&r), "one timer of the hidden window");
    // The seconds go by while the page is open.
    let before = left();
    wait_until(|| left() != before);
    click(widget, STOP);
    assert!(is_shown(item(widget, PRESET)) && !is_shown(item(widget, STOP)));
    assert!(!stop_waiting(&r));
    click(widget, BACK);
    assert!(told().is_none() && is_shown(item(widget, GRID)));
    test_api::finish();
}

#[test]
fn a_number_is_typed_and_enter_starts_it() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_RETURN;
    use windows_sys::Win32::UI::WindowsAndMessaging::WM_KEYDOWN;
    let r = running("OkeyTimerTest2");
    let widget = open_widget(&r);
    open_page();
    let field = item(widget, BOX);
    set_text(field, "601");
    pump();
    assert_eq!(told().unwrap()[2], "Nhập từ 1 tới 600 phút.");
    click(widget, START);
    assert!(is_shown(field), "refused");
    set_text(field, "90");
    pump();
    assert!(told().unwrap()[2].contains("Vẫn chạy khi widget thu gọn"));
    key(field, WM_KEYDOWN, VK_RETURN);
    assert!(told().unwrap()[0].contains("đặt 90 phút"));
    test_api::finish();
}

#[test]
fn enter_means_the_button_that_has_the_keyboard() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_RETURN, VK_TAB};
    use windows_sys::Win32::UI::WindowsAndMessaging::WM_KEYDOWN;
    let r = running("OkeyTimerTest7");
    let widget = open_widget(&r);
    let left = || told().unwrap()[0].clone();
    let arrive = || {
        // SAFETY: window of this thread.
        unsafe { SetActiveWindow(widget) };
        set_focus(null_mut());
        set_focus(widget);
    };
    open_page();
    // The page was opened a moment ago; once more when another program took the keyboard.
    repeat_until(
        || {
            if is_shown(item(widget, STOP)) {
                click(widget, STOP);
            }
            arrive();
            key(focus(), WM_KEYDOWN, VK_RETURN);
        },
        || left().contains("đặt 5 phút"),
    );
    repeat_until(
        || {
            arrive();
            key(focus(), WM_KEYDOWN, VK_RETURN);
        },
        || is_shown(item(widget, PRESET)),
    );
    // Without the mouse: the card has a stop of the Tab key for each of its parts.
    click(widget, BACK);
    let stops = [22, 23].map(|id| item(widget, id));
    assert_eq!(stops.map(text_of), ["Lịch tháng", "Hẹn giờ"]);
    let to_the_time = || {
        arrive();
        set_focus(stops[0]);
        key(focus(), WM_KEYDOWN, VK_TAB);
        focus()
    };
    undisturbed(to_the_time, stops[1]);
    click(widget, 23);
    assert!(told().is_some());
    click(widget, 22);
    assert!(told().is_none());
    test_api::finish();
}

#[test]
fn it_ends_while_the_widget_is_collapsed_and_the_button_says_so() {
    let r = running("OkeyTimerTest3");
    let widget = open_widget(&r);
    open_page();
    click(widget, PRESET);
    test_api::with_app(|app| app.widget_used(WidgetInput::Collapse));
    assert!(test_api::widget_window().is_none());
    // Too early: it waits for the rest.
    assert!(stop_waiting(&r));
    let_pass(1);
    assert!(stop_waiting(&r));
    let_pass(5);
    assert!(!stop_waiting(&r));
    let button = test_api::button_window();
    assert!(
        text_of(button).starts_with("Hết giờ · OKey"),
        "{}",
        text_of(button)
    );
    assert!(test_api::widget_window().is_none());
    send(button, BM_CLICK, 0, 0);
    pump();
    assert!(text_of(button).starts_with("OKey"));
    assert!(test_api::widget_window().is_some());
    let time = with_widget(|w| w.time_told()).unwrap();
    assert!(time.ends_with("Hết giờ"), "{time}");
    open_page();
    assert!(told().unwrap()[1].starts_with("Hết giờ\n5 phút, đặt lúc "));
    test_api::finish();
}

#[test]
fn awake_after_a_sleep_the_countdown_is_looked_at_again() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{PBT_APMRESUMEAUTOMATIC, WM_POWERBROADCAST};
    let r = running("OkeyTimerTest4");
    let widget = open_widget(&r);
    open_page();
    click(widget, PRESET);
    assert!(stop_waiting(&r));
    send(
        r.window,
        WM_POWERBROADCAST,
        PBT_APMRESUMEAUTOMATIC as usize,
        0,
    );
    pump();
    assert!(stop_waiting(&r));
    test_api::finish();
}

#[test]
fn a_click_on_the_time_opens_the_countdown() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{WM_LBUTTONDOWN, WM_LBUTTONUP, WM_SETCURSOR};
    let r = running("OkeyTimerTest5");
    let widget = open_widget(&r);
    let click_there = || {
        under_the_mouse(widget, 285, 76);
        send(widget, WM_LBUTTONDOWN, 0, 0);
        send(widget, WM_LBUTTONUP, 0, 0);
        pump();
    };
    repeat_until(click_there, || told().is_some());
    under_the_mouse(widget, 285, 76);
    assert_ne!(send(widget, WM_SETCURSOR, widget as usize, 0), 0, "a hand");
    repeat_until(click_there, || told().is_none());
    test_api::finish();
}

#[test]
fn the_countdown_as_windows_paints_it() {
    use crate::infrastructure::win32::paint::{Colors, is_high_contrast};
    use_current_controls();
    let r = running("OkeyTimerTest6");
    let widget = open_widget(&r);
    let colors = Colors::now();
    if is_high_contrast() {
        test_api::finish();
        return;
    }
    open_page();
    let picture = picture_of(widget);
    picture.keep("widget-11-hen-gio");
    let start = area_in(widget, item(widget, START));
    assert!(picture.share(start, colors.chosen) > 50, "the thing to do");
    // On the white card their color makes them blocks.
    for preset in 0..3 {
        let a = area_in(widget, item(widget, PRESET + preset));
        let middle = (a.top + a.bottom) / 2;
        assert_eq!(picture.at(a.left + 2, middle), colors.button[0], "{preset}");
        assert_eq!(
            picture.at(a.right - 3, middle),
            colors.button[0],
            "{preset}"
        );
    }
    set_text(item(widget, BOX), "0");
    pump();
    picture_of(widget).keep("widget-12-hen-gio-sai");
    click(widget, PRESET + 1);
    let picture = picture_of(widget);
    picture.keep("widget-13-dang-dem");
    let whole = area_in(widget, item(widget, STOP));
    let above = RECT {
        left: 30,
        top: whole.top - 140,
        right: 390,
        bottom: whole.top - 60,
    };
    assert!(picture.share(above, colors.accent) > 3, "large figures");
    click(widget, BACK);
    picture_of(widget).keep("widget-14-dem-o-the");
    let_pass(15);
    open_page();
    let picture = picture_of(widget);
    picture.keep("widget-15-het-gio");
    let card = RECT {
        left: 230,
        top: 62,
        right: 310,
        bottom: 90,
    };
    assert!(picture.share(card, colors.notice.1) > 20, "it stands out");
    test_api::finish();
}
