//! Changing the look while windows are open, with the whole host behind them. Nothing appears
//! on the screen.

use super::*;
use crate::application::countdown::{TimerInput, TimerPart};
use crate::application::month_page::MonthInput;
use crate::application::settings_form::{FieldId, FieldInput};
use crate::domain::ui_style::UiStyle;
use crate::infrastructure::win32::paint::{Colors, is_high_contrast, style_now};
use crate::infrastructure::win32::system::now;
use crate::infrastructure::win32::test_picture::{
    Picture, area_in, picture_of, use_current_controls,
};

/// The button that changes the look.
const STYLE: i32 = 24;

/// The user chooses this look.
fn choose_look(style: UiStyle) {
    let index = UiStyle::ALL.iter().position(|s| *s == style).unwrap();
    test_api::with_app(|app| {
        app.open_settings();
        app.page_selected(3);
        app.field_used(FieldId::UiStyle, FieldInput::Selected(index));
    });
    pump();
}

/// Color of the ground of the widget, beside its last row of buttons.
fn ground(picture: &Picture) -> u32 {
    picture.at(3, picture.height / 2)
}

#[test]
fn every_open_window_changes_at_once_and_back_again() {
    use_current_controls();
    if is_high_contrast() {
        return;
    }
    let r = running("OkeyStyleTest1");
    let widget = open_widget(&r);
    let standard = Colors::of_style(UiStyle::Standard);
    let pencil = Colors::of_style(UiStyle::Pencil);
    // The time in the first line changes by itself: only the board below is compared.
    let board = |p: &Picture| {
        let rows = p.height / 3..p.height;
        let all: Vec<u32> = rows
            .flat_map(|y| (0..p.width).map(move |x| (x, y)))
            .map(|(x, y)| p.at(x, y))
            .collect();
        all
    };
    let before = picture_of(widget);
    assert_eq!(ground(&before), standard.face);
    choose_look(UiStyle::Pencil);
    assert_eq!(style_now(), UiStyle::Pencil);
    let settings = test_api::settings_window().unwrap();
    let drawn = picture_of(widget);
    assert_eq!(ground(&drawn), pencil.face);
    assert_eq!(picture_of(settings).at(3, 3), pencil.face);
    // The list of shortcuts, which Windows paints, lies on the same paper.
    let grid = area_in(widget, item(widget, GRID));
    assert_eq!(drawn.at(grid.right - 20, grid.bottom - 20), pencil.paper);
    let telex = area_in(widget, item(widget, TELEX));
    let vni = area_in(widget, item(widget, VNI));
    assert!(drawn.share(telex, pencil.chosen) > 20, "chosen");
    assert_eq!(drawn.share(vni, pencil.chosen), 0, "not chosen");
    choose_look(UiStyle::Standard);
    assert!(board(&picture_of(widget)) == board(&before), "as before");
    assert_eq!(picture_of(settings).at(3, 3), standard.face);
    assert_eq!(r.saved.borrow().settings.style, UiStyle::Standard);
    test_api::finish();
}

#[test]
fn changing_the_look_often_leaves_nothing_behind() {
    let r = running("OkeyStyleTest2");
    open_widget(&r);
    let change = || {
        for style in [UiStyle::Pencil, UiStyle::Standard] {
            choose_look(style);
            picture_of(test_api::widget_window().unwrap());
        }
    };
    // SAFETY: pseudo-handle of this process, plain flags (0: GDI, 1: USER).
    let objects = || [0, 1].map(|kind| unsafe { GetGuiResources(GetCurrentProcess(), kind) });
    (0..3).for_each(|_| change());
    let before = objects();
    (0..25).for_each(|_| change());
    for (b, a) in before.iter().zip(objects()) {
        assert!(a <= b + 5, "{before:?}");
    }
    test_api::finish();
}

#[test]
fn the_button_in_the_widget_changes_the_look_with_the_mouse_and_the_keyboard() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_SPACE;
    use windows_sys::Win32::UI::WindowsAndMessaging::{WM_KEYDOWN, WM_KEYUP};
    use_current_controls();
    if is_high_contrast() {
        return;
    }
    let r = running("OkeyStyleTest5");
    let widget = open_widget(&r);
    let button = item(widget, STYLE);
    assert_eq!(text_of(button), "Đổi sang giao diện Bút chì");
    let before = area_in(widget, button);
    click(widget, STYLE);
    assert_eq!(r.saved.borrow().settings.style, UiStyle::Pencil);
    assert_eq!(text_of(button), "Đổi sang giao diện Mặc định");
    let pencil = Colors::of_style(UiStyle::Pencil);
    let picture = picture_of(widget);
    assert_eq!(ground(&picture), pencil.face);
    // Nothing moved, and there is an icon on the button.
    let area = area_in(widget, button);
    assert_eq!((area.left, area.right), (before.left, before.right));
    let inside = RECT {
        left: area.left + 6,
        top: area.top + 6,
        right: area.right - 6,
        bottom: area.bottom - 8,
    };
    let paper = picture.share(inside, pencil.paper);
    assert!((20..97).contains(&paper), "{paper}");
    assert!(test_api::widget_window().is_some(), "still open");
    let press = || {
        set_focus(button);
        key(button, WM_KEYDOWN, VK_SPACE);
        key(button, WM_KEYUP, VK_SPACE);
    };
    let is_back = || r.saved.borrow().settings.style == UiStyle::Standard;
    repeat_until(
        || {
            if !is_back() {
                press()
            }
        },
        is_back,
    );
    test_api::finish();
}

