//! The pages of the widget, with the whole host behind them. Nothing appears on the screen.

use super::*;
use crate::application::countdown::{Now, TimerInput, TimerPart};
use crate::application::date_form::DateInput;
use crate::application::month_page::MonthInput;
use crate::infrastructure::win32::controls::{is_checked, is_enabled};
use crate::infrastructure::win32::test_picture::{
    area_in, picture_of, use_current_controls, while_shown,
};
use crate::infrastructure::win32::widget_page::Panel;

const COLLAPSE: i32 = 2;
const LEAP: i32 = 26;
const TODAY: i32 = 27;
const BACK: i32 = 28;
const MONTH: i32 = 29;
const SOLAR: [i32; 3] = [31, 32, 33];
const LUNAR: [i32; 3] = [34, 35, 36];
const EARLIER: i32 = 41;
const LATER: i32 = 42;
const FIRST_DAY: i32 = 100;

/// What the page that converts dates says; `None` when it is not open.
fn told() -> Option<String> {
    let told = |w: &mut WidgetWindow| match w.page() {
        Some(Panel::Dates(page)) => Some(page.told()),
        _ => None,
    };
    with_widget(told).unwrap()
}

/// The days of the calendar; `None` when it is not open.
fn days() -> Option<Vec<HWND>> {
    let days = |w: &mut WidgetWindow| match w.page() {
        Some(Panel::Month(page)) => Some(page.days().to_vec()),
        _ => None,
    };
    with_widget(days).unwrap()
}

/// Name of the chosen day.
fn chosen() -> String {
    let days = days().unwrap();
    let chosen: Vec<_> = days.into_iter().filter(|d| is_checked(*d)).collect();
    assert_eq!(chosen.len(), 1);
    text_of(chosen[0])
}

/// 29 December 2026.
fn some_day() -> crate::application::clock::ClockTime {
    crate::application::clock::ClockTime {
        year: 2026,
        month: 12,
        day: 29,
        ..crate::infrastructure::win32::system::local_time()
    }
}

fn open_month() {
    test_api::with_app(|app| app.widget_used(WidgetInput::Month(MonthInput::Open(some_day()))));
    pump();
}

fn type_date(widget: HWND, row: [i32; 3], date: [&str; 3]) {
    for (id, text) in row.into_iter().zip(date) {
        // As typing does, this tells the widget that the text changed.
        set_text(item(widget, id), text);
        pump();
    }
}

fn boxes(widget: HWND, row: [i32; 3]) -> [String; 3] {
    row.map(|id| text_of(item(widget, id)))
}

fn is_there(window: HWND, id: i32) -> bool {
    child_ids(window).iter().any(|(i, _)| *i == id)
}

/// Whether a control would be seen if the widget were on the screen.
pub(super) fn is_shown(control: HWND) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GWL_STYLE, GetWindowLongPtrW, WS_VISIBLE};
    // SAFETY: valid window.
    unsafe { GetWindowLongPtrW(control, GWL_STYLE) & WS_VISIBLE as isize != 0 }
}

/// The mouse belongs to the person at the computer: the widget comes to it instead, with its
/// point (`x`, `y`) below it.
pub(super) fn under_the_mouse(widget: HWND, x: i32, y: i32) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos,
    };
    let at = crate::infrastructure::win32::controls::cursor();
    let flags = SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER;
    // SAFETY: window of this thread, not shown.
    unsafe { SetWindowPos(widget, null_mut(), at.x - x, at.y - y, 0, 0, flags) };
}

/// The keyboard comes to the widget, as when the user goes there.
fn arrive(widget: HWND) -> HWND {
    // SAFETY: window of this thread.
    unsafe { SetActiveWindow(widget) };
    set_focus(null_mut());
    set_focus(widget);
    focus()
}

