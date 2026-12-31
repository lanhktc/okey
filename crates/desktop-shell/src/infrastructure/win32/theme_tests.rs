//! What is chosen must stand out: checked on pictures drawn into memory.

use windows_sys::Win32::Graphics::Gdi::{
    GGI_MARK_NONEXISTING_GLYPHS, GetGlyphIndicesW, SelectObject,
};

use super::*;
use crate::infrastructure::win32::controls::Area;
use crate::infrastructure::win32::paint::rgb;
use crate::infrastructure::win32::test_picture::{Picture, drawn};

const WHOLE: RECT = RECT {
    left: 0,
    top: 0,
    right: 120,
    bottom: 32,
};

/// The inside of a button, clear of its corners and its shadow.
const MIDDLE: RECT = RECT {
    left: 8,
    top: 6,
    right: 112,
    bottom: 24,
};

fn colors() -> Colors {
    Colors::now()
}

fn painted(look: ButtonLook, state: ButtonState) -> Picture {
    let normal = Font::new(96);
    let button = Button {
        look,
        state,
        text: "Tiếng &Việt".into(),
        normal: normal.handle(),
        ground: colors().face,
    };
    drawn(WHOLE.right, WHOLE.bottom, |dc| {
        button.paint(dc, WHOLE, &Fonts::new(96));
    })
}

fn on() -> ButtonState {
    ButtonState {
        on: true,
        ..ButtonState::default()
    }
}

#[test]
fn what_is_chosen_is_filled_and_surfaces_have_shadows() {
    if is_high_contrast() {
        return;
    }
    let c = colors();
    for look in [ButtonLook::Choice, ButtonLook::Mode] {
        let chosen = painted(look, on());
        assert!(chosen.share(MIDDLE, c.accent) > 60);
        let other = painted(look, ButtonState::default());
        assert!(other.share(MIDDLE, c.paper) > 60);
        // Something is written in both.
        assert!(chosen.share(MIDDLE, c.accent) < 95 && other.share(MIDDLE, c.paper) < 95);
    }
    let pressed = ButtonState {
        pressed: true,
        ..on()
    };
    assert!(painted(ButtonLook::Choice, pressed).share(MIDDLE, c.deep) > 60);
    let hot = ButtonState {
        hot: true,
        ..ButtonState::default()
    };
    let action = ButtonLook::Action(None);
    let at_rest = painted(action, ButtonState::default());
    let lifted = painted(action, hot);
    assert!(at_rest.share(MIDDLE, c.paper) > 60 && lifted.share(MIDDLE, c.paper) > 60);
    let below = (60, WHOLE.bottom - 2);
    let shadow = |p: &Picture| p.at(below.0, below.1) & 0xFF;
    assert!(
        shadow(&lifted) < shadow(&at_rest),
        "it seems to come nearer"
    );
    assert!(shadow(&at_rest) < c.face & 0xFF, "a shadow at rest too");
    let held = ButtonState {
        pressed: true,
        ..hot
    };
    let held = painted(action, held);
    assert!(held.share(MIDDLE, c.lit) > 60);
    assert_eq!(held.at(below.0, below.1), c.face, "pressed down: no shadow");
    let disabled = ButtonState {
        disabled: true,
        ..ButtonState::default()
    };
    let off = painted(ButtonLook::Action(Some(icon::ADD)), disabled);
    assert!(off.share(MIDDLE, c.face) > 60);
    let both = ButtonState {
        disabled: true,
        ..on()
    };
    assert!(painted(ButtonLook::Choice, both).share(MIDDLE, c.off) > 60);
}

#[test]
fn the_lunar_date_of_the_chosen_day_is_bold() {
    if is_high_contrast() {
        return;
    }
    let day = DayView {
        solar: 8,
        lunar: "30".to_owned(),
        name: String::new(),
        in_month: true,
        is_today: false,
        is_sunday: false,
        is_marked: false,
    };
    let whole = RECT {
        left: 0,
        top: 0,
        right: 56,
        bottom: 34,
    };
    // How much ink its letters take, whatever the colors are.
    let ink = |state, letters: COLORREF, ground: COLORREF| {
        let fonts = Fonts::new(96);
        let picture = drawn(whole.right, whole.bottom, |dc| {
            draw_day(dc, whole, (&day, state), fonts.bold.handle(), &fonts);
        });
        let green = |color: u32| f64::from((color >> 8) & 0xFF);
        let part = |x, y| (green(picture.at(x, y)) - green(ground)).abs();
        let all: f64 = (31..50)
            .flat_map(|x| (8..28).map(move |y| (x, y)))
            .map(|(x, y)| part(x, y))
            .sum();
        all / (green(letters) - green(ground)).abs()
    };
    let c = colors();
    let chosen = ink(on(), c.on_chosen, c.accent);
    let other = ink(ButtonState::default(), c.quiet, c.paper);
    assert!(chosen > 1.3 * other, "{chosen} and {other}");
}

