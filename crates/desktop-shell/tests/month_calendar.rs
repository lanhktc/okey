//! Feature-Test — the calendar of a month in the widget: every day with its lunar date.
#![allow(clippy::unwrap_used, clippy::panic, reason = "tests")]

mod common;

use common::*;
use desktop_shell::application::clock::ClockTime;
use desktop_shell::application::date_form::{DateInput, DatePart, DateRow};
use desktop_shell::application::month_page::{DayView, MonthInput, MonthView};
use desktop_shell::application::settings_form::FieldId;
use desktop_shell::application::widget::{PageView, WidgetInput};

fn on(year: i32, month: u8, day: u8) -> ClockTime {
    ClockTime {
        year,
        month,
        day,
        weekday: 0,
        hour: 9,
        minute: 46,
        second: 0,
        millisecond: 0,
    }
}

fn opened(time: ClockTime) -> World {
    let mut w = World::new();
    w.open_widget();
    w.ask(MonthInput::Open(time));
    w
}

/// Name and value of both dates of the chosen day.
fn facts(view: &MonthView) -> [(&str, &str); 2] {
    view.details
        .each_ref()
        .map(|d| (d.0.as_str(), d.1.as_str()))
}

trait Month {
    fn ask(&mut self, input: MonthInput);
    fn month(&self) -> MonthView;
    fn chosen(&self) -> DayView;
}

impl Month for World {
    fn ask(&mut self, input: MonthInput) {
        self.used(WidgetInput::Month(input));
    }

    fn month(&self) -> MonthView {
        match self.widget().page {
            Some(PageView::Month(view)) => view,
            _ => panic!("the calendar is closed"),
        }
    }

    fn chosen(&self) -> DayView {
        let view = self.month();
        view.days.get(view.selected).cloned().flatten().unwrap()
    }
}

#[test]
fn bam_vao_the_ngay_thi_hien_thang_nay_voi_ngay_am_canh_moi_ngay_duong() {
    let w = opened(on(2026, 12, 29));
    let view = w.month();
    assert_eq!(view.title, "Tháng 12 năm 2026");
    assert_eq!(view.labels.weekdays[0], "T2");
    assert_eq!(view.labels.weekdays[6], "CN");
    // Tuesday the first: Monday belongs to November, and five weeks are enough.
    assert_eq!(view.days.len(), 35);
    let days: Vec<_> = view.days.iter().flatten().collect();
    let text = |place: usize| (days[place].solar, days[place].lunar.as_str());
    assert_eq!(text(0), (30, "22"));
    assert!(!days[0].in_month && days[1].in_month);
    assert_eq!(text(1), (1, "23/10"), "the first of a month says both");
    assert_eq!(text(9), (9, "1/11"));
    assert_eq!(text(23), (23, "15"));
    assert_eq!(text(34), (3, "26"));
    let marked: Vec<_> = days
        .iter()
        .filter(|d| d.is_marked)
        .map(|d| d.solar)
        .collect();
    assert_eq!(marked, [9, 23]);
    assert!(
        days.iter()
            .enumerate()
            .all(|(i, d)| d.is_sunday == (i % 7 == 6))
    );
}

#[test]
fn hom_nay_duoc_danh_dau_va_chi_tiet_ghi_du_hai_ngay() {
    let w = opened(on(2026, 12, 29));
    let day = w.chosen();
    assert!(day.is_today && day.solar == 29);
    assert_eq!(day.name, "Thứ Ba, 29/12/2026, Âm lịch 21/11");
    assert_eq!(
        facts(&w.month()),
        [
            ("Dương lịch · hôm nay", "Thứ Ba, 29/12/2026"),
            ("Âm lịch · tháng 30 ngày", "21/11 năm Bính Ngọ")
        ]
    );
    let today = w
        .month()
        .days
        .iter()
        .flatten()
        .filter(|d| d.is_today)
        .count();
    assert_eq!(today, 1);
}