#[test]
fn one_row_follows_the_other_while_it_is_typed_and_the_shortcuts_come_back() {
    let r = running("OkeyPageTest1");
    let widget = open_widget(&r);
    let [telex, english, grid] = [TELEX, ENGLISH, GRID].map(|id| item(widget, id));
    assert!([telex, english, grid].iter().all(|c| is_shown(*c)));
    assert!(!is_there(widget, SOLAR[0]));
    click(widget, DATES);
    assert!(
        !is_shown(grid) && !is_enabled(grid),
        "in the way of the page"
    );
    // What OKey is for never goes away.
    assert!(
        [telex, english]
            .iter()
            .all(|c| is_shown(*c) && is_enabled(*c))
    );
    let today = crate::infrastructure::win32::system::local_time();
    assert_eq!(boxes(widget, SOLAR)[0], today.day.to_string());
    type_date(widget, SOLAR, ["2", "9", "2027"]);
    assert_eq!(
        boxes(widget, SOLAR),
        ["2", "9", "2027"],
        "typing is not disturbed"
    );
    assert_eq!(boxes(widget, LUNAR), ["2", "8", "2027"]);
    assert!(
        told()
            .unwrap()
            .contains("Thứ Năm, 02/09/2027 · 2/8 năm Đinh Mùi")
    );
    let leap = item(widget, LEAP);
    assert!(!is_enabled(leap));
    type_date(widget, LUNAR, ["15", "6", "2025"]);
    assert_eq!(boxes(widget, SOLAR), ["9", "7", "2025"]);
    assert!(is_enabled(leap) && !is_checked(leap));
    click(widget, LEAP);
    assert!(is_checked(leap));
    assert_eq!(boxes(widget, SOLAR), ["8", "8", "2025"]);
    assert_eq!(boxes(widget, LUNAR), ["15", "6", "2025"]);
    click(widget, LEAP);
    assert!(!is_checked(leap));
    click(widget, TODAY);
    assert_eq!(boxes(widget, SOLAR)[2], today.year.to_string());
    click(widget, BACK);
    assert!(told().is_none() && !is_there(widget, SOLAR[0]));
    assert!(
        [telex, english, grid]
            .iter()
            .all(|c| is_shown(*c) && is_enabled(*c))
    );
    // The same button opens and closes it.
    click(widget, DATES);
    assert!(told().is_some());
    click(widget, DATES);
    assert!(told().is_none());
    test_api::finish();
}

#[test]
fn a_click_on_the_dates_opens_the_calendar_and_a_drag_does_not() {
    use crate::infrastructure::win32::carry;
    use crate::infrastructure::win32::controls::cursor;
    use windows_sys::Win32::UI::WindowsAndMessaging::{WM_LBUTTONDOWN, WM_LBUTTONUP, WM_SETCURSOR};
    let r = running("OkeyPageTest2");
    let widget = open_widget(&r);
    let under_the_mouse = |x, y| under_the_mouse(widget, x, y);
    let click_at = |x, y| {
        under_the_mouse(x, y);
        send(widget, WM_LBUTTONDOWN, 0, 0);
        send(widget, WM_LBUTTONUP, 0, 0);
        pump();
    };
    // If the person moves the mouse in between, that was a drag: once more.
    repeat_until(|| click_at(100, 76), || days().is_some());
    repeat_until(|| click_at(100, 76), || days().is_none());
    let hand = |_: ()| send(widget, WM_SETCURSOR, widget as usize, 0) != 0;
    // It looks as if it could be clicked.
    repeat_until(|| under_the_mouse(100, 76), || hand(()));
    // Between the dates and the time, and the ground below them.
    for (x, y) in [(248, 76), (300, 96)] {
        repeat_until(|| under_the_mouse(x, y), || !hand(()));
        for _ in 0..3 {
            click_at(x, y);
            assert!(days().is_none(), "at {x}, {y}");
        }
    }
    let hand_on = |id| send(widget, WM_SETCURSOR, item(widget, id) as usize, 0) != 0;
    for id in [
        TELEX, VNI, ENGLISH, DATES, SETTINGS, TEXT_TOOLS, HOME, COLLAPSE, ADD,
    ] {
        assert!(hand_on(id), "{id}");
    }
    click(widget, DATES);
    assert!(hand_on(BACK) && hand_on(TODAY) && hand_on(MONTH));
    assert!(!hand_on(LEAP), "no such month in this year");
    assert!(!hand_on(SOLAR[0]), "there the user types");
    click(widget, MONTH);
    assert!(hand_on(FIRST_DAY) && hand_on(LATER));
    click(widget, BACK);
    under_the_mouse(100, 76);
    let at = cursor();
    carry::press(widget, at);
    carry::moves(POINT {
        x: at.x + 60,
        y: at.y,
    });
    carry::release(at);
    pump();
    assert!(days().is_none(), "the widget was moved");
    test_api::finish();
}

