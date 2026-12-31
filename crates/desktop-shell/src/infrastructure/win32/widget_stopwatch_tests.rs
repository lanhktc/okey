//! The stopwatch in the widget, with the whole host behind it. Nothing appears on the screen.

use super::widget_page_tests::is_shown;
use super::*;
use crate::application::countdown::{Now, TimerInput, TimerPart};
use crate::application::widget::PageView;
use crate::infrastructure::win32::controls::{is_checked, is_enabled};
use crate::infrastructure::win32::system;
use crate::infrastructure::win32::test_picture::{area_in, picture_of, use_current_controls};
use crate::infrastructure::win32::widget_page::Panel;

const BACK: i32 = 28;
const PRESET: i32 = 51;
const COUNTDOWN: i32 = 57;
const STOPWATCH: i32 = 58;
const GO: i32 = 59;
const RESET: i32 = 60;
const ROWS: i32 = 61;
const ADD: i32 = 62;
const REMOVE: i32 = 63;

/// The time counted; `None` when the page is not open.
fn counted() -> Option<String> {
    let told = |w: &mut WidgetWindow| match w.page() {
        Some(Panel::Timer(page)) => Some(page.watch().told()),
        _ => None,
    };
    let told = with_widget(told).unwrap()?;
    told.lines().next().map(str::to_owned)
}

fn timer(input: TimerInput) {
    test_api::with_app(|app| app.widget_used(WidgetInput::Timer(input)));
    pump();
}

/// Opens the page at the stopwatch.
fn open_stopwatch(widget: HWND) {
    timer(TimerInput::Open);
    click(widget, STOPWATCH);
}

/// The numbers on the page, and the one that is chosen.
fn sessions() -> (Vec<u8>, u8) {
    let view = with_widget(|w| w.page_shown()).unwrap();
    let Some(PageView::Timer(view)) = view else {
        panic!("another page")
    };
    let numbers = view.watches.sessions().iter().map(|s| s.number);
    (numbers.collect(), view.watches.chosen().number)
}

/// Which sessions count.
fn running_ones() -> Vec<bool> {
    let view = with_widget(|w| w.page_shown()).unwrap();
    let Some(PageView::Timer(view)) = view else {
        panic!("another page")
    };
    let sessions = view.watches.sessions().iter();
    sessions.map(|s| s.watch.is_running()).collect()
}

/// The left button goes down at a place of the list, and up again.
fn press_list(widget: HWND, x: i32, y: i32) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{WM_LBUTTONDOWN, WM_LBUTTONUP};
    for kind in [WM_LBUTTONDOWN, WM_LBUTTONUP] {
        let message = MSG {
            hwnd: item(widget, ROWS),
            message: kind,
            lParam: (y << 16 | x) as isize,
            ..MSG::default()
        };
        if !test_api::translate(&message) {
            // SAFETY: message built above.
            unsafe { DispatchMessageW(&message) };
        }
    }
    pump();
}

/// Middle of a row of the list.
fn row_middle(widget: HWND, row: i32) -> i32 {
    let area = area_in(widget, item(widget, ROWS));
    let count = i32::try_from(sessions().0.len()).unwrap();
    let height = (area.bottom - area.top) / count;
    row * height + height / 2
}

/// Handles messages for a while.
#[allow(clippy::disallowed_methods, reason = "waits for a timer")]
fn let_pass(ms: u64) {
    for _ in 0..ms / 20 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        pump();
    }
}

#[test]
fn a_stopwatch_is_started_paused_and_set_back_on_its_page() {
    let r = running("OkeyWatchTest1");
    let widget = open_widget(&r);
    timer(TimerInput::Open);
    assert!(is_shown(item(widget, PRESET)) && !is_shown(item(widget, GO)));
    click(widget, STOPWATCH);
    assert!(!is_shown(item(widget, PRESET)) && is_shown(item(widget, GO)));
    assert!(is_checked(item(widget, STOPWATCH)) && !is_checked(item(widget, COUNTDOWN)));
    assert_eq!(counted().unwrap(), "00:00");
    assert!(!is_enabled(item(widget, RESET)), "nothing to set back");
    let place = area_in(widget, item(widget, GO));
    click(widget, GO);
    assert_eq!(text_of(item(widget, GO)), "Tạm &dừng");
    assert_eq!(area_in(widget, item(widget, GO)).left, place.left);
    // The seconds go by while the page is open, also beside the time of the card.
    wait_until(|| counted().unwrap() == "00:01");
    click(widget, GO);
    assert_eq!(text_of(item(widget, GO)), "Tiế&p tục");
    let paused = counted();
    let_pass(1100);
    assert_eq!(counted(), paused);
    click(widget, GO);
    wait_until(|| counted() != paused);
    click(widget, RESET);
    assert_eq!(counted().unwrap(), "00:00");
    assert!(!is_enabled(item(widget, RESET)));
    click(widget, COUNTDOWN);
    assert!(is_shown(item(widget, PRESET)) && !is_shown(item(widget, GO)));
    test_api::finish();
}

