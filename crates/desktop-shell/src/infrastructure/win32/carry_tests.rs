//! Dragging the widget and the floating button together, with the whole host behind them.
//! Nothing appears on the screen; the mouse is not touched.

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetWindowRect, HTTRANSPARENT, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_NCHITTEST,
};

use super::*;
use crate::application::menu::MenuCommand;
use crate::infrastructure::win32::carry::{self, Release};
use crate::infrastructure::win32::floating_button::screens;

fn rect(window: HWND) -> RECT {
    let mut rect = RECT::default();
    // SAFETY: `rect` is valid for writes.
    unsafe { GetWindowRect(window, &mut rect) };
    rect
}

fn corner(window: HWND) -> (i32, i32) {
    let rect = rect(window);
    (rect.left, rect.top)
}

fn moved(from: (i32, i32), by: (i32, i32)) -> (i32, i32) {
    (from.0 + by.0, from.1 + by.1)
}

/// The middle of the main screen, where the mouse is said to be.
fn middle() -> POINT {
    let screen = screens()[0];
    POINT {
        x: (screen.left + screen.right) / 2,
        y: (screen.top + screen.bottom) / 2,
    }
}

fn from_middle(by: (i32, i32)) -> POINT {
    let start = middle();
    POINT {
        x: start.x + by.0,
        y: start.y + by.1,
    }
}

/// The open widget and the button, with where they are.
struct Pair {
    widget: HWND,
    button: HWND,
    start: [(i32, i32); 2],
}

impl Pair {
    fn open(r: &Running) -> Self {
        let widget = open_widget(r);
        let button = test_api::button_window();
        let start = [corner(widget), corner(button)];
        Self {
            widget,
            button,
            start,
        }
    }

    #[track_caller]
    fn assert_moved(&self, by: (i32, i32)) {
        let now = [corner(self.widget), corner(self.button)];
        assert_eq!(now, self.start.map(|c| moved(c, by)));
    }
}

#[test]
fn dragging_either_of_them_moves_both_and_the_button_remembers_its_place() {
    for (class, by_the_widget) in [("OkeyCarryTest1", true), ("OkeyCarryTest2", false)] {
        let r = running(class);
        let pair = Pair::open(&r);
        let held = if by_the_widget {
            pair.widget
        } else {
            pair.button
        };
        carry::press(held, middle());
        carry::moves(from_middle((1, -1)));
        pair.assert_moved((0, 0));
        carry::moves(from_middle((-60, -40)));
        pair.assert_moved((-60, -40));
        // A new mode meanwhile does not pull the button out of the hand of the user.
        test_api::with_app(|app| app.menu_command(MenuCommand::SetMode(InputMode::English)));
        pump();
        pair.assert_moved((-60, -40));
        assert_eq!(r.saved.borrow().settings.floating.position, None);
        assert_eq!(carry::release(from_middle((-60, -40))), Release::Dragged);
        pair.assert_moved((-60, -40));
        assert!(r.saved.borrow().settings.floating.position.is_some());
        // Dropped: moving the mouse means nothing any more.
        assert!(!carry::moves(from_middle((90, 90))));
        pair.assert_moved((-60, -40));
        assert!(test_api::widget_window().is_some());
        test_api::finish();
    }
}

#[test]
fn dropped_beyond_the_screen_both_come_back_the_same_way() {
    let r = running("OkeyCarryTest3");
    let pair = Pair::open(&r);
    let screen = screens()[0];
    for by in [(5_000, 5_000), (-5_000, -5_000)] {
        let before = [corner(pair.widget), corner(pair.button)];
        carry::press(pair.widget, middle());
        carry::moves(from_middle(by));
        // The mouse itself never leaves the screen.
        carry::release(middle());
        for window in [pair.widget, pair.button] {
            let r = rect(window);
            assert!(r.left >= screen.left && r.top >= screen.top);
            assert!(r.right <= screen.right && r.bottom <= screen.bottom);
        }
        let after = [corner(pair.widget), corner(pair.button)];
        let way = |i: usize| (after[i].0 - before[i].0, after[i].1 - before[i].1);
        assert_eq!(way(0), way(1), "still side by side");
    }
    test_api::finish();
}