#[test]
fn the_mouse_becomes_a_hand_on_a_shortcut_and_not_beside_it() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetCursor, IDC_ARROW, IDC_HAND, LoadCursorW, SetCursor, WM_MOUSEMOVE, WM_SETCURSOR,
    };
    let r = running("OkeyPageTest9");
    let widget = open_widget(&r);
    drop_programs(&["a", "b"]);
    let grid = item(widget, GRID);
    let around = area_in(widget, grid);
    // As Windows asks: the control under the mouse first, which hands it on.
    let hand_at = |x: i32, y: i32| {
        under_the_mouse(widget, x, y);
        // SAFETY: shared cursors of Windows, the one of this thread.
        unsafe {
            SetCursor(LoadCursorW(null_mut(), IDC_ARROW));
            let inside = 1 | (WM_MOUSEMOVE as isize) << 16;
            send(grid, WM_SETCURSOR, grid as usize, inside);
            GetCursor() == LoadCursorW(null_mut(), IDC_HAND)
        }
    };
    let on_the_first = (around.left + 38, around.top + 20);
    // The person at the computer may move the mouse in between: once more.
    repeat_until(|| {}, || hand_at(on_the_first.0, on_the_first.1));
    repeat_until(|| {}, || !hand_at(around.right - 40, around.bottom - 40));
    test_api::finish();
}

#[test]
fn the_calendar_is_used_with_the_mouse() {
    let r = running("OkeyPageTest3");
    let widget = open_widget(&r);
    open_month();
    assert!(!is_shown(item(widget, GRID)));
    assert_eq!(days().unwrap().len(), 35);
    assert_eq!(chosen(), "Thứ Ba, 29/12/2026, Âm lịch 21/11");
    click(widget, FIRST_DAY + 9);
    assert_eq!(chosen(), "Thứ Tư, 09/12/2026, Âm lịch 1/11");
    // A day of the month after turns the page.
    click(widget, FIRST_DAY + 34);
    assert_eq!(chosen(), "Chủ Nhật, 03/01/2027, Âm lịch 26/11");
    click(widget, EARLIER);
    assert_eq!(chosen(), "Thứ Năm, 03/12/2026, Âm lịch 25/10");
    for _ in 0..5 {
        click(widget, LATER);
    }
    assert_eq!(days().unwrap().len(), 42, "May 2027 touches six weeks");
    // Midnight passes: only the mark moves. The page was opened with another day as today.
    let before = chosen();
    with_widget(|w| {
        w.forget_today();
        w.tell_time();
    });
    pump();
    assert_eq!(chosen(), before);
    click(widget, TODAY);
    let today = crate::infrastructure::win32::system::local_time();
    assert!(chosen().contains(&today.year.to_string()));
    // To the other page and back again.
    click(widget, DATES);
    assert!(days().is_none());
    type_date(widget, SOLAR, ["1", "1", "1968"]);
    click(widget, MONTH);
    assert!(told().is_none());
    assert_eq!(chosen(), "Thứ Hai, 01/01/1968, Âm lịch 2/12");
    assert!(!is_enabled(item(widget, EARLIER)) && is_enabled(item(widget, LATER)));
    click(widget, BACK);
    assert!(days().is_none() && is_shown(item(widget, GRID)));
    test_api::finish();
}

