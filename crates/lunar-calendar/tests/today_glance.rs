//! Feature-Test — the lunar date of a day, in the calendar of Vietnam.
//!
//! Where the expected dates come from: `examples/make_table.rs`, whose results for UTC+8 were
//! compared with all 1657 months of the tables of the Hong Kong Observatory, and calendars
//! published in Vietnam for the days where the two countries differ.
#![allow(clippy::unwrap_used, reason = "test")]

use lunar_calendar::{LunarDate, SolarDate, YearName, lunar_date};

fn solar(year: i32, month: u8, day: u8) -> SolarDate {
    SolarDate::new(year, month, day).unwrap()
}

/// Day, month, leap month or not, year.
fn lunar(year: i32, month: u8, day: u8) -> (u8, u8, bool, i32) {
    let date = lunar_date(solar(year, month, day)).unwrap();
    (date.day, date.month, date.is_leap, date.year)
}

fn name(year: i32, month: u8, day: u8) -> String {
    let date = lunar_date(solar(year, month, day)).unwrap();
    date.year_name().to_string()
}

/// Every day from 1 January 1968 to 31 December 2100.
fn every_day() -> impl Iterator<Item = SolarDate> {
    let months = (1968..=2100).flat_map(|y| (1..=12).map(move |m| (y, m)));
    months.flat_map(|(y, m)| (1..=31).filter_map(move |d| SolarDate::new(y, m, d)))
}

#[test]
fn ngay_28_12_2026_la_20_11_binh_ngo() {
    assert_eq!(lunar(2026, 12, 28), (20, 11, false, 2026));
    assert_eq!(name(2026, 12, 28), "Bính Ngọ");
}

#[test]
fn tet_theo_gio_viet_nam_khac_trung_quoc_o_sau_nam() {
    // China: 30 January 1968, 17 February 1969, 20 February 1985, 18 February 2007, 3 February 2030, 19 February 2053.
    assert_eq!(lunar(1968, 1, 29), (1, 1, false, 1968));
    assert_eq!(lunar(1969, 2, 16), (1, 1, false, 1969));
    assert_eq!(lunar(1985, 1, 21), (1, 1, false, 1985));
    assert_eq!(lunar(2007, 2, 17), (1, 1, false, 2007));
    assert_eq!(lunar(2030, 2, 2), (1, 1, false, 2030));
    assert_eq!(lunar(2053, 2, 18), (1, 1, false, 2053));
}

/// The months that begin on another day in Vietnam than in China, or have another number there:
/// year, month and day of the beginning, then the lunar month and whether it is a leap month.
#[rustfmt::skip]
const NOT_AS_IN_CHINA: [(i32, u8, u8, u8, bool); 64] = [
    (1968, 1, 29, 1, false), (1969, 2, 16, 1, false), (1974, 12, 13, 11, false), (1975, 4, 11, 3, false),
    (1978, 9, 2, 8, false), (1979, 2, 26, 2, false), (1984, 5, 30, 5, false), (1984, 11, 23, 11, false),
    (1984, 12, 22, 12, false), (1985, 1, 21, 1, false), (1985, 2, 20, 2, false), (1985, 3, 21, 2, true),
    (1986, 12, 1, 11, false), (1987, 7, 26, 7, false), (1987, 8, 24, 7, true), (1989, 8, 1, 7, false),
    (1995, 9, 24, 8, true), (1996, 7, 15, 6, false), (1996, 12, 10, 11, false), (1997, 10, 1, 9, false),
    (1997, 12, 29, 12, false), (2006, 6, 25, 6, false), (2007, 2, 17, 1, false), (2008, 11, 27, 11, false),
    (2009, 3, 26, 3, false), (2018, 11, 7, 10, false), (2019, 3, 6, 2, false), (2020, 12, 14, 11, false),
    (2030, 2, 2, 1, false), (2031, 4, 21, 3, true), (2032, 3, 11, 2, false), (2034, 9, 12, 8, false),
    (2037, 4, 15, 3, false), (2038, 4, 4, 3, false), (2039, 12, 15, 11, false), (2041, 8, 26, 8, false),
    (2049, 10, 26, 10, false), (2051, 3, 12, 2, false), (2053, 2, 18, 1, false), (2056, 5, 14, 4, false),
    (2057, 5, 3, 4, false), (2058, 12, 15, 11, false), (2060, 1, 3, 12, false), (2060, 3, 2, 2, false),
    (2062, 12, 30, 12, false), (2065, 8, 31, 8, false), (2070, 12, 2, 11, false), (2072, 12, 9, 11, false),
    (2073, 12, 28, 12, false), (2077, 11, 15, 10, false), (2078, 11, 4, 10, false), (2080, 9, 13, 8, false),
    (2082, 5, 27, 5, false), (2085, 3, 25, 3, false), (2085, 10, 18, 9, false), (2086, 4, 13, 3, false),
    (2088, 8, 16, 7, false), (2091, 1, 19, 12, false), (2092, 12, 28, 12, false), (2093, 4, 25, 4, false),
    (2095, 4, 4, 3, false), (2099, 6, 18, 5, false), (2099, 9, 14, 8, false), (2100, 4, 9, 3, false),
];

