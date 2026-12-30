//! Feature-Test — a countdown set in the widget: it ends on time whatever the widget does.
#![allow(clippy::unwrap_used, clippy::panic, reason = "tests")]

mod common;

use common::*;
use desktop_shell::application::clock::ClockTime;
use desktop_shell::application::countdown::{
    Now, TimerBadge, TimerInput, TimerPart, TimerState, TimerView,
};
use desktop_shell::application::menu::MenuCommand;
use desktop_shell::application::settings_form::FieldId;
use desktop_shell::application::shell::{Effect, Question};
use desktop_shell::application::widget::{PageView, WidgetInput};
use desktop_shell::domain::language::UiLanguage;
use desktop_shell::domain::settings::{SettingChange, UserSettings};
use desktop_shell::infrastructure::storage::codec::{decode_settings, encode_settings};
use typing_engine::InputMode;
use windows_input_integration::domain::mode::ModeSource;

const MINUTE: u64 = 60_000;
/// The computer has been on for a while.
const START: u64 = 5_000_000;

/// `ms` after 11:08:00.
fn after(ms: u64) -> Now {
    let minutes = 11 * 60 + 8 + ms / MINUTE;
    Now {
        ticks: START + ms,
        time: ClockTime {
            year: 2026,
            month: 12,
            day: 29,
            weekday: 2,
            hour: u8::try_from(minutes / 60 % 24).unwrap(),
            minute: u8::try_from(minutes % 60).unwrap(),
            second: u8::try_from(ms % MINUTE / 1000).unwrap(),
            millisecond: u16::try_from(ms % 1000).unwrap(),
        },
    }
}

fn opened() -> World {
    let mut w = World::new();
    w.open_widget();
    w.ask(TimerInput::Open);
    w
}

/// 25 minutes from 11:08 on.
fn counting() -> World {
    let mut w = opened();
    w.ask(TimerInput::Start(25, after(0)));
    w
}

trait Timer {
    fn ask(&mut self, input: TimerInput);
    fn timer(&self) -> TimerView;
    /// Time left, and the line below it.
    fn left(&self, now: &Now) -> (String, String);
    fn label(&self) -> Option<&'static str>;
}

impl Timer for World {
    fn ask(&mut self, input: TimerInput) {
        // What the host is asked to do stays there to be looked at.
        self.app.widget_used(WidgetInput::Timer(input));
    }

    fn timer(&self) -> TimerView {
        match self.widget().page {
            Some(PageView::Timer(view)) => view,
            _ => panic!("the page is closed"),
        }
    }

    fn left(&self, now: &Now) -> (String, String) {
        let TimerState::Running(running) = self.timer().state else {
            panic!("not counting");
        };
        let words = running.words(now, self.app.language());
        (words.left, words.details)
    }

    fn label(&self) -> Option<&'static str> {
        self.app.button_view().label.map(|l| l.text)
    }
}

#[test]
fn chon_25_phut_thi_dem_nguoc_va_hen_dung_mot_lan_bao() {
    let mut w = opened();
    assert_eq!(w.timer().state, TimerState::Idle);
    assert_eq!(w.timer().labels.presets, ["5 phút", "15 phút", "25 phút"]);
    w.app.take_effects();
    w.ask(TimerInput::Start(25, after(0)));
    let wait = u32::try_from(25 * MINUTE).unwrap();
    assert_eq!(w.app.take_effects(), [Effect::CountdownTimer(Some(wait))]);
    assert_eq!(
        w.left(&after(0)),
        ("25:00".into(), "Hết giờ lúc 11:33 · đặt 25 phút".into())
    );
    assert_eq!(w.left(&after(29_000)).0, "24:31");
    assert_eq!(w.left(&after(25 * MINUTE - 1)).0, "00:01");
}

#[test]
fn hen_gio_dai_hon_mot_tieng_thi_ghi_ca_gio_va_qua_nua_dem_van_dung() {
    let mut w = opened();
    w.ask(TimerInput::Typed("600".into()));
    w.ask(TimerInput::StartTyped(after(0)));
    let (left, details) = w.left(&after(1000));
    assert_eq!(left, "9:59:59");
    assert_eq!(details, "Hết giờ lúc 21:08 · đặt 600 phút");
    let mut late = after(0);
    (late.time.hour, late.time.minute) = (23, 50);
    let mut w = opened();
    w.ask(TimerInput::Start(15, late));
    assert_eq!(w.left(&late).1, "Hết giờ lúc 00:05 · đặt 15 phút");
}

