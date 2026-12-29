//! Feature-Test — finding a lunar date for a day, and the way back, in the widget: what is
//! typed into one row decides the other.
#![allow(clippy::unwrap_used, clippy::panic, reason = "tests")]

mod common;

use common::*;
use desktop_shell::application::clock::ClockTime;
use desktop_shell::application::date_form::{DateAnswer, DateInput, DatePart, DateRow, DateView};
use desktop_shell::application::settings_form::FieldId;
use desktop_shell::application::widget::{DroppedItem, PageView, WidgetInput};

use DateRow::{Lunar, Solar};

/// 29 December 2026, a Tuesday.
fn today() -> ClockTime {
    ClockTime {
        year: 2026,
        month: 12,
        day: 29,
        weekday: 2,
        hour: 9,
        minute: 46,
        second: 0,
        millisecond: 0,
    }
}

fn opened() -> World {
    let mut w = World::new();
    w.open_widget();
    w.ask(DateInput::Open(today()));
    w
}

trait Dates {
    fn ask(&mut self, input: DateInput);
    fn dates(&self) -> DateView;
    fn type_date(&mut self, row: DateRow, date: [&str; 3]);
    /// Both dates in full, and what else there is to know.
    fn found(&self) -> [String; 2];
    fn refused(&self) -> String;
}

impl Dates for World {
    fn ask(&mut self, input: DateInput) {
        self.used(WidgetInput::Dates(input));
    }

    fn dates(&self) -> DateView {
        match self.widget().page {
            Some(PageView::Dates(view)) => view,
            _ => panic!("the page is closed"),
        }
    }

    fn type_date(&mut self, row: DateRow, date: [&str; 3]) {
        let parts = [DatePart::Day, DatePart::Month, DatePart::Year];
        for (part, text) in parts.into_iter().zip(date) {
            self.ask(DateInput::Typed(row, part, text.to_owned()));
        }
    }

    fn found(&self) -> [String; 2] {
        match self.dates().answer {
            DateAnswer::Found(lines) => lines,
            DateAnswer::Missing(why) => panic!("{why}"),
        }
    }

    fn refused(&self) -> String {
        match self.dates().answer {
            DateAnswer::Missing(why) => why,
            DateAnswer::Found([dates, _]) => panic!("{dates}"),
        }
    }
}

#[test]
fn bam_nut_doi_ngay_thi_hai_hang_co_san_ngay_hom_nay() {
    let w = opened();
    let view = w.dates();
    assert_eq!(view.solar.fields, ["29", "12", "2026"]);
    assert_eq!(view.lunar.fields, ["21", "11", "2026"]);
    assert_eq!(view.weekday, "Thứ Ba");
    assert_eq!(
        w.found(),
        [
            "Thứ Ba, 29/12/2026 · 21/11 năm Bính Ngọ",
            "Tháng 11 âm lịch có 30 ngày"
        ]
    );
}

#[test]
fn go_hang_duong_thi_hang_am_doi_theo_ngay() {
    let mut w = opened();
    w.type_date(Solar, ["2", "9", "2027"]);
    assert_eq!(w.dates().lunar.fields, ["2", "8", "2027"]);
    assert_eq!(w.found()[0], "Thứ Năm, 02/09/2027 · 2/8 năm Đinh Mùi");
    // Before Tết the lunar year is still the one before.
    w.type_date(Solar, ["1", "1", "2027"]);
    assert_eq!(w.dates().lunar.fields, ["24", "11", "2026"]);
}

#[test]
fn go_hang_am_thi_hang_duong_doi_theo_ngay() {
    let mut w = opened();
    w.type_date(Lunar, ["10", "3", "2026"]);
    let view = w.dates();
    assert_eq!(view.solar.fields, ["26", "4", "2026"]);
    assert_eq!(view.weekday, "Chủ Nhật");
    assert_eq!(
        w.found(),
        [
            "Chủ Nhật, 26/04/2026 · 10/3 năm Bính Ngọ",
            "Tháng 3 âm lịch có 30 ngày"
        ]
    );
}

#[test]
fn thang_co_nhuan_thi_ghi_ca_hai_ngay_va_chon_duoc_thang_nhuan() {
    let mut w = opened();
    w.type_date(Lunar, ["15", "6", "2025"]);
    assert!(w.dates().leap.enabled && !w.dates().leap.on);
    assert_eq!(
        w.found(),
        [
            "Thứ Tư, 09/07/2025 · 15/6 năm Ất Tỵ",
            "15/6 nhuận là Thứ Sáu, 08/08/2025"
        ]
    );
    w.ask(DateInput::Leap(true));
    assert!(w.dates().leap.on);
    assert_eq!(w.dates().solar.fields, ["8", "8", "2025"]);
    assert_eq!(
        w.found(),
        [
            "Thứ Sáu, 08/08/2025 · 15/6 nhuận năm Ất Tỵ",
            "15/6 thường là Thứ Tư, 09/07/2025"
        ]
    );
}