#[test]
fn moi_thang_viet_nam_khac_trung_quoc_deu_theo_viet_nam() {
    for (year, month, day, lunar_month, is_leap) in NOT_AS_IN_CHINA {
        let found = lunar(year, month, day);
        assert_eq!(
            (found.0, found.1, found.2),
            (1, lunar_month, is_leap),
            "{year}-{month}-{day}"
        );
    }
}

#[test]
fn nam_1985_va_1987_thang_nhuan_khac_trung_quoc() {
    // Tết 1985 came a month before the one of China, where the month after the tenth was the
    // leap month of 1984.
    assert_eq!(lunar(1985, 1, 21), (1, 1, false, 1985));
    assert_eq!(lunar(1985, 3, 21), (1, 2, true, 1985));
    assert_eq!(name(1985, 1, 21), "Ất Sửu");
    // China had a leap sixth month in 1987.
    assert_eq!(lunar(1987, 8, 24), (1, 7, true, 1987));
}

#[test]
fn nam_am_doi_vao_mung_mot_tet_khong_phai_dau_nam_duong() {
    assert_eq!(lunar(2026, 1, 1), (13, 11, false, 2025));
    assert_eq!(name(2026, 2, 16), "Ất Tỵ");
    assert_eq!(lunar(2026, 2, 17), (1, 1, false, 2026));
    assert_eq!(name(2026, 2, 17), "Bính Ngọ");
}

#[test]
fn thang_nhuan_duoc_ghi_ro_va_dung_thang() {
    assert_eq!(lunar(2025, 7, 24), (30, 6, false, 2025));
    assert_eq!(lunar(2025, 7, 25), (1, 6, true, 2025));
    assert_eq!(lunar(2025, 8, 23), (1, 7, false, 2025));
    // The leap month after the solstice of 2033, where simpler rules go wrong.
    assert_eq!(lunar(2033, 12, 22), (1, 11, true, 2033));
}

#[test]
fn can_chi_lap_lai_sau_60_nam() {
    let year_name = |year| YearName::of(year).to_string();
    assert_eq!(year_name(1984), "Giáp Tý");
    assert_eq!(year_name(2023), "Quý Mão");
    assert_eq!(year_name(2024), "Giáp Thìn");
    assert_eq!(year_name(2044), year_name(1984));
    let names: std::collections::BTreeSet<_> = (2000..2060).map(year_name).collect();
    assert_eq!(names.len(), 60);
}

#[test]
fn ngoai_1968_den_2100_thi_khong_co_ngay_am() {
    assert!(lunar_date(solar(1967, 12, 31)).is_none());
    assert_eq!(lunar(1968, 1, 1), (2, 12, false, 1967));
    assert_eq!(name(1968, 1, 1), "Đinh Mùi");
    assert_eq!(lunar(2100, 12, 31), (1, 12, false, 2100));
    assert!(lunar_date(solar(2101, 1, 1)).is_none());
}

#[test]
fn ngay_khong_co_that_thi_bi_tu_choi() {
    assert!(SolarDate::new(2024, 2, 29).is_some());
    assert!(SolarDate::new(2000, 2, 29).is_some());
    for (year, month, day) in [
        (2026, 2, 29),
        (2100, 2, 29),
        (2026, 4, 31),
        (2026, 0, 1),
        (2026, 13, 1),
        (2026, 1, 0),
        (2026, 1, 32),
    ] {
        assert!(
            SolarDate::new(year, month, day).is_none(),
            "{year}-{month}-{day}"
        );
    }
}

#[test]
fn di_tung_ngay_ca_133_nam_thi_ngay_am_noi_tiep_nhau() {
    let days: Vec<LunarDate> = every_day().map(|d| lunar_date(d).unwrap()).collect();
    assert_eq!(days.len(), 48_578);
    for pair in days.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let next_day = b
            == LunarDate {
                day: a.day + 1,
                ..a
            };
        // A month has 29 or 30 days; after it comes its leap month or the next month.
        let leap = !a.is_leap && b.is_leap && b.month == a.month && b.year == a.year;
        let next = !b.is_leap && (b.year, b.month) == following(a);
        let next_month = b.day == 1 && (29..=30).contains(&a.day) && (leap || next);
        assert!(next_day != next_month && b.day <= 30, "{a:?} {b:?}");
    }
}

/// Year and month after the one of `date`.
fn following(date: LunarDate) -> (i32, u8) {
    match date.month {
        12 => (date.year + 1, 1),
        month => (date.year, month + 1),
    }
}