#[test]
fn chon_mot_ngay_thi_chi_tiet_doi_theo_ke_ca_ngay_cua_thang_ben_canh() {
    let mut w = opened(on(2026, 12, 29));
    w.ask(MonthInput::Pick(9));
    assert_eq!(
        facts(&w.month()),
        [
            ("Dương lịch", "Thứ Tư, 09/12/2026"),
            ("Âm lịch · tháng 30 ngày", "1/11 năm Bính Ngọ")
        ]
    );
    // 3 January 2027, in the last place.
    w.ask(MonthInput::Pick(34));
    assert_eq!(w.month().title, "Tháng 1 năm 2027");
    assert_eq!(w.chosen().solar, 3);
    // There is no such place.
    w.ask(MonthInput::Pick(42));
    assert_eq!(w.chosen().solar, 3);
}

#[test]
fn chuyen_thang_giu_ngay_hoac_lay_ngay_cuoi_cua_thang_ngan_hon() {
    let mut w = opened(on(2027, 1, 31));
    w.ask(MonthInput::Step(1));
    assert_eq!(
        (w.month().title.as_str(), w.chosen().solar),
        ("Tháng 2 năm 2027", 28)
    );
    assert_eq!(w.month().days.len(), 28, "Monday the first, four weeks");
    w.ask(MonthInput::Step(-2));
    assert_eq!(w.month().title, "Tháng 12 năm 2026");
    w.ask(MonthInput::Today(on(2027, 1, 31)));
    assert_eq!(w.chosen().solar, 31);
    // Friday the first: six weeks.
    w.ask(MonthInput::Step(4));
    assert_eq!(
        (w.month().title.as_str(), w.month().days.len()),
        ("Tháng 5 năm 2027", 42)
    );
}

#[test]
fn phim_mui_ten_di_qua_duoc_cuoi_thang() {
    let mut w = opened(on(2026, 12, 29));
    w.ask(MonthInput::Move(7));
    assert_eq!(
        (w.month().title.as_str(), w.chosen().solar),
        ("Tháng 1 năm 2027", 5)
    );
    w.ask(MonthInput::Move(-1));
    assert_eq!(w.chosen().solar, 4);
}

#[test]
fn qua_nua_dem_thi_dau_hom_nay_doi_cho_con_ngay_dang_xem_giu_nguyen() {
    let mut w = opened(on(2026, 12, 29));
    w.ask(MonthInput::NewDay(on(2026, 12, 30)));
    let view = w.month();
    let today: Vec<_> = view.days.iter().flatten().filter(|d| d.is_today).collect();
    assert_eq!(today.len(), 1);
    assert_eq!((today[0].solar, w.chosen().solar), (30, 29));
    assert!(!view.details[0].0.contains("hôm nay"));
}

#[test]
fn moi_nut_con_hien_khi_mo_trang_co_phim_truy_cap_rieng() {
    for language in 0..2 {
        let mut w = opened(on(2026, 12, 29));
        w.open_page(3);
        w.select(FieldId::Language, language);
        let month = w.month().labels;
        w.used(WidgetInput::Dates(DateInput::Open(on(2026, 12, 29))));
        let view = w.widget();
        let Some(PageView::Dates(dates)) = view.page else {
            panic!("the other page");
        };
        let (l, dates) = (view.labels, dates.labels);
        assert_eq!(month.today, dates.today);
        let labels = [
            l.settings,
            l.text_tools,
            l.collapse,
            l.dates,
            dates.month,
            dates.today,
            dates.leap,
        ];
        let keys: std::collections::BTreeSet<_> =
            labels.iter().map(|l| access_key(l).unwrap()).collect();
        assert_eq!(keys.len(), labels.len(), "{labels:?}");
    }
}

#[test]
fn thang_nhuan_duoc_ghi_ro_o_mung_mot_va_o_chi_tiet() {
    let w = opened(on(2025, 7, 25));
    assert_eq!(w.chosen().lunar, "1/6N");
    assert_eq!(
        facts(&w.month())[1],
        ("Âm lịch · tháng 29 ngày", "1/6 nhuận năm Ất Tỵ")
    );
}