#[test]
fn nothing_wakes_up_for_a_stopwatch_that_nobody_sees() {
    use windows_sys::Win32::UI::WindowsAndMessaging::KillTimer;
    let r = running("OkeyWatchTest2");
    let widget = open_widget(&r);
    open_stopwatch(widget);
    // How often the widget looks at the clock in a good second.
    let looks = || {
        with_widget(|w| w.pretend_time("old"));
        let_pass(1100);
        with_widget(|w| w.time_told()).unwrap() != "old"
    };
    click(widget, GO);
    assert!(looks(), "every second");
    // The countdown has the place beside the time, the page still shows the stopwatch.
    timer(TimerInput::Start(600, system::now()));
    let before = counted();
    wait_until(|| counted() != before);
    timer(TimerInput::Stop);
    click(widget, GO);
    let minute = system::local_time().minute;
    let is_looking = looks();
    assert!(!is_looking || system::local_time().minute != minute);
    click(widget, GO);
    test_api::with_app(|app| app.widget_used(WidgetInput::Collapse));
    assert!(test_api::widget_window().is_none(), "and its timer with it");
    // SAFETY: plain values.
    let waits = unsafe { KillTimer(r.window, test_api::TIMER_COUNTDOWN) != 0 };
    assert!(!waits, "the hidden window waits for nothing");
    test_api::finish();
}

#[test]
fn the_keyboard_chooses_starts_and_never_gets_lost() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_LEFT, VK_RETURN, VK_RIGHT};
    use windows_sys::Win32::UI::WindowsAndMessaging::WM_KEYDOWN;
    let r = running("OkeyWatchTest3");
    let widget = open_widget(&r);
    timer(TimerInput::Open);
    let press = |control: i32, vk: u16| {
        // SAFETY: window of this thread.
        unsafe { SetActiveWindow(widget) };
        set_focus(item(widget, control));
        key(focus(), WM_KEYDOWN, vk);
        focus()
    };
    undisturbed(|| press(COUNTDOWN, VK_RIGHT), item(widget, STOPWATCH));
    assert!(is_shown(item(widget, GO)), "choosing shows it");
    undisturbed(|| press(STOPWATCH, VK_LEFT), item(widget, COUNTDOWN));
    assert!(is_shown(item(widget, PRESET)));
    click(widget, STOPWATCH);
    // Enter starts; the button keeps the keyboard while its name changes.
    let is_running = || text_of(item(widget, GO)) == "Tạm &dừng";
    let start = || {
        if is_running() {
            click(widget, RESET);
        }
        press(GO, VK_RETURN)
    };
    undisturbed(start, item(widget, GO));
    assert!(is_running());
    // Setting back switches the button off that has the keyboard.
    let set_back = || {
        if !is_running() {
            click(widget, GO);
        }
        press(RESET, VK_RETURN)
    };
    undisturbed(set_back, item(widget, GO));
    assert!(!is_running() && counted().unwrap() == "00:00");
    test_api::finish();
}

#[test]
fn the_stopwatch_as_windows_paints_it() {
    use crate::infrastructure::win32::paint::{Colors, is_high_contrast};
    use_current_controls();
    let r = running("OkeyWatchTest4");
    let widget = open_widget(&r);
    let colors = Colors::now();
    if is_high_contrast() {
        test_api::finish();
        return;
    }
    open_stopwatch(widget);
    let picture = picture_of(widget);
    picture.keep("widget-16-bam-gio");
    let go = area_in(widget, item(widget, GO));
    assert!(picture.share(go, colors.chosen) > 50, "the thing to do");
    let chosen = area_in(widget, item(widget, STOPWATCH));
    assert!(picture.share(chosen, colors.chosen) > 50, "the half shown");
    // One hour, twelve minutes and a little.
    let now = system::now();
    let later = Now {
        ticks: now.ticks + 4_354_000,
        ..now
    };
    timer(TimerInput::Toggle(now));
    timer(TimerInput::Toggle(later));
    assert_eq!(counted().unwrap(), "1:12:34");
    let picture = picture_of(widget);
    picture.keep("widget-17-tam-dung");
    let above = RECT {
        left: 30,
        top: go.top - 140,
        right: 390,
        bottom: go.top - 60,
    };
    assert!(picture.share(above, colors.accent) > 3, "large figures");
    // No bar: nothing says how far it is.
    let bar = RECT {
        top: go.top - 35,
        bottom: go.top - 8,
        ..above
    };
    assert_eq!(picture.share(bar, colors.track), 0);
    click(widget, GO);
    click(widget, BACK);
    picture_of(widget).keep("widget-18-bam-gio-o-the");
    test_api::finish();
}

