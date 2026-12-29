//! Feature-Test — from a lunar date back to the day, in the calendar of Vietnam.
#![allow(clippy::unwrap_used, reason = "test")]

use lunar_calendar::{
    LunarDate, SolarDate, days_in_month, days_in_solar_month, leap_month, lunar_date, solar_date,
};

fn lunar(day: u8, month: u8, is_leap: bool, year: i32) -> LunarDate {
    LunarDate {
        day,
        month,
        is_leap,
        year,
    }
}

/// Year, month and day.
fn solar_of(date: LunarDate) -> Option<(i32, u8, u8)> {
    solar_date(date).map(|d| (d.year(), d.month(), d.day()))
}

#[test]
fn doi_moi_ngay_1968_den_2100_sang_am_roi_doi_lai_ra_dung_ngay_cu() {
    let months = (1968..=2100).flat_map(|y| (1..=12).map(move |m| (y, m)));
    let days = months.flat_map(|(y, m)| (1..=31).filter_map(move |d| SolarDate::new(y, m, d)));
    let mut count = 0;
    for day in days {
        assert_eq!(solar_date(lunar_date(day).unwrap()), Some(day));
        count += 1;
    }
    assert_eq!(count, 48_578);
}

#[test]
fn tet_va_gio_to_doi_ra_dung_ngay_duong() {
    assert_eq!(solar_of(lunar(1, 1, false, 2027)), Some((2027, 2, 6)));
    assert_eq!(solar_of(lunar(10, 3, false, 2026)), Some((2026, 4, 26)));
    // A month before the one of China.
    assert_eq!(solar_of(lunar(1, 1, false, 1985)), Some((1985, 1, 21)));
}

#[test]
fn thang_thuong_va_thang_nhuan_ra_hai_ngay_khac_nhau() {
    assert_eq!(leap_month(2025), Some(6));
    assert_eq!(solar_of(lunar(15, 6, false, 2025)), Some((2025, 7, 9)));
    assert_eq!(solar_of(lunar(15, 6, true, 2025)), Some((2025, 8, 8)));
    // Vietnam had it in 1985, China in 1984.
    assert_eq!((leap_month(1984), leap_month(1985)), (None, Some(2)));
}

#[test]
fn ngay_am_khong_ton_tai_thi_khong_co_ket_qua() {
    // The eighth month of 2027 has 29 days.
    assert_eq!(days_in_month(2027, 8, false), Some(29));
    assert_eq!(solar_of(lunar(30, 8, false, 2027)), None);
    assert!(solar_of(lunar(29, 8, false, 2027)).is_some());
    for wrong in [
        lunar(0, 1, false, 2027),
        lunar(31, 1, false, 2027),
        lunar(1, 0, false, 2027),
        lunar(1, 13, false, 2027),
        // No leap month that year, and another one in 2025.
        lunar(1, 6, true, 2027),
        lunar(1, 5, true, 2025),
    ] {
        assert_eq!(solar_of(wrong), None, "{wrong:?}");
    }
    assert_eq!(days_in_month(2027, 6, true), None);
}

#[test]
fn ngoai_1968_den_2100_thi_khong_co_ngay_duong() {
    assert_eq!(solar_of(lunar(2, 12, false, 1967)), Some((1968, 1, 1)));
    assert_eq!(solar_of(lunar(1, 12, false, 1967)), None);
    assert_eq!(solar_of(lunar(1, 12, false, 2100)), Some((2100, 12, 31)));
    assert_eq!(solar_of(lunar(2, 12, false, 2100)), None);
    assert_eq!(solar_of(lunar(1, 1, false, 1950)), None);
    assert_eq!(leap_month(1950), None);
}

#[test]
fn thu_trong_tuan_va_so_ngay_cua_thang_duong_dung() {
    let weekday = |y, m, d| SolarDate::new(y, m, d).unwrap().weekday();
    assert_eq!(weekday(2026, 12, 29), 2);
    assert_eq!(weekday(2025, 8, 8), 5);
    assert_eq!(weekday(1968, 1, 1), 1);
    assert_eq!(weekday(2100, 12, 31), 5);
    assert_eq!(weekday(2027, 2, 7), 0);
    assert_eq!(days_in_solar_month(2027, 2), Some(28));
    assert_eq!(days_in_solar_month(2028, 2), Some(29));
    assert_eq!(days_in_solar_month(2028, 13), None);
}

#[test]
fn cong_tru_ngay_di_qua_cuoi_thang_va_cuoi_nam() {
    let day = |y, m, d| SolarDate::new(y, m, d).unwrap();
    assert_eq!(day(2026, 12, 29).plus(3), day(2027, 1, 1));
    assert_eq!(day(2027, 1, 1).plus(-1), day(2026, 12, 31));
    assert_eq!(day(2028, 2, 28).plus(1), day(2028, 2, 29));
    assert_eq!(day(2028, 3, 1).plus(-366), day(2027, 3, 1));
    // One by one through every day of the calendar.
    let mut today = day(1968, 1, 1);
    for _ in 1..48_578 {
        let next = today.plus(1);
        assert_eq!(next.plus(-1), today);
        assert_eq!(next.weekday(), (today.weekday() + 1) % 7);
        today = next;
    }
    assert_eq!(today, day(2100, 12, 31));
}