#[test]
fn khong_di_ra_ngoai_1968_den_2100() {
    let mut w = opened(on(1968, 1, 1));
    let view = w.month();
    assert!(!view.has_earlier && view.has_later);
    w.ask(MonthInput::Step(-1));
    w.ask(MonthInput::Move(-1));
    assert_eq!(w.month(), view);
    let mut w = opened(on(2100, 12, 31));
    let view = w.month();
    assert!(view.has_earlier && !view.has_later);
    // The days of January 2101 are not there, and cannot be chosen.
    let missing = view.days.iter().position(Option::is_none).unwrap();
    assert_eq!(missing, view.selected + 1);
    w.ask(MonthInput::Pick(missing));
    w.ask(MonthInput::Step(1));
    assert_eq!(w.month(), view);
}

#[test]
fn giao_dien_tieng_anh_thi_lich_cung_tieng_anh() {
    let mut w = opened(on(2025, 7, 25));
    w.open_page(3);
    w.select(FieldId::Language, 1);
    let view = w.month();
    assert_eq!(view.title, "Jul 2025");
    assert_eq!(view.labels.weekdays[0], "Mo");
    assert_eq!(w.chosen().lunar, "1/6L");
    assert_eq!(
        facts(&view),
        [
            ("Solar · today", "Friday, 25 Jul 2025"),
            ("Lunar · month of 29 days", "1/6 (leap), Ất Tỵ")
        ]
    );
}

#[test]
fn sang_trang_doi_ngay_va_nguoc_lai_thi_mang_theo_ngay_dang_xem() {
    let mut w = opened(on(2026, 12, 29));
    w.ask(MonthInput::Pick(9));
    w.used(WidgetInput::Dates(DateInput::Open(on(2026, 12, 29))));
    let Some(PageView::Dates(dates)) = w.widget().page else {
        panic!("the other page");
    };
    assert_eq!(dates.solar.fields, ["9", "12", "2026"]);
    let year = DateInput::Typed(DateRow::Solar, DatePart::Year, "2027".into());
    w.used(WidgetInput::Dates(year));
    w.ask(MonthInput::Open(on(2026, 12, 29)));
    assert_eq!(
        (w.month().title.as_str(), w.chosen().solar),
        ("Tháng 12 năm 2027", 9)
    );
    // Without a date there, the calendar begins with today.
    w.used(WidgetInput::Dates(DateInput::Open(on(2026, 12, 29))));
    let year = DateInput::Typed(DateRow::Solar, DatePart::Year, "20".into());
    w.used(WidgetInput::Dates(year));
    w.ask(MonthInput::Open(on(2026, 12, 29)));
    assert!(w.chosen().is_today);
}

#[test]
fn bam_lan_nua_thi_dong_va_tat_dong_ho_thi_khong_mo_duoc() {
    let mut w = opened(on(2026, 12, 29));
    let told = format!("{:?} {:?}", w.widget(), MonthInput::Open(on(2026, 12, 29)));
    assert!(!told.contains("2026"), "{told}");
    w.ask(MonthInput::Open(on(2026, 12, 29)));
    assert_eq!(w.widget().page, None);
    w.ask(MonthInput::Open(on(2026, 12, 29)));
    w.ask(MonthInput::Close);
    assert_eq!(w.widget().page, None);
    w.open_page(4);
    w.toggle(FieldId::WidgetClock, false);
    w.ask(MonthInput::Open(on(2026, 12, 29)));
    assert_eq!(w.widget().page, None, "the card is gone");
}

#[test]
fn dong_ho_may_ngoai_pham_vi_thi_lich_khong_mo() {
    let mut w = opened(on(2101, 1, 1));
    assert_eq!(w.widget().page, None);
    w.ask(MonthInput::Open(on(1990, 5, 5)));
    assert_eq!(w.month().title, "Tháng 5 năm 1990");
}
