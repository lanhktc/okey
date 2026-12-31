//! Layout of the settings window, checked on windows that never appear.

use privacy_permissions::application::center::{PermissionStatus, StatusNote};
use privacy_permissions::domain::permission::PermissionKind;
use typing_engine::OutputCharset;
use windows_sys::Win32::UI::WindowsAndMessaging::IsWindowVisible;

use super::*;
use crate::application::macro_form::MacroForm;
use crate::application::privacy_form::PrivacyForm;
use crate::application::settings_form::{FormContext, HotkeyTrouble, Page, fields};
use crate::application::text::{TextKey, text};
use crate::domain::language::UiLanguage;
use crate::domain::settings::{SettingChange, UserSettings};
use crate::infrastructure::win32::test_picture::{
    are_blocks, area_in, is_hand_on, picture_of, use_current_controls, while_shown,
};
use crate::infrastructure::win32::theme::GROUNDS;

/// A view with everything a page can show: lists filled, custom chord, warnings.
fn full_view(page: usize, language: UiLanguage) -> SettingsView {
    let settings = UserSettings::default()
        .with(SettingChange::AutoCapitalize(true))
        .with(SettingChange::OutputCharset(OutputCharset::Tcvn3));
    let mut chord = settings.input.toggle_chord.shortcut();
    chord.modifiers.alt = true;
    let note = text(TextKey::SaveFailed, language);
    let status = PermissionStatus {
        kind: PermissionKind::StartupWithWindows,
        on: false,
        note: Some(StatusNote::StillThere),
    };
    let privacy = PrivacyForm {
        permissions: vec![status],
        locked: vec![false],
        log: vec!["25/12/2026 09:05".into(); 20],
        note: Some(text(TextKey::GrantNotRecorded, language)),
        ..PrivacyForm::default()
    };
    let macros = MacroForm {
        lines: vec!["vn  →  Việt Nam".into(); 20],
        note: Some(text(TextKey::MacroSavedOff, language).to_owned()),
        picked: true,
        ..MacroForm::default()
    };
    let context = FormContext {
        settings: &settings,
        language,
        chord_draft: Some(chord),
        chord_error: None,
        chord_conflict: true,
        hotkey_trouble: Some(HotkeyTrouble::IsToggle),
        name_error: true,
        remembered: &[],
        other_imes: &["UniKey", "EVKey"],
        data_dir: Some(r"C:\Users\nguoi-dung\AppData\Local\OKey"),
        storage_note: Some(note),
        about: "OKey 0.1.0",
        privacy: &privacy,
        macros: &macros,
        updates: crate::application::update_text::UpdateStatus::OnClick,
    };
    SettingsView {
        title: "OKey test",
        pages_label: text(TextKey::SettingsPages, language),
        pages: Page::ALL.map(|p| text(p.title(), language)).to_vec(),
        page,
        fields: fields(Page::ALL[page], &context),
        close: text(TextKey::Close, language),
        version: "OKey 0.1.0".to_owned(),
        sponsor: None,
    }
}