#[test]
fn tu_nhap_chi_nhan_1_toi_600_phut_va_bao_ngay_tai_cho() {
    let mut w = opened();
    assert_eq!(
        w.timer().refusal,
        None,
        "something sensible is there already"
    );
    for wrong in ["", "0", "601", "1x"] {
        w.ask(TimerInput::Typed(wrong.into()));
        assert_eq!(
            w.timer().refusal,
            Some("Nhập từ 1 tới 600 phút."),
            "{wrong}"
        );
        w.ask(TimerInput::StartTyped(after(0)));
        assert_eq!(w.timer().state, TimerState::Idle);
    }
    for right in ["1", "600"] {
        w.ask(TimerInput::Typed(right.into()));
        assert_eq!(w.timer().refusal, None);
    }
    w.ask(TimerInput::Start(601, after(0)));
    assert_eq!(w.timer().state, TimerState::Idle);
}

#[test]
fn thu_gon_widget_van_dem_va_mo_lai_thi_thay_thoi_gian_con_lai() {
    let mut w = counting();
    w.used(WidgetInput::Collapse);
    w.open_widget();
    assert_eq!(w.widget().page, None);
    let Some(TimerBadge::Running(running)) = w.widget().timer else {
        panic!("still counting");
    };
    assert_eq!(
        running.words(&after(29_000), UiLanguage::Vietnamese).left,
        "24:31"
    );
}

#[test]
fn het_gio_thi_bao_mot_lan_va_the_o_nut_noi_ghi_het_gio_toi_khi_bam() {
    let mut w = counting();
    w.used(WidgetInput::Collapse);
    w.app.take_effects();
    w.app.timer_due(after(25 * MINUTE));
    let told = "Hết giờ: 25 phút, đặt lúc 11:08, hết lúc 11:33.".to_owned();
    assert_eq!(w.app.take_effects(), [Effect::Ring(told)]);
    assert_eq!(w.label(), Some("Hết giờ"));
    assert!(w.app.button_view().name.starts_with("Hết giờ"));
    assert!(!w.widget_is_open(), "the widget never opens by itself");
    // In English mode, too, where there is no other label.
    w.mode(InputMode::English, ModeSource::UserToggle);
    assert_eq!(w.label(), Some("Hết giờ"));
    // Told once.
    w.app.take_effects();
    w.app.timer_due(after(26 * MINUTE));
    assert_eq!(w.app.take_effects(), []);
    w.app.button_clicked();
    assert_eq!(w.label(), None);
    assert!(w.widget_is_open());
    assert_eq!(w.widget().timer, Some(TimerBadge::Over));
    w.ask(TimerInput::Open);
    assert_eq!(
        w.timer().state,
        TimerState::Over("25 phút, đặt lúc 11:08, hết lúc 11:33.".into())
    );
    // Seen: the next time it is gone.
    w.used(WidgetInput::Collapse);
    w.open_widget();
    assert_eq!(w.widget().timer, Some(TimerBadge::Idle));
}

#[test]
fn bao_som_hon_gio_hen_thi_hen_lai_phan_con_thieu() {
    let mut w = counting();
    w.app.take_effects();
    w.app.timer_due(after(25 * MINUTE - 40));
    assert_eq!(w.app.take_effects(), [Effect::CountdownTimer(Some(40))]);
    assert!(matches!(w.timer().state, TimerState::Running(_)));
}

#[test]
fn may_ngu_qua_gio_hen_thi_bao_ngay_khi_thuc_va_ghi_gio_da_het() {
    let mut w = counting();
    w.app.take_effects();
    w.app.timer_due(after(90 * MINUTE));
    let told = "Hết giờ: 25 phút, đặt lúc 11:08, hết lúc 11:33.".to_owned();
    assert_eq!(w.app.take_effects(), [Effect::Ring(told)]);
}

#[test]
fn doi_gio_may_khi_dang_dem_thi_van_du_so_phut() {
    let mut w = counting();
    w.app.take_effects();
    // The clock jumps two hours ahead after one minute.
    let mut now = after(MINUTE);
    now.time.hour += 2;
    w.app.timer_due(now);
    let wait = u32::try_from(24 * MINUTE).unwrap();
    assert_eq!(w.app.take_effects(), [Effect::CountdownTimer(Some(wait))]);
    let (left, details) = w.left(&now);
    assert_eq!(left, "24:00");
    assert!(details.starts_with("Hết giờ lúc 13:33"), "{details}");
}

#[test]
fn bam_dung_thi_khong_con_lan_bao_nao_va_dang_dem_thi_khong_dat_chong() {
    let mut w = counting();
    w.app.take_effects();
    w.ask(TimerInput::Start(5, after(MINUTE)));
    assert_eq!(w.app.take_effects(), []);
    assert_eq!(w.left(&after(MINUTE)).0, "24:00");
    w.ask(TimerInput::Stop);
    assert_eq!(w.app.take_effects(), [Effect::CountdownTimer(None)]);
    assert_eq!(w.timer().state, TimerState::Idle);
    // One that was on its way already.
    w.app.timer_due(after(25 * MINUTE));
    assert_eq!(w.app.take_effects(), []);
    assert_eq!(w.label(), Some("Telex"));
}

