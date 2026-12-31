//! The button on a window that never appears.

use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetForegroundWindow, GetWindowLongPtrW, IsWindowVisible, RealGetWindowClassW,
    SendMessageW,
};

use super::*;
use crate::domain::floating::ButtonPosition;
use crate::infrastructure::win32::controls::text_of;
use crate::infrastructure::win32::test_picture::drawn;

const LABELS: [TypingLabel; 4] = [
    TypingLabel {
        text: "Telex",
        is_warning: false,
    },
    TypingLabel {
        text: "VNI",
        is_warning: false,
    },
    TypingLabel {
        text: "TCVN3",
        is_warning: true,
    },
    TypingLabel {
        text: "VNI Win",
        is_warning: true,
    },
];

/// A button on a screen of this scale.
fn place(dpi: u32, has_label: bool) -> ButtonPlace {
    let screen = Screen {
        left: 0,
        top: 0,
        right: 4000,
        bottom: 3000,
        dpi,
    };
    place_labelled(None, &[screen], has_label).unwrap()
}

fn view(visible: bool, glyph: TrayGlyph) -> ButtonView {
    ButtonView {
        visible,
        glyph,
        label: None,
        name: String::from("OKey — Tiếng Việt"),
        position: None,
    }
}

#[test]
fn it_never_accepts_activation_and_is_a_button_for_screen_readers() {
    // SAFETY: no arguments.
    let before = unsafe { GetForegroundWindow() };
    let mut button = FloatingButton::new(false).unwrap();
    button.show(view(true, TrayGlyph::Vietnamese));
    let window = button.handle();
    // SAFETY: valid window; shared cursor of Windows.
    let (shape, hand) = unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GCLP_HCURSOR, GetClassLongPtrW, IDC_HAND,
        };
        let shape = GetClassLongPtrW(window, GCLP_HCURSOR);
        (shape, LoadCursorW(null_mut(), IDC_HAND) as usize)
    };
    assert_eq!(shape, hand, "it looks as if it could be clicked");
    let mut class = [0_u16; 32];
    // SAFETY: valid window; `class` is valid for 32 units.
    unsafe {
        let style = GetWindowLongPtrW(window, GWL_EXSTYLE);
        for needed in [
            WS_EX_NOACTIVATE,
            WS_EX_TOPMOST,
            WS_EX_TOOLWINDOW,
            WS_EX_LAYERED,
        ] {
            assert_ne!(style & isize::try_from(needed).unwrap(), 0);
        }
        assert_eq!(SendMessageW(window, WM_MOUSEACTIVATE, 0, 0), 3);
        let n = RealGetWindowClassW(window, class.as_mut_ptr(), 32);
        let name = String::from_utf16_lossy(&class[..usize::try_from(n).unwrap()]);
        assert_eq!(name, "Button", "what accessibility tools see");
        assert_eq!(IsWindowVisible(window), 0, "tests show nothing");
        assert_ne!(GetForegroundWindow(), window);
    }
    let _whatever_the_user_does_meanwhile = before;
    assert_eq!(text_of(window), "OKey — Tiếng Việt");
    assert!(button.area().is_some());
    button.show(view(false, TrayGlyph::English));
    assert!(button.area().is_none());
}

#[test]
fn it_is_placed_inside_a_screen_with_the_size_for_its_scale() {
    let list = screens();
    assert!(!list.is_empty());
    let mut button = FloatingButton::new(false).unwrap();
    button.show(view(true, TrayGlyph::Failed));
    let area = button.area().unwrap();
    let first = list[0];
    assert!(area.left >= first.left && area.right <= first.right);
    assert!(area.top >= first.top && area.bottom <= first.bottom);
    assert_eq!(area.right - area.left, first.scale(44));
}

#[test]
fn a_drag_starts_after_a_few_pixels_and_a_button_left_outside_comes_back() {
    let mut button = FloatingButton::new(false).unwrap();
    let first = screens()[0];
    let far = ButtonPosition {
        screen: 0,
        x: 10_000,
        y: 10_000,
    };
    let in_corner = ButtonView {
        position: Some(far),
        ..view(true, TrayGlyph::Vietnamese)
    };
    button.show(in_corner.clone());
    let home = corner(button.handle());
    carry::press(button.handle(), POINT { x: 500, y: 500 });
    carry::moves(POINT { x: 501, y: 499 });
    assert_eq!(corner(button.handle()), home, "still a click");
    carry::moves(POINT { x: 540, y: 540 });
    assert_eq!(corner(button.handle()), (home.0 + 40, home.1 + 40));
    // A new mode meanwhile does not pull it out of the hand of the user.
    button.show(ButtonView {
        glyph: TrayGlyph::English,
        ..in_corner.clone()
    });
    assert_eq!(corner(button.handle()), (home.0 + 40, home.1 + 40));
    // Dropped beyond the corner: same stored place as before, but it must come back.
    assert_eq!(carry::release(POINT { x: 540, y: 540 }), Release::Dragged);
    assert_eq!(corner(button.handle()), home);
    button.show(ButtonView {
        glyph: TrayGlyph::English,
        ..in_corner
    });
    assert_eq!(corner(button.handle()), home);
    assert!(home.0 + first.scale(44) <= first.right);
}