#[test]
fn the_calendar_is_used_with_the_keyboard() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        VK_DOWN, VK_LEFT, VK_NEXT, VK_PRIOR, VK_RIGHT, VK_UP,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::WM_KEYDOWN;
    let r = running("OkeyPageTest4");
    let widget = open_widget(&r);
    // Each time from the same day, once more when another program took the keyboard.
    let after = |keys: &[u16], expected: &str| {
        repeat_until(
            || {
                if days().is_some() {
                    click(widget, BACK);
                }
                open_month();
                arrive(widget);
                for vk in keys {
                    key(focus(), WM_KEYDOWN, *vk);
                }
            },
            || chosen().contains(expected),
        );
    };
    after(&[VK_RIGHT], "30/12/2026");
    after(&[VK_LEFT, VK_UP], "21/12/2026");
    after(&[VK_DOWN], "05/01/2027");
    // The keyboard went along into the next month.
    after(&[VK_DOWN, VK_DOWN, VK_RIGHT], "13/01/2027");
    after(&[VK_NEXT], "29/01/2027");
    after(&[VK_PRIOR, VK_PRIOR], "29/10/2026");
    // One stop of the Tab key for all days.
    use windows_sys::Win32::UI::WindowsAndMessaging::{GWL_STYLE, GetWindowLongPtrW, WS_TABSTOP};
    // SAFETY: valid windows.
    let stops = |d: &&HWND| unsafe { GetWindowLongPtrW(**d, GWL_STYLE) } & WS_TABSTOP as isize != 0;
    assert_eq!(days().unwrap().iter().filter(stops).count(), 1);
    test_api::finish();
}

#[test]
fn esc_closes_the_page_first_and_then_the_widget() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
    use windows_sys::Win32::UI::WindowsAndMessaging::WM_KEYDOWN;
    let r = running("OkeyPageTest5");
    let widget = open_widget(&r);
    open_month();
    key(item(widget, FIRST_DAY), WM_KEYDOWN, VK_ESCAPE);
    assert!(days().is_none());
    click(widget, DATES);
    // In another window of OKey the key means that window.
    let settings = open_settings(&r);
    key(settings, WM_KEYDOWN, VK_ESCAPE);
    assert!(told().is_some());
    key(item(widget, SOLAR[0]), WM_KEYDOWN, VK_ESCAPE);
    assert!(told().is_none());
    // Still held down.
    let held = MSG {
        hwnd: item(widget, GRID),
        message: WM_KEYDOWN,
        wParam: usize::from(VK_ESCAPE),
        lParam: 1 << 30,
        ..MSG::default()
    };
    assert!(test_api::translate(&held));
    pump();
    assert!(test_api::widget_window().is_some());
    key(item(widget, GRID), WM_KEYDOWN, VK_ESCAPE);
    assert!(test_api::widget_window().is_none());
    test_api::finish();
}

#[test]
fn the_keyboard_goes_to_the_page_and_back_to_the_shortcuts() {
    use windows_sys::Win32::UI::WindowsAndMessaging::WM_ACTIVATE;
    let r = running("OkeyPageTest6");
    let widget = open_widget(&r);
    drop_programs(&["a"]);
    undisturbed(|| arrive(widget), item(widget, GRID));
    click(widget, DATES);
    undisturbed(|| arrive(widget), item(widget, SOLAR[0]));
    // To another window in the middle of a date, and back.
    let away_and_back = || {
        arrive(widget);
        set_focus(item(widget, SOLAR[2]));
        send(widget, WM_ACTIVATE, 0, 0);
        arrive(widget)
    };
    undisturbed(away_and_back, item(widget, SOLAR[2]));
    // Left again from below the page: the box from before counts no more.
    let from_below = || {
        arrive(widget);
        set_focus(item(widget, SETTINGS));
        send(widget, WM_ACTIVATE, 0, 0);
        arrive(widget)
    };
    undisturbed(from_below, item(widget, SOLAR[0]));
    // In the calendar the keyboard goes to the day chosen meanwhile.
    open_month();
    // The other page was about today, and the calendar goes on from there.
    let today = days().unwrap().into_iter().find(|d| is_checked(*d));
    undisturbed(|| arrive(widget), today.unwrap());
    send(widget, WM_ACTIVATE, 0, 0);
    let pick = MonthInput::Pick(9);
    test_api::with_app(|app| app.widget_used(WidgetInput::Month(pick)));
    // A change elsewhere does not go through the days again.
    set_text(item(widget, FIRST_DAY), "untouched");
    test_api::with_app(|app| app.widget_used(WidgetInput::TypeEnglish));
    assert_eq!(text_of(item(widget, FIRST_DAY)), "untouched");
    undisturbed(|| arrive(widget), item(widget, FIRST_DAY + 9));
    click(widget, BACK);
    undisturbed(|| arrive(widget), item(widget, GRID));
    test_api::finish();
}

