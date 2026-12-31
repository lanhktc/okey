//! Placement and message checks that need no visible window.

use windows_sys::Win32::UI::Controls::{LVN_ENDLABELEDITW, NMLVDISPINFOW};

use super::*;
use crate::application::countdown::TimerBadge;
use crate::application::text::{TextKey, text};
use crate::application::widget::WidgetLabels;
use crate::domain::language::UiLanguage;
use crate::domain::ui_style::UiStyle;

#[test]
fn a_notification_from_outside_this_stack_is_not_read() {
    for forged in [0, 1, 0x1234, isize::MAX, isize::MIN, -1] {
        assert_eq!(read_notification(forged), None);
    }
    // Memory of this process, but not of this stack.
    let heap = Box::new(NMLVDISPINFOW::default());
    assert_eq!(read_notification((&raw const *heap) as LPARAM), None);
    let mut own = NMLVDISPINFOW::default();
    own.hdr.code = LVN_ENDLABELEDITW;
    own.item.iItem = 3;
    assert_eq!(
        read_notification((&raw const own) as LPARAM),
        Some(GridEvent::RenameEnds {
            item: 3,
            accepted: false
        })
    );
}

#[test]
fn the_frame_of_windows_is_there_exactly_when_the_corners_are_not_round() {
    let view = WidgetView {
        labels: WidgetLabels::new(UiLanguage::Vietnamese, UiStyle::Standard),
        version: "0.1.0",
        clock: None,
        timer: None,
        page: None,
        method: Some(InputMethod::Vni),
        shortcuts: Vec::new(),
        can_add: true,
        hint: None,
        message: None,
    };
    let widget = WidgetWindow::open(view, None).unwrap();
    let is_round = !is_high_contrast() && round_corners(widget.window);
    let (mut client, mut whole) = (RECT::default(), RECT::default());
    // SAFETY: both are valid for writes; valid window.
    let style = unsafe {
        GetClientRect(widget.window, &mut client);
        GetWindowRect(widget.window, &mut whole);
        windows_sys::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(widget.window, GWL_STYLE)
    };
    let has_border = style & WS_BORDER as isize != 0;
    assert_eq!(has_border, !is_round);
    let frame = (whole.right - whole.left) - client.right;
    assert_eq!(frame, if is_round { 0 } else { 2 });
}

/// The longest dates: long names, two digits everywhere, a leap month.
fn long_words(language: UiLanguage) -> Vec<crate::application::clock::ClockWords> {
    use crate::application::clock::{ClockTime, clock_words};
    let day = |(year, month, day), weekday| ClockTime {
        year,
        month,
        day,
        weekday,
        hour: 20,
        minute: 58,
        second: 0,
        millisecond: 0,
    };
    let days = [day((2033, 12, 28), 3), day((2025, 8, 20), 3)];
    days.iter().map(|d| clock_words(d, language)).collect()
}

/// Every date is there in full, whatever the countdown beside it says.
fn dates_fit(widget: &WidgetWindow, language: UiLanguage, dpi: u32) {
    use crate::infrastructure::win32::theme::TimerFace;
    let labels = WidgetLabels::new(language, UiStyle::Standard);
    let face = |text: &str, is_over| TimerFace {
        text: text.to_owned(),
        is_set: true,
        is_over,
    };
    for words in long_words(language) {
        let timers = [
            None,
            Some(face("59:59", false)),
            Some(face("9:59:59", false)),
            Some(face("99:59:59", false)),
            Some(face(labels.time_up, true)),
        ];
        for timer in timers {
            let with = timer.as_ref().map(|t| t.text.clone());
            let card = TodayCard {
                room: widget.dates_room(),
                open: None,
                timer,
            };
            let clock = widget.clock.handle();
            widget.theme.show_today(clock, words.clone(), "", card);
            assert!(
                !widget.theme.dates_are_cut(),
                "{words:?} beside {with:?} at {dpi} dpi"
            );
        }
    }
}

#[test]
fn nothing_overlaps_or_leaves_the_widget_in_both_languages_and_at_every_scale() {
    use crate::application::widget::ShortcutView;
    use crate::infrastructure::win32::test_picture::area_in;
    for language in UiLanguage::ALL {
        for (has_message, has_clock, has_timer) in [
            (false, true, true),
            (true, true, false),
            (true, false, false),
        ] {
            let view = WidgetView {
                labels: WidgetLabels::new(language, UiStyle::Standard),
                version: "10.20.30",
                clock: has_clock.then_some(language),
                timer: has_timer.then_some(TimerBadge::Idle),
                page: None,
                method: Some(InputMethod::Vni),
                shortcuts: Vec::<ShortcutView>::new(),
                can_add: true,
                hint: Some(text(TextKey::WidgetEmpty, language)),
                message: has_message.then(|| "x".repeat(80)),
            };
            let mut widget = WidgetWindow::open(view, None).unwrap();
            // Drops are not part of this.
            widget.drop_area = None;
            for dpi in [96, 120, 144, 192, 96] {
                widget.use_dpi(dpi);
                let mut client = RECT::default();
                // SAFETY: `client` is valid for writes.
                unsafe { GetClientRect(widget.window, &mut client) };
                for (i, (choice, _)) in widget.choices.iter().enumerate() {
                    let needed = widget.theme.width(&text_of(*choice), ButtonLook::Mode);
                    let room = area_in(widget.window, *choice);
                    let room = room.right - room.left;
                    assert!(room >= needed, "{i} is cut at {dpi} dpi, {language:?}");
                }
                let controls = [
                    widget.clock.handle(),
                    widget.choices[0].0,
                    widget.choices[1].0,
                    widget.choices[2].0,
                    widget.board.grid.handle(),
                    widget.message,
                    widget.settings,
                    widget.text_tools,
                    widget.switch_style,
                    widget.collapse,
                    widget.version,
                ];
                // Even a long version is there in full, with the mark beside it.
                let s = |length| widget.theme.font.scale(length);
                let words = widget.theme.width("v10.20.30", ButtonLook::Home) - s(16 + 6 + 18);
                let room = area_in(widget.window, widget.version);
                let seen = room.right - room.left - s(16 + 2);
                assert!(seen >= words, "cut at {dpi} dpi: {seen} for {words}");
                if has_clock {
                    dates_fit(&widget, language, dpi);
                    widget.tell_time();
                }
                let parts = controls.map(|w| (text_of(w), area_in(widget.window, w)));
                for (i, (name, a)) in parts.iter().enumerate() {
                    let context = format!("{name:?} at {dpi} dpi, {language:?}");
                    assert!(a.left >= 0 && a.top >= 0, "{context}");
                    assert!(
                        a.right <= client.right && a.bottom <= client.bottom,
                        "{context}"
                    );
                    for (other, b) in parts.iter().skip(i + 1) {
                        let apart = a.right <= b.left
                            || b.right <= a.left
                            || a.bottom <= b.top
                            || b.bottom <= a.top;
                        assert!(apart, "{context} covers {other:?}");
                    }
                }
            }
        }
    }
}
