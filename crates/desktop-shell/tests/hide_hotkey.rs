//! Feature-Test — the keys that put the floating button and the widget away and bring them back.
//!
//! @aidlc-unit desktop-shell
//! @aidlc-story US-desktop-shell-hide-hotkey
#![allow(clippy::unwrap_used, reason = "tests")]

mod common;

use common::*;
use desktop_shell::application::clock::ClockTime;
use desktop_shell::application::countdown::{Now, TimerInput};
use desktop_shell::application::date_form::DateInput;
use desktop_shell::application::menu::MenuCommand;
use desktop_shell::application::settings_form::FieldId;
use desktop_shell::application::shell::Effect;
use desktop_shell::application::widget::{PageView, WidgetInput};
use desktop_shell::domain::hide_hotkey::HIDE_HOTKEY;
use desktop_shell::domain::language::UiLanguage;
use desktop_shell::domain::settings::{SettingChange, UserSettings};
use desktop_shell::infrastructure::storage::codec::{decode_settings, encode_settings};
use windows_input_integration::domain::chord::ToggleChord;

const FLOATING: usize = 4;

/// What is on the screen: the floating button, the widget.
fn seen(w: &World) -> (bool, bool) {
    (w.app.button_view().visible, w.widget_is_open())
}

fn hold(w: &mut World) -> Vec<bool> {
    let effects = w.app.take_effects().into_iter();
    effects
        .filter_map(|e| match e {
            Effect::HoldHotkey(on) => Some(on),
            _ => None,
        })
        .collect()
}

/// A running shell: the keys are asked for once everything else is there.
fn running() -> World {
    let mut w = World::new();
    w.app.arrange_hotkey();
    w
}

/// A shell whose settings were changed before it started.
fn started_with(changes: impl IntoIterator<Item = SettingChange>) -> World {
    let settings = changes
        .into_iter()
        .fold(UserSettings::default(), |s, c| s.with(c));
    World::after(Before {
        settings,
        ..Before::default()
    })
}

fn some_day() -> ClockTime {
    ClockTime {
        year: 2026,
        month: 12,
        day: 30,
        hour: 9,
        second: 0,
        millisecond: 0,
        minute: 5,
        weekday: 3,
    }
}

#[test]
fn nhan_phim_thi_nut_noi_va_widget_cung_an_va_nhan_lan_nua_thi_cung_hien() {
    let mut w = World::new();
    w.open_widget();
    assert_eq!(seen(&w), (true, true));
    w.app.hotkey_pressed();
    assert_eq!(seen(&w), (false, false));
    assert!(
        w.settings.borrow().stored.floating.enabled,
        "not switched off"
    );
    w.app.hotkey_pressed();
    assert_eq!(seen(&w), (true, true));
    assert_eq!(w.input.borrow().stops, 0, "typing goes on");
}

#[test]
fn widget_dang_thu_gon_thi_hien_lai_van_thu_gon() {
    let mut w = World::new();
    w.app.hotkey_pressed();
    assert_eq!(seen(&w), (false, false));
    w.app.hotkey_pressed();
    assert_eq!(seen(&w), (true, false));
}

#[test]
fn widget_dang_mo_trang_nao_thi_hien_lai_dung_trang_do() {
    let mut w = World::new();
    w.drop_paths(&[(r"C:\a.exe", false)]);
    w.open_widget();
    w.used(WidgetInput::Dates(DateInput::Open(some_day())));
    let before = w.widget().page;
    assert!(matches!(before, Some(PageView::Dates(_))));
    w.app.hotkey_pressed();
    w.app.take_effects();
    w.app.hotkey_pressed();
    assert_eq!(w.widget().page, before);
    let looks_again = |e: &Effect| matches!(e, Effect::CheckShortcuts(_));
    assert!(w.app.take_effects().iter().any(looks_again));
}

#[test]
fn trang_da_bi_tat_trong_cai_dat_luc_dang_an_thi_khong_hien_lai() {
    for (field, input) in [
        (
            FieldId::WidgetClock,
            WidgetInput::Dates(DateInput::Open(some_day())),
        ),
        (FieldId::WidgetTimer, WidgetInput::Timer(TimerInput::Open)),
    ] {
        let mut w = World::new();
        w.open_widget();
        w.used(input);
        assert!(w.widget().page.is_some());
        w.app.hotkey_pressed();
        w.open_page(FLOATING);
        w.toggle(field, false);
        w.app.hotkey_pressed();
        assert_eq!(w.widget().page, None, "{field:?}");
    }
}