#[test]
fn nothing_overlaps_or_leaves_the_window_in_both_languages_and_at_every_scale() {
    for language in UiLanguage::ALL {
        for page in 0..Page::ALL.len() {
            let mut window = SettingsWindow::open(full_view(page, language)).unwrap();
            // SAFETY: valid window.
            assert_eq!(unsafe { IsWindowVisible(window.window) }, 0);
            for dpi in [96, 120, 144, 192, 96] {
                window.use_dpi(dpi);
                let mut client = RECT::default();
                // SAFETY: `client` is valid for writes.
                unsafe { GetClientRect(window.window, &mut client) };
                let parts: Vec<_> = window
                    .fields
                    .iter()
                    .flat_map(FieldControl::all)
                    .chain([window.pages, window.close, window.version])
                    .map(|w| (text_of(w), area_in(window.window, w)))
                    .collect();
                for (i, (name, a)) in parts.iter().enumerate() {
                    assert!(
                        a.left >= 0 && a.top >= 0,
                        "{name:?} at {dpi} dpi, page {page}"
                    );
                    assert!(
                        a.right <= client.right && a.bottom <= client.bottom,
                        "{name:?} leaves the window at {dpi} dpi, page {page}, {language:?}: \
                         {} x {} in {} x {}",
                        a.right,
                        a.bottom,
                        client.right,
                        client.bottom
                    );
                    for (other, b) in parts.iter().skip(i + 1) {
                        let apart = a.right <= b.left
                            || b.right <= a.left
                            || a.bottom <= b.top
                            || b.bottom <= a.top;
                        assert!(
                            apart,
                            "{name:?} covers {other:?} at {dpi} dpi, page {page}, {language:?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn the_open_page_and_the_values_in_effect_stand_out() {
    use crate::infrastructure::win32::paint::{Colors, is_high_contrast};
    use_current_controls();
    if is_high_contrast() {
        return;
    }
    let chosen = Colors::now().chosen;
    for page in 0..Page::ALL.len() {
        let window = SettingsWindow::open(full_view(page, UiLanguage::Vietnamese)).unwrap();
        let picture = picture_of(window.window);
        picture.keep(&format!("cai-dat-{page}"));
        let pages = area_in(window.window, window.pages);
        let height = window.theme.font.scale(PAGE_HEIGHT);
        for (i, _) in Page::ALL.iter().enumerate() {
            let top = pages.top + 1 + height * i32::try_from(i).unwrap();
            let entry = RECT {
                top,
                bottom: top + height,
                ..pages
            };
            let is_filled = picture.share(entry, chosen) > 40;
            assert_eq!(is_filled, i == page, "entry {i} on page {page}");
        }
        let is_look = |c: &FieldControl| window.field_of(c.main) == Some(FieldId::UiStyle);
        let looks = window.fields.iter().position(is_look);
        for (i, control) in window.fields.iter().enumerate() {
            // Pictures of the looks are not filled when they are chosen, see `style_tests`.
            if control.rest.is_empty() || Some(i) == looks {
                continue;
            }
            for value in control.values() {
                let share = picture.share(area_in(window.window, value), chosen);
                assert_eq!(share > 40, value == control.stop());
            }
            let values: Vec<_> = control.values().collect();
            assert!(are_blocks(window.window, &picture, &values));
        }
    }
}

#[test]
fn each_look_is_shown_as_a_picture_and_the_chosen_one_is_marked() {
    use crate::domain::ui_style::UiStyle;
    use crate::infrastructure::win32::paint::{Colors, is_high_contrast, use_style};
    use_current_controls();
    if is_high_contrast() {
        return;
    }
    for (style, name) in [
        (UiStyle::Standard, "mac-dinh"),
        (UiStyle::Pencil, "but-chi"),
    ] {
        use_style(style);
        for page in 0..Page::ALL.len() {
            let window = SettingsWindow::open(full_view(page, UiLanguage::Vietnamese)).unwrap();
            let picture = picture_of(window.window);
            picture.keep(&format!("{name}-cai-dat-{page}"));
            assert_eq!(picture.at(3, 3), Colors::now().face);
            let looks = window.fields.iter();
            let mut looks = looks.filter(|c| window.field_of(c.main) == Some(FieldId::UiStyle));
            let Some(looks) = looks.next() else {
                continue;
            };
            let areas: Vec<_> = looks.values().map(|v| area_in(window.window, v)).collect();
            // Each picture has the colors of its own look, whichever is in effect.
            for (area, shown) in areas.iter().zip(UiStyle::ALL) {
                let own = Colors::of_style(shown).chosen;
                let seen = picture.share_in_thousandths(*area, own);
                assert!(seen > 5, "{shown:?} in {style:?}: {seen}");
            }
            // The first value is the one in effect in this view: a strong edge.
            let edge = |area: &RECT| {
                let line = RECT {
                    left: area.left + 1,
                    right: area.left + 6,
                    top: area.top + 12,
                    bottom: area.bottom - 12,
                };
                100 - picture.share(line, Colors::now().paper)
            };
            let (chosen, other) = (edge(&areas[0]), edge(&areas[1]));
            assert!(chosen > other + 10, "{style:?}: {chosen} and {other}");
        }
    }
}

#[test]
fn screen_readers_find_the_name_of_a_choice_around_its_values() {
    for language in UiLanguage::ALL {
        let window = SettingsWindow::open(full_view(0, language)).unwrap();
        let groups = window.fields.iter().filter_map(|c| Some((c, c.group?)));
        let names: Vec<_> = groups
            .map(|(control, group)| {
                let around = area_in(window.window, group);
                for value in control.values() {
                    let inside = area_in(window.window, value);
                    assert!(around.left <= inside.left && inside.right <= around.right);
                    assert!(around.top <= inside.top && inside.bottom <= around.bottom);
                }
                text_of(group)
            })
            .collect();
        let expected = [TextKey::InputMethod, TextKey::ToneStyle];
        assert_eq!(
            names,
            expected.map(|key| text(key, language).replace('&', ""))
        );
    }
}

#[test]
fn the_mouse_becomes_a_hand_on_everything_to_press() {
    for page in 0..Page::ALL.len() {
        let window = SettingsWindow::open(full_view(page, UiLanguage::Vietnamese)).unwrap();
        let hand = |control| is_hand_on(window.window, control);
        assert!(hand(window.close) && hand(window.pages));
        assert!(!hand(window.version) && !hand(window.window));
        let shown = window.shown.as_ref().unwrap();
        for (control, field) in window.fields.iter().zip(&shown.fields) {
            let is_button = match &field.control {
                Control::Check { .. } | Control::Button { .. } => true,
                Control::Choice { .. } => field.shows_all_options(),
                _ => false,
            };
            for value in control.values() {
                let expected = is_button && is_enabled(value);
                assert_eq!(hand(value), expected, "{:?}", field.id);
            }
        }
    }
}

#[test]
fn the_group_for_screen_readers_changes_no_pixel() {
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;
    use_current_controls();
    let mut window = SettingsWindow::open(full_view(0, UiLanguage::English)).unwrap();
    // The name changes while the window is open.
    window.show(full_view(0, UiLanguage::Vietnamese));
    let with = picture_of(window.window);
    with.keep("cai-dat-nhom");
    let label = area_in(window.window, window.fields[1].label.unwrap());
    let face = crate::infrastructure::win32::paint::Colors::now().face;
    assert!(
        (1..100).contains(&with.share(label, face)),
        "really painted"
    );
    for group in window.fields.iter().filter_map(|c| c.group) {
        // SAFETY: valid window of this thread.
        unsafe { ShowWindow(group, SW_HIDE) };
    }
    assert!(with == picture_of(window.window));
}

/// Handles waiting messages for a while.
#[allow(clippy::disallowed_methods, reason = "waits for painting")]
fn pump_for(ms: u32) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{DispatchMessageW, PM_REMOVE, PeekMessageW};
    let mut message = MSG::default();
    for _ in 0..=ms / 10 {
        // SAFETY: `message` is valid for writes; messages of this thread only.
        unsafe {
            while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&message);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

#[test]
fn another_page_appears_at_once_and_a_window_at_rest_is_not_drawn_again() {
    use_current_controls();
    let mut window = SettingsWindow::open(full_view(0, UiLanguage::Vietnamese)).unwrap();
    while_shown(window.window, || {
        pump_for(400);
        for page in (0..Page::ALL.len()).rev() {
            GROUNDS.set(0);
            window.show(full_view(page, UiLanguage::Vietnamese));
            // It was once for every control that went away.
            assert_eq!(GROUNDS.get(), 0, "page {page}: nothing before all is ready");
            pump_for(0);
            assert!(GROUNDS.get() > 0, "page {page}: drawn afterwards");
            // SAFETY: plain value.
            assert_ne!(unsafe { IsWindowVisible(window.window) }, 0);
        }
        pump_for(500);
        GROUNDS.set(0);
        pump_for(500);
        assert_eq!(GROUNDS.get(), 0, "at rest");
    });
    // Changing a hidden window does not show it.
    window.show(full_view(1, UiLanguage::Vietnamese));
    // SAFETY: plain value.
    assert_eq!(unsafe { IsWindowVisible(window.window) }, 0);
}

#[test]
fn checking_for_updates_is_the_one_button_that_stands_out() {
    use crate::domain::ui_style::UiStyle;
    use crate::infrastructure::win32::paint::{Colors, is_high_contrast, use_style};
    use_current_controls();
    if is_high_contrast() {
        return;
    }
    for style in UiStyle::ALL {
        use_style(style);
        // The pencil fills with strokes, not with one color.
        let enough = if style == UiStyle::Pencil { 10 } else { 25 };
        let mut found = Vec::new();
        for page in 0..Page::ALL.len() {
            let window = SettingsWindow::open(full_view(page, UiLanguage::Vietnamese)).unwrap();
            let picture = picture_of(window.window);
            for control in window.fields.iter().filter(|c| c.rest.is_empty()) {
                let area = area_in(window.window, control.main);
                if picture.share(area, Colors::now().chosen) > enough {
                    found.extend(window.field_of(control.main));
                }
            }
        }
        assert_eq!(found, [FieldId::UpdateCheck], "{style:?}");
    }
}