#[test]
fn ngay_duong_roi_vao_thang_nhuan_thi_o_nhuan_tu_chon() {
    let mut w = opened();
    w.type_date(Solar, ["8", "8", "2025"]);
    assert_eq!(w.dates().lunar.fields, ["15", "6", "2025"]);
    assert!(w.dates().leap.enabled && w.dates().leap.on);
    // Taking the choice away means the regular month of the lunar date.
    w.ask(DateInput::Leap(false));
    assert_eq!(w.dates().solar.fields, ["9", "7", "2025"]);
    w.type_date(Solar, ["2", "9", "2027"]);
    assert!(!w.dates().leap.enabled && !w.dates().leap.on);
}

#[test]
fn chon_thang_nhuan_chi_co_hieu_luc_cho_thang_dang_nhap() {
    let mut w = opened();
    w.type_date(Lunar, ["15", "6", "2025"]);
    w.ask(DateInput::Leap(true));
    // The same month, another day: still meant.
    w.type_date(Lunar, ["16", "6", "2025"]);
    assert!(w.dates().leap.on);
    // Another month that comes twice: chosen anew.
    w.type_date(Lunar, ["16", "5", "2028"]);
    assert!(w.dates().leap.enabled && !w.dates().leap.on);
}

#[test]
fn ngay_30_chi_co_o_mot_trong_hai_thang_thi_noi_ro() {
    let mut w = opened();
    // The sixth month of 2025 has 30 days, its leap month 29.
    w.type_date(Lunar, ["30", "6", "2025"]);
    assert_eq!(w.found()[1], "Tháng 6 nhuận âm lịch chỉ có 29 ngày");
    w.ask(DateInput::Leap(true));
    assert_eq!(
        w.refused(),
        "Tháng 6 nhuận âm lịch năm 2025 chỉ có 29 ngày."
    );
}

#[test]
fn ngay_khong_co_that_hoac_chua_du_thi_noi_vi_sao_va_hang_kia_de_trong() {
    let mut w = opened();
    let incomplete = "Nhập ngày, tháng và năm, ví dụ 2/9/2027.";
    for (row, date, why) in [
        (Solar, ["", "9", "2027"], incomplete),
        (Solar, ["2", "9", "202"], incomplete),
        (Solar, ["30", "2", "2027"], "Tháng 2/2027 chỉ có 28 ngày."),
        (Solar, ["0", "2", "2027"], "Ngày bắt đầu từ 1."),
        (Solar, ["2", "13", "2027"], "Tháng phải từ 1 tới 12."),
        (
            Lunar,
            ["30", "8", "2027"],
            "Tháng 8 âm lịch năm 2027 chỉ có 29 ngày.",
        ),
    ] {
        w.type_date(row, date);
        assert_eq!(w.refused(), why);
        let view = w.dates();
        let (own, other) = match row {
            Solar => (view.solar, view.lunar),
            Lunar => (view.lunar, view.solar),
        };
        assert_eq!(own.fields, date);
        assert_eq!(
            other.fields,
            ["", "", ""],
            "nothing that looks like an answer"
        );
        assert_eq!(view.weekday, "");
    }
}

#[test]
fn ngoai_pham_vi_thi_noi_pham_vi_khong_doan() {
    let range = "OKey tra được từ 1/1/1968 tới 31/12/2100.";
    let mut w = opened();
    for date in [["31", "12", "1967"], ["1", "1", "2101"], ["1", "1", "0000"]] {
        w.type_date(Solar, date);
        assert_eq!(w.refused(), range);
    }
    // Day 1 of that lunar month was still in 1967; day 2 was 1 January 1968.
    w.type_date(Lunar, ["1", "12", "1967"]);
    assert_eq!(w.refused(), range);
    w.type_date(Lunar, ["2", "12", "1967"]);
    assert_eq!(w.dates().solar.fields, ["1", "1", "1968"]);
    w.type_date(Lunar, ["2", "12", "2100"]);
    assert_eq!(w.refused(), range);
}

#[test]
fn nut_hom_nay_dua_ca_hai_hang_ve_ngay_cua_may() {
    let mut w = opened();
    w.type_date(Lunar, ["1", "1", "2027"]);
    w.ask(DateInput::Today(today()));
    let view = w.dates();
    assert_eq!(view.solar.fields, ["29", "12", "2026"]);
    assert_eq!(view.lunar.fields, ["21", "11", "2026"]);
}