#[test]
fn in_high_contrast_windows_draws_the_buttons() {
    use windows_sys::Win32::UI::Controls::{CDDS_POSTPAINT, CDDS_PREERASE};
    assert!(is_painted_here(CDDS_PREPAINT, false));
    assert!(!is_painted_here(CDDS_PREPAINT, true));
    for stage in [CDDS_PREERASE, CDDS_POSTPAINT] {
        assert!(!is_painted_here(stage, false));
    }
}

#[test]
fn the_keyboard_and_the_corners_are_visible() {
    let c = colors();
    let focus = ButtonState {
        focus: true,
        ..on()
    };
    assert_eq!(painted(ButtonLook::Choice, focus).at(30, 3), c.on_chosen);
    assert_eq!(painted(ButtonLook::Choice, on()).at(30, 3), c.accent);
    // Round at both ends, with the ground beside it: the next value is another block.
    let picture = painted(ButtonLook::Choice, on());
    assert_ne!(picture.at(2, 1), c.accent);
    assert_ne!(picture.at(WHOLE.right - 3, 1), c.accent);
    let above = picture.at(60, 0) & 0xFF;
    assert!(
        above.abs_diff(c.face & 0xFF) < 8,
        "only a trace of its shadow"
    );
}

#[test]
fn a_box_to_check_differs_in_more_than_color() {
    let c = colors();
    let square = RECT {
        left: 0,
        top: 8,
        right: 16,
        bottom: 24,
    };
    let checked = painted(ButtonLook::Check, on());
    assert!(checked.share(square, c.accent) > 30);
    let inner = inset(square, 3);
    let left = 100 - checked.share(inner, c.accent);
    assert!((10..90).contains(&left), "with a mark: {left}%");
    let free = painted(ButtonLook::Check, ButtonState::default());
    assert!(free.share(square, c.paper) > 60);
    let disabled = ButtonState {
        disabled: true,
        focus: true,
        ..on()
    };
    assert!(painted(ButtonLook::Check, disabled).share(square, c.off) > 30);
}