#[test]
fn a_window_with_a_text_changes_too() {
    if is_high_contrast() {
        return;
    }
    running("OkeyStyleTest4");
    test_api::with_app(|app| {
        app.open_settings();
        app.page_selected(5);
        let press = FieldInput::Pressed {
            list_index: None,
            text: String::new(),
        };
        app.field_used(FieldId::PolicyOpen, press);
    });
    pump();
    let (_, policy) = test_api::sheets();
    let policy = policy.expect("the policy is open");
    let corner = || picture_of(policy).at(2, 2);
    assert_eq!(corner(), Colors::of_style(UiStyle::Standard).face);
    choose_look(UiStyle::Pencil);
    assert_eq!(corner(), Colors::of_style(UiStyle::Pencil).face);
    test_api::finish();
}

/// Kept for a person to look at: every page of the widget.
#[test]
fn the_widget_drawn_with_a_pencil() {
    use_current_controls();
    let r = running("OkeyStyleTest3");
    let widget = open_widget(&r);
    if is_high_contrast() {
        test_api::finish();
        return;
    }
    choose_look(UiStyle::Pencil);
    drop_programs(&["notepad", "cmd", "charmap"]);
    let colors = Colors::now();
    let keep = |name: &str| {
        let picture = picture_of(widget);
        picture.keep(&format!("but-chi-{name}"));
        // Nothing of the other look is left: neither its ground nor its blue.
        let whole = RECT {
            right: picture.width,
            bottom: picture.height,
            ..RECT::default()
        };
        let other = Colors::of_style(UiStyle::Standard);
        assert_eq!(picture.share(whole, other.face), 0, "{name}");
        assert_eq!(picture.share(whole, other.accent), 0, "{name}");
        assert!(picture.share(whole, colors.paper) > 30, "{name}");
    };
    let used = |input| {
        test_api::with_app(|app| app.widget_used(input));
        pump();
    };
    keep("widget-1-loi-tat");
    used(WidgetInput::Month(MonthInput::Open(now().time)));
    keep("widget-2-lich");
    click(widget, DATES);
    keep("widget-3-doi-ngay");
    used(WidgetInput::Timer(TimerInput::Open));
    keep("widget-4-hen-gio");
    used(WidgetInput::Timer(TimerInput::Typed("999".into())));
    used(WidgetInput::Timer(TimerInput::StartTyped(now())));
    keep("widget-5-hen-gio-sai");
    used(WidgetInput::Timer(TimerInput::Start(25, now())));
    keep("widget-6-dang-dem");
    used(WidgetInput::Timer(TimerInput::Choose(TimerPart::Stopwatch)));
    used(WidgetInput::Timer(TimerInput::Toggle(now())));
    used(WidgetInput::Timer(TimerInput::Add(now())));
    keep("widget-7-bam-gio");
    test_api::finish();
}

/// Kept for a person to look at: the same pages in the standard look.
#[test]
fn the_widget_in_the_standard_look() {
    use_current_controls();
    let r = running("OkeyStyleTest6");
    let widget = open_widget(&r);
    if is_high_contrast() {
        test_api::finish();
        return;
    }
    let colors = Colors::now();
    let keep = |name: &str| {
        let picture = picture_of(widget);
        picture.keep(&format!("mac-dinh-{name}"));
        let telex = area_in(widget, item(widget, TELEX));
        assert!(picture.share(telex, colors.chosen) > 50, "{name}");
        // The buttons of the last row are blocks on the ground, without anything around them.
        let button = area_in(widget, item(widget, SETTINGS));
        let middle = (button.top + button.bottom) / 2;
        assert_eq!(picture.at(button.left + 5, middle), colors.button[0]);
        assert_eq!(picture.at(button.left + 1, middle), colors.face);
    };
    keep("widget-1-loi-tat");
    test_api::with_app(|app| app.widget_used(WidgetInput::Month(MonthInput::Open(now().time))));
    pump();
    keep("widget-2-lich");
    test_api::with_app(|app| app.widget_used(WidgetInput::Timer(TimerInput::Open)));
    pump();
    keep("widget-3-hen-gio");
    test_api::finish();
}