#[test]
fn everything_on_a_page_fits_at_every_scale_and_in_both_languages() {
    use crate::application::settings_form::{FieldId, FieldInput};
    let r = running("OkeyPageTest7");
    let widget = open_widget(&r);
    let inside = |outer: RECT, inner: RECT| {
        inner.left >= outer.left
            && inner.top >= outer.top
            && inner.right <= outer.right
            && inner.bottom <= outer.bottom
    };
    let look = |least: usize| {
        for dpi in [96, 120, 144, 192, 96] {
            with_widget(|w| w.look_at_dpi(dpi));
            let mut whole = RECT::default();
            // SAFETY: `whole` is valid for writes.
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect(widget, &mut whole)
            };
            whole.bottom = area_in(widget, item(widget, SETTINGS)).top;
            let controls = |w: &mut WidgetWindow| w.page().unwrap().frame().controls();
            let controls = with_widget(controls).unwrap();
            let seen = |a: &RECT| a.right > a.left && a.bottom > a.top;
            let parts: Vec<_> = controls
                .into_iter()
                .filter(|c| is_shown(*c))
                .map(|c| (text_of(c), area_in(widget, c)))
                .filter(|(_, a)| seen(a))
                .collect();
            // The typing options stay, so no access key may mean two things.
            let mut keys: Vec<char> = child_ids(widget)
                .into_iter()
                .map(|(id, _)| id)
                .filter(|id| *id > 0 && is_there(widget, *id))
                .map(|id| item(widget, id))
                .filter(|c| is_shown(*c))
                .filter_map(|c| text_of(c).split_once('&')?.1.chars().next())
                .map(|key| key.to_ascii_lowercase())
                .collect();
            keys.sort_unstable();
            let all = keys.len();
            keys.dedup();
            assert_eq!(keys.len(), all, "{keys:?}");
            assert!(parts.len() >= least, "{} at {dpi} dpi", parts.len());
            for (i, (name, a)) in parts.iter().enumerate() {
                assert!(inside(whole, *a), "{name:?} at {dpi} dpi");
                for (other, b) in parts.iter().skip(i + 1) {
                    let apart = a.right <= b.left
                        || b.right <= a.left
                        || a.bottom <= b.top
                        || b.bottom <= a.top;
                    assert!(apart, "{name:?} covers {other:?} at {dpi} dpi");
                }
            }
            assert!(with_widget(|w| w.title_fits()).unwrap(), "cut at {dpi} dpi");
            assert!(
                with_widget(|w| w.texts_fit()).unwrap(),
                "text cut at {dpi} dpi: {:?}",
                parts.iter().map(|(t, _)| t).collect::<Vec<_>>()
            );
        }
    };
    for language in 0..2 {
        test_api::with_app(|app| {
            app.open_settings();
            app.page_selected(3);
            app.field_used(FieldId::Language, FieldInput::Selected(language));
        });
        click(widget, DATES);
        look(17);
        open_month();
        look(40);
        // The longest words: a leap month with two digits, long weekdays.
        for (year, month, day) in [(2033, 12, 28), (2034, 1, 18), (2025, 8, 20)] {
            let time = crate::application::clock::ClockTime {
                year,
                month,
                day,
                ..some_day()
            };
            for input in [MonthInput::NewDay(time), MonthInput::Today(time)] {
                test_api::with_app(|app| app.widget_used(WidgetInput::Month(input)));
            }
            look(40);
        }
        test_api::with_app(|app| {
            app.widget_used(WidgetInput::Month(MonthInput::Today(some_day())));
        });
        // Six weeks, and a message below them.
        for _ in 0..5 {
            click(widget, LATER);
        }
        look(50);
        // The countdown: not set, counting, over.
        let timer = |input| {
            test_api::with_app(|app| app.widget_used(WidgetInput::Timer(input)));
        };
        timer(TimerInput::Open);
        look(9);
        let now = crate::infrastructure::win32::system::now();
        timer(TimerInput::Start(600, now));
        look(4);
        let later = Now {
            ticks: now.ticks + 600 * 60_000,
            ..now
        };
        test_api::with_app(|app| app.timer_due(later));
        look(10);
        // The stopwatch: not used, running, paused with the longest time.
        timer(TimerInput::Choose(TimerPart::Stopwatch));
        look(7);
        timer(TimerInput::Toggle(now));
        look(7);
        let much_later = Now {
            ticks: now.ticks + 100 * 3_600_000,
            ..now
        };
        timer(TimerInput::Toggle(much_later));
        look(7);
        timer(TimerInput::Reset);
        // Several of them, with the longest time, then with a message below.
        timer(TimerInput::Toggle(now));
        for _ in 0..4 {
            timer(TimerInput::Add(now));
            look(10);
        }
        timer(TimerInput::Toggle(much_later));
        look(10);
        test_api::with_app(|app| app.widget_used(WidgetInput::Timer(TimerInput::Close)));
        test_api::with_app(|app| app.items_dropped(vec![DroppedItem::Unsupported]));
        timer(TimerInput::Open);
        timer(TimerInput::Choose(TimerPart::Stopwatch));
        look(10);
        for _ in 0..4 {
            timer(TimerInput::Remove);
        }
        look(9);
        timer(TimerInput::Reset);
        // With a message of the widget below it.
        test_api::with_app(|app| app.widget_used(WidgetInput::Timer(TimerInput::Close)));
        test_api::with_app(|app| app.items_dropped(vec![DroppedItem::Unsupported]));
        timer(TimerInput::Open);
        look(9);
        click(widget, BACK);
    }
    test_api::finish();
}