/// How well two colors can be told apart (WCAG 2, 1–21).
fn contrast(a: u32, b: u32) -> f64 {
    let light = |color: u32| {
        let part = |shift: u32| {
            let v = f64::from((color >> shift) & 0xFF) / 255.0;
            if v <= 0.040_45 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * part(0) + 0.7152 * part(8) + 0.0722 * part(16)
    };
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[test]
fn a_version_and_its_mark_are_both_there_when_the_room_gets_small() {
    let s = |length| length;
    let text = 40;
    assert_eq!(room_of_home(90, text, s), (11, 6), "as always");
    assert_eq!(room_of_home(75, text, s), (11, 6));
    assert_eq!(room_of_home(70, text, s), (4, 6), "closer to the edges");
    assert_eq!(room_of_home(62, text, s), (0, 6));
    assert_eq!(room_of_home(59, text, s), (0, 3), "closer to each other");
}

#[test]
fn texts_and_borders_can_be_told_from_what_is_behind_them() {
    if is_high_contrast() {
        return;
    }
    let c = colors();
    for (text, behind) in [
        (c.on_chosen, c.accent),
        (c.on_chosen, c.deep),
        (c.ink, c.paper),
        (c.ink, c.lit),
        (c.quiet, c.face),
        (c.quiet, c.paper),
        (c.accent, c.paper),
    ] {
        assert!(contrast(text, behind) >= 4.5, "{text:06x} on {behind:06x}");
    }
    for behind in [c.paper, c.face] {
        assert!(contrast(c.line, behind) >= 3.0, "border on {behind:06x}");
    }
    assert_eq!(c.accent, rgb(0x15, 0x65, 0xC0), "the blue of the logo");
}

#[test]
fn every_icon_exists_in_the_icon_font_of_this_windows() {
    let font = Font::icons(96, 16).expect("Windows 10 and later have one");
    let all = [
        icon::ADD,
        icon::BOARD,
        icon::CHARACTERS,
        icon::CHECK,
        icon::CLOSE,
        icon::COLLAPSE,
        icon::COPY,
        icon::DELETE,
        icon::EXPORT,
        icon::IMPORT,
        icon::KEYBOARD,
        icon::MACROS,
        icon::PASTE,
        icon::PRIVACY,
        icon::SAVE,
        icon::SETTINGS,
        icon::SWITCH,
        icon::WINDOWS,
    ];
    let units: Vec<u16> = all.iter().map(|c| u16::try_from(*c).unwrap()).collect();
    for name in Font::installed_icon_fonts() {
        let mut found = vec![0_u16; units.len()];
        let font = Font::named(name, 96, 16).unwrap();
        drawn(1, 1, |dc| {
            // SAFETY: both hold the same number of units; the previous font is selected again.
            unsafe {
                let previous = SelectObject(dc, font.handle());
                let length = i32::try_from(units.len()).unwrap();
                let flags = GGI_MARK_NONEXISTING_GLYPHS;
                GetGlyphIndicesW(dc, units.as_ptr(), length, found.as_mut_ptr(), flags);
                SelectObject(dc, previous);
            }
        });
        for (icon, glyph) in all.iter().zip(found) {
            assert_ne!(glyph, 0xFFFF, "{:04X} in {name}", u32::from(*icon));
        }
    }
    drop(font);
}

#[test]
fn a_theme_is_forgotten_with_its_window() {
    let window = std::ptr::without_provenance_mut(0x10);
    let control = std::ptr::without_provenance_mut(0x20);
    let theme = Theme::new(window, 96);
    assert!(theme.dress(control, Look::Button(ButtonLook::Choice)));
    assert!(
        !theme.dress(control, Look::Button(ButtonLook::Choice)),
        "nothing new"
    );
    assert!(dressed(window, control).is_some());
    theme.undress(control);
    assert!(dressed(window, control).is_none());
    theme.dress(control, Look::Button(ButtonLook::Choice));
    drop(theme);
    assert!(dressed(window, control).is_none());
    assert!(!draws_ground(window, 0), "Windows does it");
    // Messages with a forged pointer.
    assert_eq!(paints(window, 0x1234), None);
    assert!(!draws_item(window, 0x1234));
    assert_eq!(colors_text(window, 0, 0x20), None);
}

/// A window with a text, a list and a box to read, each in its frame.
#[test]
fn the_window_draws_a_frame_around_what_has_none() {
    use windows_sys::Win32::UI::WindowsAndMessaging::WS_POPUP;
    let window = {
        let (parent, menu, more) = (std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null());
        let class = crate::infrastructure::win32::wide("STATIC");
        let (name, size) = (class.as_ptr(), 200);
        // SAFETY: NUL-terminated name that outlives the call; a window without a frame.
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::CreateWindowExW(
                0, name, name, WS_POPUP, 0, 0, size, size, parent, menu, parent, more,
            )
        }
    };
    assert!(!window.is_null());
    let mut theme = Theme::new(window, 96);
    let c = colors();
    let at = |y| Area {
        x: 20,
        y,
        width: 160,
        height: 40,
    };
    let looks = [FieldLook::Input, FieldLook::ReadOnly, FieldLook::Card];
    let ids = [(); 3]
        .map(|()| crate::infrastructure::win32::controls::create(window, "STATIC", "", 0, 0));
    for ((control, look), y) in ids.into_iter().zip(looks).zip([10, 70, 130]) {
        theme.place_field(control, at(y), look, Inside::Text);
    }
    let ground = || drawn(200, 200, |dc| assert!(draws_ground(window, dc as WPARAM)));
    let picture = ground();
    assert_eq!(picture.at(2, 2), c.face);
    assert_eq!(picture.at(100, 30), c.paper);
    assert_eq!(picture.at(100, 150), c.paper);
    if c.shadows {
        assert_eq!(picture.at(100, 90), c.face, "to read only");
        assert_eq!(picture.at(100, 10), c.line, "the edge tells the place");
        assert_eq!(picture.at(100, 70), c.soft);
        assert_ne!(picture.at(100, 171), c.face, "a shadow below the list");
    }
    assert_ne!(picture.at(20, 10), c.line, "round");
    // Colors of what Windows draws inside.
    for (control, color) in ids.into_iter().zip([c.paper, c.face, c.face]) {
        drawn(4, 4, |dc| {
            assert!(colors_text(window, dc as WPARAM, control as LPARAM).is_some());
            // SAFETY: valid device context of this thread.
            let back = unsafe { windows_sys::Win32::Graphics::Gdi::GetBkColor(dc) };
            assert_eq!(back, color);
        });
    }
    // A click beside the text, but inside its frame.
    assert!(frame_clicked(window, 22 | 30 << 16));
    assert!(!frame_clicked(window, 5 | 30 << 16) && !frame_clicked(window, -1));
    theme.undress(ids[0]);
    assert_eq!(ground().at(100, 30), c.face, "gone with its control");
    let _old = theme.use_dpi(192);
    drop(theme);
    // SAFETY: created above, destroyed once.
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(window) };
}

#[test]
fn a_button_on_a_card_is_seen_as_one_and_answers_the_mouse() {
    if is_high_contrast() {
        return;
    }
    let share = |look, state, color| painted(look, state).share(MIDDLE, color);
    let (rest, open) = (
        ButtonLook::Tint(icon::SWITCH, false),
        ButtonLook::Tint(icon::SWITCH, true),
    );
    let quiet = ButtonState::default();
    let hot = ButtonState { hot: true, ..quiet };
    let pressed = ButtonState {
        pressed: true,
        ..hot
    };
    let focus = ButtonState {
        focus: true,
        ..quiet
    };
    assert!(share(rest, quiet, colors().lit) > 40);
    assert!(share(rest, hot, colors().track) > 40);
    assert!(share(rest, pressed, colors().soft) > 40);
    // Its edge tells that what it opens is there, or where the keyboard is.
    let edge = |look, state| painted(look, state).at(60, 1);
    assert_ne!(edge(rest, quiet), edge(open, quiet));
    assert_eq!(edge(open, quiet), colors().accent);
    assert_eq!(edge(rest, focus), colors().ink);
    // Only an icon: nothing around it until the mouse is there.
    let close = ButtonLook::Flat(icon::CLOSE);
    assert!(share(close, quiet, colors().face) > 40);
    assert!(share(close, hot, colors().track) > 40);
}