#[test]
fn het_gio_roi_dat_lai_duoc_ngay() {
    let mut w = counting();
    w.app.timer_due(after(25 * MINUTE));
    assert_eq!(w.label(), Some("Hết giờ"));
    w.ask(TimerInput::Start(5, after(26 * MINUTE)));
    assert_eq!(w.left(&after(26 * MINUTE)).0, "05:00");
    assert_eq!(w.label(), Some("Telex"), "the one before is dealt with");
}

#[test]
fn dang_dem_ma_thoat_thi_hoi_lai() {
    let mut w = counting();
    w.app.take_effects();
    w.app.menu_command(MenuCommand::Exit);
    let effects = w.app.take_effects();
    let [Effect::Ask(Question::LeaveTimer, question)] = &effects[..] else {
        panic!("{effects:?}");
    };
    assert!(question.contains("25 phút"), "{question}");
    w.app.answered(Question::LeaveTimer, false);
    assert_eq!(w.app.take_effects(), []);
    w.app.answered(Question::LeaveTimer, true);
    assert_eq!(w.app.take_effects(), [Effect::Quit]);
    // Nothing is counting: at once.
    let mut w = World::new();
    w.app.take_effects();
    w.app.menu_command(MenuCommand::Exit);
    assert_eq!(w.app.take_effects(), [Effect::Quit]);
}

#[test]
fn tat_hen_gio_hoac_dong_ho_khi_dang_dem_thi_hen_gio_dung() {
    for field in [FieldId::WidgetTimer, FieldId::WidgetClock] {
        let mut w = counting();
        w.open_page(4);
        assert!(w.is_on(field));
        w.app.take_effects();
        w.toggle(field, false);
        let stops = w.app.take_effects().contains(&Effect::CountdownTimer(None));
        assert!(stops, "{field:?}");
        assert_eq!(w.widget().timer, None);
        assert_eq!(w.widget().page, None);
        w.ask(TimerInput::Open);
        assert_eq!(w.widget().page, None);
    }
    let mut w = World::new();
    w.open_page(4);
    w.toggle(FieldId::WidgetClock, false);
    assert!(
        !w.field(FieldId::WidgetTimer).unwrap().enabled,
        "it lies on the clock"
    );
}

#[test]
fn hen_gio_khong_ghi_gi_ra_dia_chi_luu_lua_chon_bat_tat() {
    let mut w = counting();
    w.app.timer_due(after(25 * MINUTE));
    assert_eq!(w.settings.borrow().saves, 0);
    let off = UserSettings::default().with(SettingChange::WidgetTimer(false));
    let read = decode_settings(encode_settings(&off).as_bytes()).unwrap();
    assert_eq!((read.value, read.some_reset), (off, false));
    let old = decode_settings(b"schema = 1\n[widget]\nclock = true\n").unwrap();
    assert!(old.value.utilities.timer && !old.some_reset);
}

#[test]
fn giao_dien_tieng_anh_thi_hen_gio_cung_tieng_anh() {
    let mut w = counting();
    w.open_page(3);
    w.select(FieldId::Language, 1);
    assert_eq!(w.timer().labels.presets[0], "5 min");
    assert_eq!(w.left(&after(0)).1, "Ends at 11:33 · set to 25 min");
    w.app.take_effects();
    w.app.timer_due(after(25 * MINUTE));
    let told = "Time is up: 25 min, set at 11:08, ended at 11:33.".to_owned();
    assert_eq!(w.app.take_effects(), [Effect::Ring(told)]);
    assert_eq!(w.label(), Some("Time up"));
}

#[test]
fn bam_vao_gio_lan_nua_thi_dong_trang() {
    let mut w = opened();
    w.ask(TimerInput::Open);
    assert_eq!(w.widget().page, None);
    w.ask(TimerInput::Open);
    w.ask(TimerInput::Close);
    assert_eq!(w.widget().page, None);
}

#[test]
fn trang_hen_gio_chon_duoc_dem_nguoc_hoac_bam_gio() {
    let mut w = opened();
    assert_eq!(w.timer().part, TimerPart::Countdown);
    w.ask(TimerInput::Start(25, after(0)));
    w.ask(TimerInput::Choose(TimerPart::Stopwatch));
    assert_eq!(w.timer().part, TimerPart::Stopwatch);
    assert_eq!(w.left(&after(MINUTE)).0, "24:00", "it goes on");
    w.ask(TimerInput::Choose(TimerPart::Countdown));
    assert_eq!(w.timer().part, TimerPart::Countdown);
}