#[test]
fn a_page_as_windows_paints_it() {
    use crate::infrastructure::win32::paint::{Colors, is_high_contrast};
    use_current_controls();
    let r = running("OkeyPageTest8");
    let widget = open_widget(&r);
    let colors = Colors::now();
    if is_high_contrast() {
        test_api::finish();
        return;
    }
    let before = picture_of(widget);
    click(widget, DATES);
    type_date(widget, SOLAR, ["2", "9", "2027"]);
    let picture = picture_of(widget);
    picture.keep("widget-6-doi-ngay");
    // The boxes keep their edges on the white card.
    let day = area_in(widget, item(widget, SOLAR[0]));
    let around = RECT {
        left: day.left - 8,
        top: day.top - 8,
        right: day.right + 6,
        bottom: day.bottom + 8,
    };
    assert!(picture.share(around, colors.line) > 3);
    type_date(widget, LUNAR, ["15", "6", "2025"]);
    click(widget, LEAP);
    picture_of(widget).keep("widget-7-thang-nhuan");
    type_date(widget, LUNAR, ["31", "6", "2025"]);
    picture_of(widget).keep("widget-8-khong-co");
    // An item from another window is welcome here too.
    let edge = |picture: &crate::infrastructure::win32::test_picture::Picture| {
        let settings = area_in(widget, item(widget, SETTINGS));
        picture.at(settings.left + 3, settings.top - 60)
    };
    with_widget(|w| w.item_over(true));
    assert_eq!(edge(&picture_of(widget)), colors.accent);
    with_widget(|w| w.item_over(false));
    assert_ne!(edge(&picture_of(widget)), colors.accent);
    click(widget, BACK);
    open_month();
    let picture = picture_of(widget);
    picture.keep("widget-9-lich");
    let of_day = |place| area_in(widget, item(widget, FIRST_DAY + place));
    // Letters and the room around it take the rest.
    let filled = picture.share(of_day(29), colors.chosen);
    assert!(filled > 50, "chosen: {filled}");
    assert!(picture.share(of_day(28), colors.chosen) == 0);
    // Its color alone sets it apart: nothing around it.
    let chosen = of_day(29);
    let below = picture.at((chosen.left + chosen.right) / 2, chosen.bottom - 1);
    assert_eq!(below, colors.paper);
    // What is chosen is told in two blocks, clear of the days above.
    let [solar, lunar] = with_widget(|w| match w.page() {
        Some(Panel::Month(page)) => page.details(),
        _ => panic!("not open"),
    })
    .unwrap()
    .map(|c| area_in(widget, c));
    let middle = (solar.top + solar.bottom) / 2;
    assert_eq!(picture.at(solar.left + 4, middle), colors.lit);
    assert_eq!(picture.at(lunar.left + 4, middle), colors.lit);
    assert_eq!(
        picture.at((solar.right + lunar.left) / 2, middle),
        colors.paper
    );
    assert!(solar.top >= of_day(34).bottom + 4);
    // Letters have fringes of every color: together, more blue than red, or the other way.
    let lean = |place| {
        let day: RECT = of_day(place);
        let all = (day.top..day.bottom).flat_map(|y| (day.left..day.right).map(move |x| (x, y)));
        let part = |color: u32, shift: u32| i64::from((color >> shift) & 0xFF);
        let color = |(x, y)| picture.at(x, y);
        all.map(color)
            .map(|c| part(c, 16) - part(c, 0))
            .sum::<i64>()
    };
    // The text of ordinary days is a little blue itself.
    let (plain, other) = (lean(7), lean(8));
    let enough = 3 * (plain - other).abs() + 500;
    let (month, sunday) = (lean(9) - plain, lean(6) - plain);
    assert!(month > enough, "a lunar month begins: {month}, {enough}");
    assert!(sunday < -enough, "a Sunday: {sunday}, {enough}");
    click(widget, FIRST_DAY + 2);
    let picture = picture_of(widget);
    picture.keep("widget-10-lich-ngay-khac");
    let six_weeks = crate::application::clock::ClockTime {
        year: 2027,
        month: 5,
        day: 6,
        ..some_day()
    };
    let go = |time| {
        test_api::with_app(|app| app.widget_used(WidgetInput::Month(MonthInput::Today(time))));
    };
    go(six_weeks);
    picture_of(widget).keep("widget-16-lich-sau-tuan");
    go(some_day());
    click(widget, FIRST_DAY + 2);
    let picture = picture_of(widget);
    // Today keeps an edge when another day is chosen.
    let today = picture.share(of_day(29), colors.open_edge);
    assert!((1..30).contains(&today), "{today}");
    click(widget, BACK);
    // Nothing of it stays on the ground.
    let after = picture_of(widget);
    let grid = area_in(widget, item(widget, GRID));
    let same = (grid.top..grid.bottom)
        .flat_map(|y| (grid.left..grid.right).map(move |x| (x, y)))
        .all(|(x, y)| before.at(x, y) == after.at(x, y));
    assert!(same);
    test_api::finish();
}

#[test]
#[allow(clippy::disallowed_methods, reason = "waits until nothing is drawn")]
fn a_page_appears_at_once_and_a_widget_at_rest_is_not_drawn_again() {
    use crate::infrastructure::win32::theme::GROUNDS;
    let r = running("OkeyPageTest9");
    let widget = open_widget(&r);
    let rest = || {
        for _ in 0..8 {
            pump();
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
    };
    while_shown(widget, || {
        rest();
        for step in [
            WidgetInput::Dates(DateInput::Open(some_day())),
            WidgetInput::Month(MonthInput::Open(some_day())),
            // Six weeks instead of five.
            WidgetInput::Month(MonthInput::Step(5)),
            WidgetInput::Month(MonthInput::Close),
        ] {
            let name = format!("{step:?}");
            GROUNDS.set(0);
            test_api::with_app(|app| app.widget_used(step));
            assert_eq!(GROUNDS.get(), 0, "{name}: nothing before all is ready");
            pump();
            assert!(GROUNDS.get() > 0, "{name}: drawn afterwards");
            rest();
            GROUNDS.set(0);
            rest();
            assert_eq!(GROUNDS.get(), 0, "{name}: at rest");
        }
    });
    test_api::finish();
}