#[test]
fn hien_lai_khong_lay_ban_phim_cua_ung_dung_dang_go() {
    let mut w = World::new();
    w.open_widget();
    w.app.hotkey_pressed();
    w.app.hotkey_pressed();
    let effects = w.app.take_effects();
    assert!(effects.contains(&Effect::ShowWidget));
    assert!(!effects.contains(&Effect::RaiseWidget));
}

#[test]
fn khoi_dong_lai_thi_khong_con_an() {
    let mut w = World::new();
    w.app.hotkey_pressed();
    let stored = w.settings.borrow().stored.clone();
    let next = World::after(Before {
        settings: stored,
        ..Before::default()
    });
    assert_eq!(seen(&next), (true, false));
}

#[test]
fn nut_noi_dang_tat_thi_phim_chi_an_hien_widget() {
    let mut w = started_with([SettingChange::FloatingButton(false)]);
    assert_eq!(seen(&w), (false, false));
    for shown in [true, false, true] {
        w.app.hotkey_pressed();
        assert_eq!(seen(&w), (false, shown), "the keys always do something");
    }
}

#[test]
fn dang_an_ma_mo_widget_tu_khay_hoac_mo_lai_okey_thi_hien_lai() {
    let mut w = World::new();
    w.app.hotkey_pressed();
    w.choose(MenuCommand::OpenWidget);
    assert_eq!(seen(&w), (true, true));
    w.app.hotkey_pressed();
    w.app.second_instance_started();
    assert_eq!(seen(&w), (true, true));
    assert!(w.app.take_effects().contains(&Effect::RaiseWidget));
}

#[test]
fn dang_an_thi_menu_khay_ghi_dung_va_bat_nut_noi_thi_hien_lai() {
    let mut w = World::new();
    w.app.hotkey_pressed();
    // The menu offers to show it: that is what the user sees.
    w.choose(MenuCommand::ShowFloatingButton(true));
    assert_eq!(seen(&w), (true, false));
    w.choose(MenuCommand::ShowFloatingButton(false));
    assert_eq!(seen(&w), (false, false));
    // Switched on in the settings while the widget is away.
    w.choose(MenuCommand::OpenWidget);
    w.app.hotkey_pressed();
    w.open_page(FLOATING);
    w.toggle(FieldId::FloatingEnabled, true);
    assert_eq!(seen(&w), (true, true));
}

#[test]
fn dang_toan_man_hinh_thi_phim_khong_doi_gi() {
    let mut w = World::new();
    w.app.full_screen_changed(true);
    w.app.hotkey_pressed();
    w.app.full_screen_changed(false);
    assert_eq!(seen(&w), (true, false));
    w.app.hotkey_pressed();
    w.app.full_screen_changed(true);
    w.app.hotkey_pressed();
    w.app.full_screen_changed(false);
    assert_eq!(seen(&w), (false, false), "still away");
}

#[test]
fn hen_gio_het_luc_dang_an_thi_van_bao_va_nut_khong_tu_hien() {
    let at = |ms: u64| Now {
        ticks: ms,
        time: some_day(),
    };
    let mut w = World::new();
    w.open_widget();
    w.used(WidgetInput::Timer(TimerInput::Open));
    w.used(WidgetInput::Timer(TimerInput::Start(1, at(0))));
    w.app.hotkey_pressed();
    w.app.take_effects();
    w.app.timer_due(at(60_000));
    let rings = |e: &Effect| matches!(e, Effect::Ring(_));
    assert!(w.app.take_effects().iter().any(rings));
    assert_eq!(seen(&w), (false, false));
    w.app.hotkey_pressed();
    let label = w.app.button_view().label.unwrap();
    assert!(label.is_warning, "seen only now: {}", label.text);
}

#[test]
fn tat_trong_cai_dat_thi_okey_tra_lai_to_hop_phim_va_hien_lai() {
    let mut w = World::new();
    assert!(hold(&mut w).is_empty(), "typing comes first");
    w.app.arrange_hotkey();
    assert_eq!(hold(&mut w), [true], "on by default");
    w.app.hotkey_pressed();
    w.open_page(FLOATING);
    assert!(w.is_on(FieldId::HideHotkey));
    w.toggle(FieldId::HideHotkey, false);
    assert_eq!(hold(&mut w), [false]);
    assert_eq!(seen(&w), (true, false), "no way back otherwise");
    assert!(!w.settings.borrow().stored.floating.hide_hotkey);
    w.app.hotkey_pressed();
    assert_eq!(seen(&w), (true, false), "one that was still on its way");
    w.toggle(FieldId::HideHotkey, true);
    assert_eq!(hold(&mut w), [true]);
    // Off from the start: never taken.
    let mut off = started_with([SettingChange::HideHotkey(false)]);
    off.app.arrange_hotkey();
    assert!(hold(&mut off).is_empty());
}