#[test]
fn dang_go_thi_chi_hang_kia_duoc_ghi_lai() {
    let mut w = opened();
    let before = w.dates();
    w.type_date(Solar, ["2", "9", "2027"]);
    let view = w.dates();
    assert_eq!(view.solar.filled, before.solar.filled, "being typed into");
    assert_ne!(view.lunar.filled, before.lunar.filled);
    // The window reports what OKey wrote there: that is no typing, the day still decides.
    w.type_date(Lunar, ["2", "8", "2027"]);
    assert_eq!(w.dates(), view);
    // Pasted: not a number, or too long. The answer must not belong to the number before.
    for wrong in ["20x7", "20270"] {
        w.ask(DateInput::Typed(Solar, DatePart::Year, wrong.into()));
        assert_eq!(w.refused(), "Nhập ngày, tháng và năm, ví dụ 2/9/2027.");
        w.ask(DateInput::Typed(Solar, DatePart::Year, "2027".into()));
        assert_eq!(w.dates().lunar.fields, ["2", "8", "2027"]);
    }
}

#[test]
fn giao_dien_tieng_anh_thi_ket_qua_va_cau_bao_cung_tieng_anh() {
    let mut w = opened();
    w.open_page(3);
    w.select(FieldId::Language, 1);
    w.type_date(Solar, ["8", "8", "2025"]);
    assert_eq!(w.dates().weekday, "Friday");
    assert_eq!(
        w.found(),
        [
            "Friday, 8 Aug 2025 · Lunar 15/6 (leap), Ất Tỵ",
            "15/6 (regular) is Wednesday, 9 Jul 2025"
        ]
    );
    w.ask(DateInput::Leap(false));
    assert_eq!(w.found()[1], "15/6 (leap) is Friday, 8 Aug 2025");
    w.type_date(Lunar, ["30", "6", "2025"]);
    assert_eq!(w.found()[1], "Lunar month 6 (leap) has only 29 days");
    w.type_date(Lunar, ["10", "3", "2026"]);
    assert_eq!(w.found()[1], "Lunar month 3 has 30 days");
    w.type_date(Lunar, ["30", "8", "2027"]);
    assert_eq!(w.refused(), "Lunar month 8 of 2027 has only 29 days.");
    w.type_date(Solar, ["30", "2", "2027"]);
    assert_eq!(w.refused(), "Month 2 of 2027 has only 28 days.");
}

#[test]
fn dong_trang_thi_loi_tat_tro_lai_va_ngay_da_nhap_khong_duoc_giu() {
    let mut w = opened();
    w.type_date(Solar, ["2", "9", "2027"]);
    let saves = w.settings.borrow().saves;
    w.ask(DateInput::Close);
    assert!(w.widget_is_open());
    assert_eq!(w.widget().page, None);
    w.ask(DateInput::Open(today()));
    assert_eq!(w.dates().solar.fields, ["29", "12", "2026"]);
    // The same button closes it.
    w.ask(DateInput::Open(today()));
    assert_eq!(w.widget().page, None);
    // Collapsing forgets it too.
    w.ask(DateInput::Open(today()));
    w.used(WidgetInput::Collapse);
    w.open_widget();
    assert_eq!(w.widget().page, None);
    assert_eq!(w.settings.borrow().saves, saves, "nothing is stored");
}

#[test]
fn tha_loi_tat_vao_hoac_tat_dong_ho_thi_trang_dong_lai() {
    let mut w = opened();
    w.app.items_dropped(vec![DroppedItem::Unsupported]);
    assert_eq!(w.widget().page, None, "the user sees what became of it");
    w.ask(DateInput::Open(today()));
    w.open_page(4);
    w.toggle(FieldId::WidgetClock, false);
    assert_eq!(w.widget().page, None);
    w.ask(DateInput::Open(today()));
    assert_eq!(w.widget().page, None, "its button is gone");
    w.toggle(FieldId::WidgetClock, true);
    assert_eq!(w.widget().page, None, "it does not come back by itself");
}

#[test]
fn ngay_da_nhap_khong_lot_vao_thong_diep_go_loi() {
    let mut w = opened();
    w.type_date(Solar, ["2", "9", "2027"]);
    let typed = DateInput::Typed(Solar, DatePart::Year, "2027".into());
    let used = WidgetInput::Dates(typed.clone());
    let told = format!("{typed:?} {used:?} {:?} {:?}", w.widget(), w.dates());
    assert!(!told.contains("2027"), "{told}");
}
