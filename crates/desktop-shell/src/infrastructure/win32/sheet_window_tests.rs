//! Layout of the sheets, checked on windows that never appear.

use privacy_permissions::domain::language::Language;
use privacy_permissions::domain::permission::PermissionKind;
use privacy_permissions::domain::policy::{WELCOME, policy_text};
use windows_sys::Win32::Graphics::Gdi::MapWindowPoints;
use windows_sys::Win32::UI::WindowsAndMessaging::IsWindowVisible;

use super::*;
use crate::application::privacy_form::words;
use crate::application::text::{TextKey, permission_details, text};
use crate::domain::language::UiLanguage;

fn sheet(language: UiLanguage, reader: bool) -> SheetView {
    let kind = PermissionKind::StartupWithWindows.descriptor();
    let mut parts: Vec<_> = WELCOME
        .iter()
        .map(|p| SheetPart::Text(p.get(words(language)).to_owned()))
        .collect();
    parts.push(SheetPart::Check {
        label: format!("&{}", kind.title.get(words(language))),
        on: true,
    });
    parts.push(SheetPart::Text(permission_details(&kind, language)));
    if reader {
        parts = vec![SheetPart::Reader(policy_text(Language::Vietnamese))];
    }
    let label = |key| text(key, language);
    SheetView {
        title: "OKey test",
        parts,
        buttons: vec![
            (SheetButton::Done, label(TextKey::SheetDone)),
            (SheetButton::Leave, label(TextKey::SheetSkip)),
            (SheetButton::Policy, label(TextKey::PolicyOpen)),
        ],
        offers_update: false,
    }
}

fn area_in(parent: HWND, window: HWND) -> RECT {
    let mut rect = RECT::default();
    // SAFETY: `rect` is valid for writes and is two points in memory.
    unsafe {
        GetWindowRect(window, &mut rect);
        MapWindowPoints(null_mut(), parent, (&raw mut rect).cast(), 2);
    }
    rect
}

#[test]
fn nothing_overlaps_or_leaves_the_sheet_in_both_languages_and_at_every_scale() {
    for language in UiLanguage::ALL {
        for reader in [false, true] {
            let mut sheet = SheetWindow::open(sheet(language, reader)).unwrap();
            // SAFETY: valid window.
            assert_eq!(unsafe { IsWindowVisible(sheet.window) }, 0);
            for dpi in [96, 120, 144, 168, 96] {
                sheet.use_dpi(dpi);
                let client = {
                    let mut rect = RECT::default();
                    // SAFETY: `rect` is valid for writes.
                    unsafe { GetClientRect(sheet.window, &mut rect) };
                    rect
                };
                let controls = sheet.parts.iter().chain(&sheet.buttons);
                let areas: Vec<_> = controls.map(|w| area_in(sheet.window, *w)).collect();
                for (i, a) in areas.iter().enumerate() {
                    assert!(a.left >= 0 && a.top >= 0 && a.bottom > a.top);
                    assert!(
                        a.right <= client.right && a.bottom <= client.bottom,
                        "part {i} at {dpi} dpi, {language:?}"
                    );
                    for b in areas.iter().skip(i + 1) {
                        let apart = a.right <= b.left || a.bottom <= b.top;
                        assert!(apart, "part {i} at {dpi} dpi, {language:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn the_check_box_is_read_when_a_button_is_pressed() {
    let sheet = SheetWindow::open(sheet(UiLanguage::English, false)).unwrap();
    let pressed = |id| sheet.pressed(id);
    assert_eq!(pressed(ID_DONE), Some((SheetButton::Done, vec![true])));
    let check = sheet.first_part().unwrap();
    set_check(check, false);
    assert_eq!(pressed(ID_LEAVE), Some((SheetButton::Leave, vec![false])));
    assert_eq!(pressed(ID_ALLOW), None, "not a button of this sheet");
    assert_eq!(pressed(ID_PART), None);
}

#[test]
fn the_mouse_becomes_a_hand_on_everything_to_press() {
    use crate::infrastructure::win32::test_picture::is_hand_on;
    let sheet = SheetWindow::open(sheet(UiLanguage::Vietnamese, false)).unwrap();
    let hand = |control: HWND| is_hand_on(sheet.window, control);
    let checks: Vec<_> = sheet.check_boxes().collect();
    assert!(!checks.is_empty() && checks.iter().all(|c| hand(*c)));
    assert!(sheet.buttons.iter().all(|b| hand(*b)));
    let texts = sheet.parts.iter().filter(|p| !checks.contains(p));
    assert_eq!(texts.filter(|t| hand(**t)).count(), 0);
}

#[test]
fn what_is_checked_stands_out() {
    use crate::domain::ui_style::UiStyle;
    use crate::infrastructure::win32::paint::{Colors, is_high_contrast, use_style};
    use crate::infrastructure::win32::test_picture::{area_in, picture_of, use_current_controls};
    use_current_controls();
    let (standard, pencil) = (UiStyle::Standard, UiStyle::Pencil);
    for (style, reader, name) in [
        (standard, false, "cua-so-hoi"),
        (standard, true, "cua-so-doc"),
        (pencil, false, "but-chi-cua-so-hoi"),
        (pencil, true, "but-chi-cua-so-doc"),
    ] {
        use_style(style);
        let window = SheetWindow::open(sheet(UiLanguage::Vietnamese, reader)).unwrap();
        for check in window.check_boxes() {
            set_check(check, true);
        }
        let picture = picture_of(window.window);
        picture.keep(name);
        if is_high_contrast() {
            continue;
        }
        for check in window.check_boxes() {
            let mut square = area_in(window.window, check);
            square.right = square.left + window.theme.font.scale(16);
            let share = picture.share(square, Colors::now().chosen);
            // The pencil goes around the box twice, and the mark is dark.
            let enough = if style == pencil { 10 } else { 30 };
            assert!(share > enough, "{style:?}: {share}");
        }
    }
}

#[test]
fn only_the_button_that_downloads_a_new_version_stands_out() {
    use crate::domain::ui_style::UiStyle;
    use crate::infrastructure::win32::paint::{Colors, is_high_contrast, use_style};
    use crate::infrastructure::win32::test_picture::{area_in, picture_of, use_current_controls};
    use_current_controls();
    if is_high_contrast() {
        return;
    }
    for (style, offers_update, name) in [
        (UiStyle::Standard, true, "cap-nhat-ban-moi"),
        (UiStyle::Pencil, true, "but-chi-cap-nhat-ban-moi"),
        // A question about a permission: all answers look alike.
        (UiStyle::Standard, false, "cap-nhat-cau-hoi"),
    ] {
        use_style(style);
        let label = |key| text(key, UiLanguage::Vietnamese);
        let view = SheetView {
            title: "OKey test",
            parts: vec![SheetPart::Reader("- Ví dụ".to_owned())],
            buttons: vec![
                (SheetButton::Allow, label(TextKey::UpdateStart)),
                (SheetButton::Leave, label(TextKey::UpdateLater)),
                (SheetButton::Skip, label(TextKey::UpdateSkip)),
            ],
            offers_update,
        };
        let window = SheetWindow::open(view).unwrap();
        let picture = picture_of(window.window);
        picture.keep(name);
        for (i, button) in window.buttons.iter().enumerate() {
            let share = picture.share(area_in(window.window, *button), Colors::now().chosen);
            let stands_out = offers_update && i == 0;
            // The pencil fills with strokes, not with one color.
            let enough = if style == UiStyle::Pencil { 10 } else { 25 };
            assert_eq!(share > enough, stands_out, "{name}, button {i}: {share}");
        }
    }
}