#[test]
fn tuy_chon_duoc_luu_va_file_cu_thi_mac_dinh_bat() {
    let off = UserSettings::default().with(SettingChange::HideHotkey(false));
    let read = decode_settings(encode_settings(&off).as_bytes()).unwrap();
    assert_eq!((read.value, read.some_reset), (off, false));
    let old = decode_settings(b"schema = 1\n[floating]\nenabled = false\n").unwrap();
    assert!(old.value.floating.hide_hotkey && !old.some_reset);
}

#[test]
fn ung_dung_khac_da_giu_to_hop_thi_bao_ra_mot_lan() {
    let mut w = running();
    w.app.take_effects();
    w.app.hotkey_held(false);
    let told = w.notifications();
    assert_eq!(told.len(), 1);
    assert!(told[0].contains("Ctrl + Alt + H"), "{told:?}");
    // Opening the settings tries again; still taken: said there, not once more.
    w.app.open_settings();
    assert_eq!(hold(&mut w), [true]);
    w.app.hotkey_held(false);
    assert!(w.notifications().is_empty());
    w.app.page_selected(FLOATING);
    let note = w.note(FieldId::HideHotkeyNote).unwrap();
    assert!(note.contains("Ctrl + Alt + H"));
    w.app.hotkey_held(true);
    assert!(w.field(FieldId::HideHotkeyNote).is_none(), "free again");
}

#[test]
fn phim_chuyen_viet_anh_khong_dat_trung_duoc_khi_phim_an_dang_bat() {
    let mut w = World::new();
    w.open_page(1);
    let choose = |w: &mut World| {
        w.toggle(FieldId::ChordCtrl, true);
        w.toggle(FieldId::ChordAlt, true);
        w.toggle(FieldId::ChordShift, false);
        // None, then the letters.
        w.select(FieldId::ChordKey, 8);
        w.press(FieldId::ChordApply);
    };
    choose(&mut w);
    let toggle = |w: &World| w.settings.borrow().stored.input.toggle_chord;
    assert_eq!(toggle(&w), ToggleChord::CtrlShift);
    assert!(w.note(FieldId::ChordNote).is_some());
    // Free once the other use is switched off.
    w.app.page_selected(FLOATING);
    w.toggle(FieldId::HideHotkey, false);
    w.app.page_selected(1);
    choose(&mut w);
    assert_eq!(toggle(&w), ToggleChord::Custom(HIDE_HOTKEY));
}

#[test]
fn da_dat_phim_chuyen_trung_tu_truoc_thi_giu_phim_chuyen_va_bao() {
    let chord = SettingChange::ToggleChord(ToggleChord::Custom(HIDE_HOTKEY));
    let file = encode_settings(&UserSettings::default().with(chord.clone()));
    let read = decode_settings(file.as_bytes()).unwrap();
    assert!(!read.some_reset, "the file is read as it is");
    let mut w = World::after(Before {
        settings: read.value,
        ..Before::default()
    });
    w.app.arrange_hotkey();
    let effects = w.app.take_effects();
    assert!(!effects.contains(&Effect::HoldHotkey(true)));
    let is_told = |e: &Effect| matches!(e, Effect::Notify(m) if m.contains("Ctrl + Alt + H"));
    assert!(effects.iter().any(is_told));
    // Other settings can still be changed.
    w.open_page(FLOATING);
    assert!(w.note(FieldId::HideHotkeyNote).is_some());
    w.toggle(FieldId::WidgetTimer, false);
    assert!(!w.settings.borrow().stored.utilities.timer);
    // With another toggle the keys are free.
    w.app.page_selected(1);
    w.select(FieldId::ToggleChord, 0);
    assert_eq!(hold(&mut w), [true]);
    w.app.page_selected(FLOATING);
    assert!(w.field(FieldId::HideHotkeyNote).is_none());
}

#[test]
fn chu_tren_man_hinh_ghi_dung_to_hop_o_ca_hai_ngon_ngu() {
    use desktop_shell::application::settings_form::Control;
    use desktop_shell::domain::chord_text::chord_label;
    let keys = chord_label(ToggleChord::Custom(HIDE_HOTKEY));
    assert_eq!(keys, "Ctrl + Alt + H");
    for language in [UiLanguage::Vietnamese, UiLanguage::English] {
        let mut w = World::after(Before {
            language: Some(language),
            ..Before::default()
        });
        w.app.arrange_hotkey();
        w.app.take_effects();
        w.app.hotkey_held(false);
        assert!(w.notifications()[0].contains(&keys));
        w.open_page(FLOATING);
        let Control::Check { label, .. } = w.field(FieldId::HideHotkey).unwrap().control else {
            unreachable!("a check box");
        };
        assert!(label.contains(&keys), "{label}");
    }
}
