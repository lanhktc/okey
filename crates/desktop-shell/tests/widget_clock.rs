//! Feature-Test — time, date and lunar date in the first line of the widget.
#![allow(clippy::unwrap_used, reason = "tests")]

mod common;

use common::*;
use desktop_shell::application::clock::{ClockTime, clock_line, clock_words, ms_to_next_minute};
use desktop_shell::application::settings_form::FieldId;
use desktop_shell::domain::language::UiLanguage;
use desktop_shell::domain::settings::{SettingChange, UserSettings};
use desktop_shell::infrastructure::storage::codec::{decode_settings, encode_settings};

const FLOATING: usize = 4;

/// A minute of a day; 0: Sunday.
fn at(date: (i32, u8, u8), weekday: u8, (hour, minute): (u8, u8)) -> ClockTime {
    ClockTime {
        year: date.0,
        month: date.1,
        day: date.2,
        weekday,
        hour,
        minute,
        second: 0,
        millisecond: 0,
    }
}

fn vietnamese(date: (i32, u8, u8), weekday: u8, time: (u8, u8)) -> String {
    clock_line(&at(date, weekday, time), UiLanguage::Vietnamese)
}

#[test]
fn dong_dau_widget_ghi_gio_thu_ngay_duong_va_ngay_am() {
    assert_eq!(
        vietnamese((2026, 12, 28), 1, (18, 14)),
        "18:14 · Thứ Hai, 28/12/2026 · Âm lịch 20/11 Bính Ngọ"
    );
    assert_eq!(
        vietnamese((2030, 2, 2), 6, (7, 5)),
        "07:05 · Thứ Bảy, 02/02/2030 · Âm lịch 1/1 Canh Tuất"
    );
}

#[test]
fn dong_ngay_gio_viet_gon_khong_ghi_nam_duong() {
    let time = at((2026, 12, 29), 2, (9, 46));
    let words = clock_words(&time, UiLanguage::Vietnamese);
    assert_eq!((&*words.date, &*words.day), ("T3, 29/12", "29/12"));
    assert_eq!(words.lunar.as_deref(), Some("Âm lịch 21/11 · Bính Ngọ"));
    assert_eq!(words.lunar_day.as_deref(), Some("Âm lịch 21/11"));
    assert_eq!(words.time, "09:46");
    let words = clock_words(&time, UiLanguage::English);
    assert_eq!((&*words.date, &*words.day), ("Tue, 29 Dec", "29 Dec"));
    let sunday = clock_words(&at((2027, 1, 3), 0, (9, 46)), UiLanguage::Vietnamese);
    assert_eq!(sunday.date, "CN, 03/01");
}

#[test]
fn giao_dien_tieng_anh_thi_ngay_am_ghi_lunar() {
    let time = at((2026, 12, 28), 1, (18, 14));
    assert_eq!(
        clock_line(&time, UiLanguage::English),
        "18:14 · Monday, 28 Dec 2026 · Lunar 20/11 Bính Ngọ"
    );
}

#[test]
fn thang_nhuan_duoc_ghi_ro_trong_ca_hai_ngon_ngu() {
    let time = at((2025, 7, 25), 5, (9, 0));
    assert_eq!(
        clock_line(&time, UiLanguage::Vietnamese),
        "09:00 · Thứ Sáu, 25/07/2025 · Âm lịch 1/6 nhuận Ất Tỵ"
    );
    assert_eq!(
        clock_line(&time, UiLanguage::English),
        "09:00 · Friday, 25 Jul 2025 · Lunar 1/6 (leap) Ất Tỵ"
    );
}

#[test]
fn qua_nua_dem_thi_gio_ngay_va_ngay_am_cung_doi() {
    assert_eq!(
        vietnamese((2026, 2, 16), 1, (23, 59)),
        "23:59 · Thứ Hai, 16/02/2026 · Âm lịch 29/12 Ất Tỵ"
    );
    assert_eq!(
        vietnamese((2026, 2, 17), 2, (0, 0)),
        "00:00 · Thứ Ba, 17/02/2026 · Âm lịch 1/1 Bính Ngọ"
    );
}

#[test]
fn ngay_ngoai_pham_vi_lich_am_thi_chi_an_phan_ngay_am() {
    assert_eq!(
        vietnamese((2101, 1, 1), 6, (8, 30)),
        "08:30 · Thứ Bảy, 01/01/2101"
    );
    assert_eq!(
        vietnamese((1967, 12, 31), 0, (8, 30)),
        "08:30 · Chủ Nhật, 31/12/1967"
    );
}

#[test]
fn nhip_ke_tiep_roi_vao_dau_phut_sau_khong_phai_moi_giay() {
    let mut time = at((2026, 12, 28), 1, (18, 14));
    assert_eq!(ms_to_next_minute(&time), 60_000);
    time.second = 59;
    time.millisecond = 999;
    assert_eq!(ms_to_next_minute(&time), 1);
    // A leap second, as Windows may report it.
    time.second = 60;
    assert!((1..=60_000).contains(&ms_to_next_minute(&time)));
}

#[test]
fn dong_ho_bat_san_va_theo_ngon_ngu_giao_dien() {
    let mut w = World::new();
    w.open_widget();
    assert_eq!(w.widget().clock, Some(UiLanguage::Vietnamese));
    w.open_page(3);
    w.select(FieldId::Language, 1);
    assert_eq!(w.widget().clock, Some(UiLanguage::English));
}

#[test]
fn tat_trong_cai_dat_thi_widget_dang_mo_bo_dong_nay_va_lan_sau_van_tat() {
    let mut w = World::new();
    w.open_widget();
    w.open_page(FLOATING);
    assert!(w.is_on(FieldId::WidgetClock));
    w.toggle(FieldId::WidgetClock, false);
    assert_eq!(w.widget().clock, None);
    assert!(!w.settings.borrow().stored.utilities.clock);
    w.toggle(FieldId::WidgetClock, true);
    assert_eq!(w.widget().clock, Some(UiLanguage::Vietnamese));
}

#[test]
fn lua_chon_nam_trong_file_cai_dat_va_file_cu_chua_co_thi_van_bat() {
    let off = UserSettings::default().with(SettingChange::WidgetClock(false));
    let read = decode_settings(encode_settings(&off).as_bytes()).unwrap();
    assert_eq!((read.value, read.some_reset), (off, false));
    let old = decode_settings(b"schema = 1\n[floating]\nenabled = false\n").unwrap();
    assert!(old.value.utilities.clock && !old.some_reset);
    // Not understood: the default, and the user is told.
    let odd = decode_settings(b"schema = 1\n[widget]\nclock = \"no\"\n").unwrap();
    assert!(odd.value.utilities.clock && odd.some_reset);
}