#[test]
fn a_click_on_the_time_opens_the_half_that_stands_there() {
    let r = running("OkeyWatchTest5");
    let widget = open_widget(&r);
    let chosen = |part: i32| is_checked(item(widget, part));
    open_stopwatch(widget);
    click(widget, GO);
    click(widget, BACK);
    assert!(counted().is_none());
    click(widget, 23);
    assert!(chosen(STOPWATCH));
    timer(TimerInput::Choose(TimerPart::Countdown));
    click(widget, PRESET);
    click(widget, STOPWATCH);
    click(widget, BACK);
    click(widget, 23);
    assert!(chosen(COUNTDOWN));
    test_api::finish();
}

#[test]
fn several_sessions_are_a_list_and_no_button_moves() {
    let r = running("OkeyWatchTest6");
    let widget = open_widget(&r);
    open_stopwatch(widget);
    let places = || [GO, RESET, ADD, REMOVE].map(|b| area_in(widget, item(widget, b)).left);
    let top = || area_in(widget, item(widget, GO)).top;
    let before = (places(), top());
    assert!(!is_shown(item(widget, ROWS)) && !is_enabled(item(widget, REMOVE)));
    click(widget, GO);
    for count in 2..=5 {
        assert!(is_enabled(item(widget, ADD)));
        click(widget, ADD);
        assert_eq!(sessions(), ((1..=count).collect(), count));
        assert!(is_shown(item(widget, ROWS)) && is_enabled(item(widget, REMOVE)));
        assert_eq!((places(), top()), before);
    }
    assert!(!is_enabled(item(widget, ADD)), "no room for more");
    assert!(running_ones().iter().all(|r| *r));
    // Screen readers: the time of the chosen one is in the line below the buttons.
    assert_eq!(counted().unwrap(), "Phiên 5: 00:00");
    for _ in 0..4 {
        click(widget, REMOVE);
    }
    assert_eq!(sessions(), (vec![1], 1));
    assert!(!is_shown(item(widget, ROWS)) && !is_enabled(item(widget, REMOVE)));
    assert_eq!((places(), top()), before);
    test_api::finish();
}

#[test]
fn the_icon_of_a_row_pauses_at_once_and_the_rest_only_chooses() {
    let r = running("OkeyWatchTest7");
    let widget = open_widget(&r);
    open_stopwatch(widget);
    click(widget, GO);
    click(widget, ADD);
    click(widget, ADD);
    press_list(widget, 14, row_middle(widget, 0));
    assert_eq!((sessions().1, running_ones()), (1, vec![false, true, true]));
    assert_eq!(text_of(item(widget, GO)), "Tiế&p tục");
    // A second click on it, however fast, lets it go on.
    press_list(widget, 14, row_middle(widget, 0));
    assert_eq!(running_ones(), [true; 3]);
    // The list itself follows the mouse here, which belongs to the person at the computer:
    // what it reports is sent instead.
    let choose = |row: usize| {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            LB_SETCURSEL, LBN_SELCHANGE, SendMessageW, WM_COMMAND,
        };
        let command = (LBN_SELCHANGE as usize) << 16 | ROWS as usize;
        // SAFETY: windows of this thread.
        unsafe {
            SendMessageW(item(widget, ROWS), LB_SETCURSEL, row, 0);
            SendMessageW(widget, WM_COMMAND, command, 0);
        }
        pump();
    };
    choose(1);
    assert_eq!((sessions().1, running_ones()), (2, vec![true; 3]));
    // The mouse beside the icons is left to the list, which starts and pauses nothing.
    press_list(widget, 200, row_middle(widget, 2));
    assert_eq!(running_ones(), [true; 3]);
    test_api::finish();
}