#[test]
fn a_label_lies_under_the_sign_and_every_text_fits_at_every_scale() {
    for dpi in [96, 120, 144, 192, 288] {
        let place = place(dpi, true);
        let row_length = usize::try_from(place.side).unwrap();
        let plain = picture(
            TrayGlyph::Vietnamese,
            None,
            self::place(dpi, false),
            UiStyle::Standard,
        );
        assert_eq!(plain.len(), row_length * row_length);
        let pictures =
            LABELS.map(|l| picture(TrayGlyph::Vietnamese, Some(l), place, UiStyle::Standard));
        for (label, pixels) in LABELS.iter().zip(&pictures) {
            let height = usize::try_from(place.height()).unwrap();
            assert_eq!(pixels.len(), row_length * height);
            // The disc above the label is the same: the sign keeps its size.
            let above = height - usize::try_from(length(LABEL_HEIGHT, dpi)).unwrap();
            assert_eq!(pixels[..above * row_length], plain[..above * row_length]);
            // Nothing is cut off: the text leaves the margin inside the edge free.
            let screen = drawn(1, 1, |dc| {
                let (font, width) = label_font(dc, label.text, place);
                assert!(width <= place.side);
                let text = text_width(dc, font.handle(), label.text);
                assert!(
                    text + 2 * length(4, dpi) <= width,
                    "{} at {dpi}",
                    label.text
                );
            });
            assert_eq!(screen.width, 1);
            // The middle of the label takes clicks like the disc: a pixel that is not
            // transparent belongs to the window.
            let label_rows = &pixels[above * row_length..];
            let middle = label_rows
                .chunks(row_length)
                .nth(label_rows.len() / row_length / 2);
            assert_eq!(middle.unwrap()[row_length / 2] >> 24, 255);
            // Only a legacy character set has the warning color as its surface.
            let orange = label_rows.iter().filter(|p| **p == 0xFFC2_4A00).count();
            assert_eq!(orange * 5 > label_rows.len(), label.is_warning);
            assert_eq!(orange == 0, !label.is_warning);
            for p in pixels {
                let alpha = p >> 24;
                assert!([16, 8, 0].iter().all(|s| (p >> s) & 0xFF <= alpha));
            }
            // Round ends: the lower corners belong to the window below.
            assert_eq!(pixels[(height - 1) * row_length], 0);
            assert_eq!(pixels.last(), Some(&0));
        }
        for (i, a) in pictures.iter().enumerate() {
            assert!(pictures.iter().skip(i + 1).all(|b| a != b));
        }
    }
}

#[test]
fn the_window_grows_for_the_label_and_shrinks_without_it() {
    let mut button = FloatingButton::new(false).unwrap();
    let scale = |v| screens()[0].scale(v);
    let labelled = ButtonView {
        label: Some(LABELS[0]),
        name: String::from("OKey — Tiếng Việt · Telex · Unicode"),
        ..view(true, TrayGlyph::Vietnamese)
    };
    button.show(labelled.clone());
    let area = button.area().unwrap();
    assert_eq!(area.right - area.left, scale(44));
    assert_eq!(area.bottom - area.top, scale(44) + scale(10));
    assert_eq!(
        text_of(button.handle()),
        "OKey — Tiếng Việt · Telex · Unicode"
    );
    // Another label: only the picture changes, not the place.
    button.show(ButtonView {
        label: Some(LABELS[3]),
        ..labelled
    });
    let again = button.area().unwrap();
    assert_eq!((again.left, again.top), (area.left, area.top));
    button.show(view(true, TrayGlyph::English));
    let plain = button.area().unwrap();
    assert_eq!((plain.left, plain.top), (area.left, area.top));
    assert_eq!(plain.bottom - plain.top, scale(44));
}

#[test]
fn pictures_of_the_button_for_a_person_to_look_at() {
    use crate::infrastructure::win32::paint::fill;
    use windows_sys::Win32::Graphics::Gdi::SetPixelV;
    let states = LABELS
        .map(|l| (TrayGlyph::Vietnamese, Some(l)))
        .into_iter()
        .chain([
            (TrayGlyph::English, None),
            (TrayGlyph::Unsupported, None),
            (TrayGlyph::Failed, None),
        ]);
    let states: Vec<_> = states.collect();
    let looks = [
        (UiStyle::Standard, "nut-noi"),
        (UiStyle::Pencil, "nut-noi-but-chi"),
    ];
    for (dpi, (style, name)) in [96, 192].into_iter().flat_map(|d| looks.map(|l| (d, l))) {
        let step = place(dpi, true).height() + length(12, dpi);
        let columns = i32::try_from(states.len()).unwrap();
        let backgrounds = [
            rgb(0xFF, 0xFF, 0xFF),
            rgb(0x20, 0x20, 0x20),
            rgb(0x15, 0x65, 0xC0),
        ];
        let all = drawn(step * columns, step * 3, |dc| {
            for (row, background) in (0..).zip(backgrounds) {
                let line = RECT {
                    left: 0,
                    top: row * step,
                    right: step * columns,
                    bottom: (row + 1) * step,
                };
                fill(dc, line, background);
                // Windows wants 0x00BBGGRR, pictures are 0xAARRGGBB.
                let under = (background & 0xFF) << 16 | background & 0xFF00 | background >> 16;
                for (column, (glyph, label)) in (0..).zip(&states) {
                    let place = place(dpi, label.is_some());
                    let pixels = picture(*glyph, *label, place, style);
                    for (i, pixel) in (0..).zip(pixels) {
                        let color = put_over(0xFF00_0000 | under, pixel);
                        let color = rgb(
                            (color >> 16 & 0xFF) as u8,
                            (color >> 8 & 0xFF) as u8,
                            (color & 0xFF) as u8,
                        );
                        let x = column * step + length(6, dpi) + i % place.side;
                        let y = line.top + length(6, dpi) + i / place.side;
                        // SAFETY: plain values; points outside are ignored.
                        unsafe { SetPixelV(dc, x, y, color) };
                    }
                }
            }
        });
        all.keep(&format!("{name}-{dpi}"));
        let label = RECT {
            left: 0,
            top: 0,
            right: step,
            bottom: step,
        };
        assert!(all.share(label, rgb(0xFF, 0xFF, 0xFF)) < 90, "painted");
    }
}