#[test]
fn escape_or_collapsing_meanwhile_brings_them_back_and_nothing_is_remembered() {
    let r = running("OkeyCarryTest4");
    let pair = Pair::open(&r);
    carry::press(pair.widget, middle());
    carry::moves(from_middle((-60, -40)));
    key(pair.widget, WM_KEYDOWN, VK_ESCAPE);
    pair.assert_moved((0, 0));
    assert!(
        test_api::widget_window().is_some(),
        "Esc ended the drag only"
    );
    assert_eq!(carry::release(middle()), Release::Nothing);
    carry::press(pair.widget, middle());
    carry::moves(from_middle((-60, -40)));
    test_api::with_app(|app| app.widget_used(WidgetInput::Collapse));
    assert!(test_api::widget_window().is_none());
    assert_eq!(corner(pair.button), pair.start[1]);
    assert_eq!(r.saved.borrow().settings.floating.position, None);
    test_api::finish();
}

#[test]
fn a_click_on_the_ground_moves_nothing_and_the_texts_belong_to_the_ground() {
    let r = running("OkeyCarryTest5");
    let pair = Pair::open(&r);
    send(pair.widget, WM_LBUTTONDOWN, 0, 0);
    send(pair.widget, WM_LBUTTONUP, 0, 0);
    pump();
    pair.assert_moved((0, 0));
    assert!(test_api::widget_window().is_some());
    assert_eq!(r.saved.borrow().settings.floating.position, None);
    // The mouse goes through the texts to the widget, so they can be used for dragging too.
    let texts = child_ids(pair.widget);
    let is_text = |class: &str| class.eq_ignore_ascii_case("static");
    assert!(texts.iter().any(|(_, class)| is_text(class)));
    for text in with_widget(|w| w.texts()).unwrap() {
        let hit = send(text, WM_NCHITTEST, 0, 0);
        assert_eq!(hit, isize::try_from(HTTRANSPARENT).unwrap());
    }
    test_api::finish();
}

#[test]
fn without_the_button_the_widget_moves_alone_and_its_place_is_not_remembered() {
    let r = running("OkeyCarryTest6");
    test_api::with_app(|app| app.menu_command(MenuCommand::ShowFloatingButton(false)));
    let pair = Pair::open(&r);
    carry::press(pair.widget, middle());
    carry::moves(from_middle((-60, -40)));
    // Without the button it opens on the screen where the mouse is, which may be another one:
    // it is dropped there.
    let here = rect(pair.widget);
    carry::release(POINT {
        x: (here.left + here.right) / 2,
        y: (here.top + here.bottom) / 2,
    });
    assert_eq!(corner(pair.widget), moved(pair.start[0], (-60, -40)));
    assert_eq!(corner(pair.button), pair.start[1]);
    assert_eq!(r.saved.borrow().settings.floating.position, None);
    test_api::finish();
}

#[test]
fn another_window_taking_the_mouse_ends_the_drag_where_they_are() {
    let r = running("OkeyCarryTest7");
    let pair = Pair::open(&r);
    carry::press(pair.button, middle());
    assert_eq!(carry::lost(middle()), Release::Click, "hardly moved");
    pair.assert_moved((0, 0));
    carry::press(pair.button, middle());
    carry::moves(from_middle((-60, -40)));
    assert_eq!(carry::lost(from_middle((-60, -40))), Release::Dragged);
    pair.assert_moved((-60, -40));
    assert!(r.saved.borrow().settings.floating.position.is_some());
    assert!(test_api::widget_window().is_some(), "no click");
    assert_eq!(carry::lost(middle()), Release::Nothing);
    test_api::finish();
}

/// What happens after a drag to a screen with another scale, where the button gets another size.
#[test]
fn the_widget_can_be_put_beside_the_button_again() {
    let r = running("OkeyCarryTest8");
    let pair = Pair::open(&r);
    carry::press(pair.widget, middle());
    carry::moves(from_middle((-90, -70)));
    carry::cancel();
    let button = rect(pair.button);
    with_widget(|w| w.stand_beside(button)).unwrap();
    pair.assert_moved((0, 0));
    test_api::finish();
}