#[test]
fn the_keyboard_goes_through_the_sessions() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_DELETE, VK_DOWN, VK_RETURN, VK_UP};
    use windows_sys::Win32::UI::WindowsAndMessaging::WM_KEYDOWN;
    let r = running("OkeyWatchTest8");
    let widget = open_widget(&r);
    open_stopwatch(widget);
    click(widget, GO);
    click(widget, ADD);
    click(widget, ADD);
    let on_the_list = |vk: u16| {
        // SAFETY: window of this thread.
        unsafe { SetActiveWindow(widget) };
        set_focus(item(widget, ROWS));
        key(focus(), WM_KEYDOWN, vk);
    };
    // Each time again when another program took the keyboard.
    let until = |from: u8, vk: u16, done: &dyn Fn() -> bool| {
        repeat_until(
            || {
                timer(TimerInput::Pick(from));
                on_the_list(vk);
            },
            done,
        );
    };
    until(3, VK_UP, &|| sessions().1 == 2);
    until(1, VK_DOWN, &|| sessions().1 == 2);
    until(2, VK_RETURN, &|| running_ones() == [true, false, true]);
    // Held down it removes one, not all.
    let held = MSG {
        hwnd: item(widget, ROWS),
        message: WM_KEYDOWN,
        wParam: usize::from(VK_DELETE),
        lParam: 1 << 30,
        ..MSG::default()
    };
    set_focus(item(widget, ROWS));
    test_api::translate(&held);
    pump();
    assert_eq!(sessions().0, [1, 2, 3]);
    until(2, VK_DELETE, &|| sessions() == (vec![1, 3], 3));
    until(3, VK_DELETE, &|| sessions() == (vec![1], 1));
    // The list is gone: the keyboard is on the button that starts and pauses.
    let last = || {
        if sessions().0.len() == 1 {
            click(widget, ADD);
        }
        on_the_list(VK_DELETE);
        focus()
    };
    undisturbed(last, item(widget, GO));
    test_api::finish();
}

#[test]
fn five_sessions_are_drawn_once_a_second() {
    let r = running("OkeyWatchTest9");
    let widget = open_widget(&r);
    open_stopwatch(widget);
    click(widget, GO);
    // Each a part of a second after the one before.
    for _ in 0..4 {
        let_pass(180);
        click(widget, ADD);
    }
    let mut looks = 0;
    let begin = system::now().ticks;
    while system::now().ticks - begin < 3000 {
        with_widget(|w| w.pretend_time("old"));
        wait_until(|| with_widget(|w| w.time_told()).unwrap() != "old");
        looks += 1;
    }
    assert!((2..=5).contains(&looks), "{looks} in three seconds");
    test_api::finish();
}

#[test]
fn a_list_of_sessions_as_windows_paints_it() {
    use crate::infrastructure::win32::paint::{Colors, is_high_contrast};
    use_current_controls();
    let r = running("OkeyWatchTest10");
    let widget = open_widget(&r);
    let colors = Colors::now();
    if is_high_contrast() {
        test_api::finish();
        return;
    }
    open_stopwatch(widget);
    let now = system::now();
    let ago = |ms: u64| Now {
        ticks: now.ticks.saturating_sub(ms),
        ..now
    };
    timer(TimerInput::Toggle(ago(4_354_000)));
    timer(TimerInput::Add(ago(751_000)));
    timer(TimerInput::Add(ago(250_000)));
    timer(TimerInput::Toggle(now));
    timer(TimerInput::Pick(2));
    let picture = picture_of(widget);
    picture.keep("widget-19-ba-phien");
    let list = area_in(widget, item(widget, ROWS));
    let height = (list.bottom - list.top) / 3;
    let row = |n: i32| RECT {
        top: list.top + n * height + 4,
        bottom: list.top + (n + 1) * height - 6,
        left: list.left + 6,
        right: list.right - 6,
    };
    assert!(picture.share(row(1), colors.chosen) > 50, "the chosen one");
    for other in [0, 2] {
        assert!(picture.share(row(other), colors.button[0]) > 50);
        // The icon, and a name.
        let icon = RECT {
            right: list.left + 36,
            ..row(other)
        };
        assert!(picture.share(icon, colors.button[0]) < 100, "row {other}");
    }
    timer(TimerInput::Add(ago(65_000)));
    timer(TimerInput::Add(ago(9_000)));
    picture_of(widget).keep("widget-20-nam-phien");
    test_api::with_app(|app| {
        app.items_dropped(vec![crate::application::widget::DroppedItem::Unsupported]);
    });
    timer(TimerInput::Open);
    pump();
    picture_of(widget).keep("widget-21-nam-phien-co-cau-bao");
    test_api::finish();
}
