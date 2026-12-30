//! Feature-Test — the stopwatch on the page of the timer: it counts up whatever the widget does.
//!
//! @aidlc-story US-desktop-shell-stopwatch
#![allow(clippy::unwrap_used, clippy::panic, reason = "tests")]

mod common;

use common::*;
use desktop_shell::application::clock::ClockTime;
use desktop_shell::application::countdown::{Now, TimerBadge, TimerInput, TimerPart, TimerView};
use desktop_shell::application::menu::MenuCommand;
use desktop_shell::application::settings_form::FieldId;
use desktop_shell::application::shell::{Effect, Question};
use desktop_shell::application::widget::{PageView, WidgetInput};

const SECOND: u64 = 1000;
const MINUTE: u64 = 60 * SECOND;
const HOUR: u64 = 60 * MINUTE;
/// The computer has been on for a while.
const START: u64 = 5_000_000;

/// `ms` after the stopwatch was started. The clock of the computer stands still: nothing here
/// may depend on it.
fn after(ms: u64) -> Now {
    Now {
        ticks: START + ms,
        time: ClockTime {
            year: 2026,
            month: 12,
            day: 30,
            weekday: 3,
            hour: 9,
            minute: 0,
            second: 0,
            millisecond: 0,
        },
    }
}

/// The page is open at the stopwatch.
fn opened() -> World {
    let mut w = World::new();
    w.open_widget();
    w.ask(TimerInput::Open);
    w.ask(TimerInput::Choose(TimerPart::Stopwatch));
    w
}

fn counting() -> World {
    let mut w = opened();
    w.ask(TimerInput::Toggle(after(0)));
    w
}

trait Watch {
    fn ask(&mut self, input: TimerInput);
    fn page(&self) -> TimerView;
    /// What the page shows at a moment.
    fn shown(&self, now: &Now) -> String;
    /// The number and the time of every session on the page.
    fn sessions(&self, now: &Now) -> Vec<(u8, String)>;
    /// Number of the session the buttons are about.
    fn chosen(&self) -> u8;
    /// What stands beside the time at a moment; `None`: nothing.
    fn beside_the_time(&self, now: &Now) -> Option<String>;
    /// The question before leaving; `None`: OKey ends at once.
    fn question(&mut self) -> Option<String>;
}

impl Watch for World {
    fn ask(&mut self, input: TimerInput) {
        // What the host is asked to do stays there to be looked at.
        self.app.widget_used(WidgetInput::Timer(input));
    }

    fn page(&self) -> TimerView {
        match self.widget().page {
            Some(PageView::Timer(view)) => view,
            _ => panic!("the page is closed"),
        }
    }

    fn shown(&self, now: &Now) -> String {
        self.page().watch().words(now)
    }

    fn sessions(&self, now: &Now) -> Vec<(u8, String)> {
        let page = self.page();
        let sessions = page.watches.sessions().iter();
        sessions.map(|s| (s.number, s.watch.words(now))).collect()
    }

    fn chosen(&self) -> u8 {
        self.page().watches.chosen().number
    }

    fn beside_the_time(&self, now: &Now) -> Option<String> {
        match self.widget().timer.unwrap() {
            TimerBadge::Idle => None,
            TimerBadge::Running(running) => Some(running.words(now, self.app.language()).left),
            TimerBadge::Watch(watch) => Some(watch.words(now)),
            TimerBadge::Over => Some("over".into()),
        }
    }

    fn question(&mut self) -> Option<String> {
        self.app.take_effects();
        self.app.menu_command(MenuCommand::Exit);
        match &self.app.take_effects()[..] {
            [Effect::Quit] => None,
            [Effect::Ask(Question::LeaveTimer, question)] => Some(question.clone()),
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn bam_bat_dau_thi_dem_xuoi_tung_giay() {
    let mut w = opened();
    assert_eq!(w.shown(&after(0)), "00:00");
    assert_eq!(w.page().labels.go(&w.page().watch()), "Bắt đầ&u");
    w.ask(TimerInput::Toggle(after(0)));
    assert_eq!(w.page().labels.go(&w.page().watch()), "Tạm &dừng");
    assert_eq!(w.shown(&after(999)), "00:00");
    assert_eq!(w.shown(&after(SECOND)), "00:01");
    assert_eq!(w.shown(&after(12 * MINUTE + 31 * SECOND)), "12:31");
    // The next look is due when another second is full, not in a fixed rhythm.
    assert_eq!(w.page().watch().ms_to_next_second(&after(400)), 600);
    assert_eq!(w.page().watch().ms_to_next_second(&after(SECOND)), 1000);
}

#[test]
fn tam_dung_thi_so_dung_yen_va_tiep_tuc_thi_dem_tiep() {
    let mut w = counting();
    w.ask(TimerInput::Toggle(after(10 * SECOND + 700)));
    assert!(!w.page().watch().is_running());
    assert_eq!(w.shown(&after(HOUR)), "00:10");
    assert_eq!(w.page().labels.go(&w.page().watch()), "Tiế&p tục");
    w.ask(TimerInput::Toggle(after(HOUR)));
    assert_eq!(w.shown(&after(HOUR)), "00:10");
    // The part of a second before the pause is not lost.
    assert_eq!(w.shown(&after(HOUR + 300)), "00:11");
}

#[test]
fn dat_lai_thi_ve_khong_va_dung() {
    let mut w = opened();
    assert!(w.page().watch().is_unused(), "nothing to set back");
    for paused in [false, true] {
        w.ask(TimerInput::Toggle(after(0)));
        if paused {
            w.ask(TimerInput::Toggle(after(MINUTE)));
        }
        assert!(!w.page().watch().is_unused());
        w.ask(TimerInput::Reset);
        assert!(w.page().watch().is_unused() && !w.page().watch().is_running());
        assert_eq!(w.shown(&after(HOUR)), "00:00");
    }
}

#[test]
fn hon_mot_tieng_thi_ghi_ca_gio_va_khong_vuot_99_59_59() {
    let w = counting();
    assert_eq!(w.shown(&after(HOUR - 1)), "59:59");
    assert_eq!(w.shown(&after(HOUR)), "1:00:00");
    assert_eq!(w.shown(&after(100 * HOUR - 1)), "99:59:59");
    assert_eq!(w.shown(&after(1000 * HOUR)), "99:59:59");
}

#[test]
fn thu_gon_widget_van_dem_va_mo_lai_thi_thay_dung_so() {
    let mut w = counting();
    w.used(WidgetInput::Collapse);
    w.open_widget();
    assert_eq!(w.widget().page, None);
    assert_eq!(w.beside_the_time(&after(MINUTE)), Some("01:00".into()));
    w.ask(TimerInput::Open);
    assert_eq!(w.shown(&after(MINUTE)), "01:00");
}

#[test]
fn bam_gio_khong_xin_windows_mot_lan_bao_nao() {
    let mut w = opened();
    w.app.take_effects();
    w.ask(TimerInput::Toggle(after(0)));
    w.used(WidgetInput::Collapse);
    // The host asks this after a sleep, too.
    w.app.timer_due(after(HOUR));
    assert_eq!(w.app.take_effects(), []);
    assert_eq!(
        w.app.button_view().label.map(|l| l.text),
        Some("Telex"),
        "the button says how one types"
    );
}

#[test]
fn doi_gio_may_khi_dang_bam_gio_thi_so_khong_sai_va_may_ngu_van_tinh() {
    let w = counting();
    let mut now = after(5 * MINUTE);
    (now.time.day, now.time.hour) = (29, 23);
    assert_eq!(w.shown(&now), "05:00");
    // Awake after a night: the clock of Windows counted on.
    assert_eq!(w.shown(&after(8 * HOUR)), "8:00:00");
}

#[test]
fn hen_gio_va_bam_gio_cung_chay_thi_canh_dong_ho_hien_dem_nguoc() {
    let mut w = counting();
    w.ask(TimerInput::Choose(TimerPart::Countdown));
    w.ask(TimerInput::Start(5, after(0)));
    let now = after(MINUTE);
    assert_eq!(w.beside_the_time(&now), Some("04:00".into()));
    assert_eq!(w.shown(&now), "01:00", "both go on");
    // Over is news and stays there until it was seen.
    w.app.timer_due(after(5 * MINUTE));
    assert_eq!(w.beside_the_time(&now), Some("over".into()));
    for _ in 0..2 {
        w.used(WidgetInput::Collapse);
        w.open_widget();
    }
    assert_eq!(w.beside_the_time(&now), Some("01:00".into()));
}

#[test]
fn tam_dung_thi_canh_dong_ho_khong_hien_so() {
    let mut w = counting();
    assert_eq!(w.beside_the_time(&after(SECOND)), Some("00:01".into()));
    w.ask(TimerInput::Toggle(after(SECOND)));
    assert_eq!(w.beside_the_time(&after(SECOND)), None);
    assert_eq!(w.shown(&after(SECOND)), "00:01");
}

#[test]
fn bam_vao_gio_thi_mo_phan_dang_hien() {
    let part = |w: &mut World| {
        w.ask(TimerInput::Close);
        w.ask(TimerInput::Open);
        w.page().part
    };
    let mut w = World::new();
    w.open_widget();
    assert_eq!(part(&mut w), TimerPart::Countdown);
    let mut w = counting();
    assert_eq!(part(&mut w), TimerPart::Stopwatch);
    w.ask(TimerInput::Choose(TimerPart::Countdown));
    w.ask(TimerInput::Start(5, after(0)));
    w.ask(TimerInput::Choose(TimerPart::Stopwatch));
    assert_eq!(part(&mut w), TimerPart::Countdown);
    // Nothing stands there.
    let mut w = counting();
    w.ask(TimerInput::Toggle(after(SECOND)));
    assert_eq!(part(&mut w), TimerPart::Countdown);
}

#[test]
fn doi_phan_thi_khong_phan_nao_dung() {
    let mut w = counting();
    w.ask(TimerInput::Choose(TimerPart::Countdown));
    w.ask(TimerInput::Typed("7".into()));
    w.ask(TimerInput::Choose(TimerPart::Stopwatch));
    assert!(w.page().watch().is_running());
    w.ask(TimerInput::Choose(TimerPart::Countdown));
    assert_eq!(w.page().typed, "7", "what was typed is still there");
    assert_eq!(w.page().labels.parts, ["Đếm ngược", "&Bấm giờ"]);
}

#[test]
fn dang_bam_gio_ma_thoat_thi_hoi_lai_va_tam_dung_thi_khong_hoi() {
    let mut w = counting();
    let question = w.question().unwrap();
    assert!(question.starts_with("Đang bấm giờ."), "{question}");
    w.app.answered(Question::LeaveTimer, false);
    assert_eq!(w.app.take_effects(), []);
    assert!(w.page().watch().is_running());
    w.app.answered(Question::LeaveTimer, true);
    assert_eq!(w.app.take_effects(), [Effect::Quit]);
    // Both: one question about both.
    let mut w = counting();
    w.ask(TimerInput::Start(25, after(0)));
    let question = w.question().unwrap();
    assert!(question.contains("25 phút") && question.contains("bấm giờ"));
    let mut w = counting();
    w.ask(TimerInput::Toggle(after(MINUTE)));
    assert_eq!(w.question(), None);
}

#[test]
fn tat_hen_gio_hoac_dong_ho_thi_bam_gio_dung() {
    for field in [FieldId::WidgetTimer, FieldId::WidgetClock] {
        let mut w = counting();
        w.open_page(4);
        w.toggle(field, false);
        assert_eq!((w.widget().timer, w.widget().page), (None, None));
        w.toggle(field, true);
        assert_eq!(w.beside_the_time(&after(MINUTE)), None, "{field:?}");
        w.ask(TimerInput::Open);
        assert!(w.page().watch().is_unused(), "{field:?}");
    }
}

#[test]
fn bam_gio_khong_ghi_gi_ra_dia() {
    let mut w = counting();
    w.ask(TimerInput::Toggle(after(MINUTE)));
    w.ask(TimerInput::Reset);
    w.used(WidgetInput::Collapse);
    assert_eq!(w.settings.borrow().saves, 0);
}

#[test]
fn giao_dien_tieng_anh_thi_bam_gio_cung_tieng_anh() {
    let mut w = counting();
    w.open_page(3);
    w.select(FieldId::Language, 1);
    let page = w.page();
    assert_eq!(page.labels.parts, ["Countdown", "Stop&watch"]);
    assert_eq!(page.labels.go(&page.watch()), "&Pause");
    let question = w.question().unwrap();
    assert!(question.starts_with("The stopwatch is running."));
    w.ask(TimerInput::Start(25, after(0)));
    let question = w.question().unwrap();
    assert!(question.contains("25 min") && question.contains("stopwatch"));
}

/// Three sessions that began one minute after the other; the third is chosen.
fn three() -> World {
    let mut w = counting();
    w.ask(TimerInput::Add(after(MINUTE)));
    w.ask(TimerInput::Add(after(2 * MINUTE)));
    w
}

fn numbered(sessions: &[(u8, &str)]) -> Vec<(u8, String)> {
    sessions.iter().map(|(n, t)| (*n, (*t).into())).collect()
}

#[test]
fn them_phien_thi_phien_moi_chay_ngay_va_phien_cu_van_chay() {
    let mut w = counting();
    w.ask(TimerInput::Add(after(MINUTE)));
    assert_eq!(w.chosen(), 2);
    assert!(w.page().watch().is_running());
    let now = after(3 * MINUTE);
    assert_eq!(w.sessions(&now), numbered(&[(1, "03:00"), (2, "02:00")]));
    assert_eq!(w.page().rows, ["Phiên 1\nđang chạy", "Phiên 2\nđang chạy"]);
}

#[test]
fn tam_dung_hay_dat_lai_mot_phien_thi_cac_phien_khac_khong_doi() {
    let mut w = three();
    w.ask(TimerInput::Pick(2));
    assert_eq!(w.chosen(), 2);
    w.ask(TimerInput::Toggle(after(3 * MINUTE)));
    let now = after(10 * MINUTE);
    let paused = numbered(&[(1, "10:00"), (2, "02:00"), (3, "08:00")]);
    assert_eq!(w.sessions(&now), paused);
    let rows = w.page().rows;
    assert_eq!(rows[1], "Phiên 2\ntạm dừng");
    w.ask(TimerInput::Reset);
    assert_eq!(w.page().rows[1], "Phiên 2\nchưa chạy");
    let reset = numbered(&[(1, "10:00"), (2, "00:00"), (3, "08:00")]);
    assert_eq!(w.sessions(&now), reset);
}

#[test]
fn bam_icon_dau_dong_thi_phien_do_duoc_chon_va_chay_hoac_dung_ngay() {
    let mut w = three();
    w.ask(TimerInput::ToggleOne(1, after(5 * MINUTE)));
    assert_eq!(w.chosen(), 1);
    assert!(!w.page().watch().is_running());
    w.ask(TimerInput::ToggleOne(1, after(6 * MINUTE)));
    assert!(w.page().watch().is_running());
    let now = after(7 * MINUTE);
    let all = numbered(&[(1, "06:00"), (2, "06:00"), (3, "05:00")]);
    assert_eq!(w.sessions(&now), all);
    // Removed in the meantime.
    w.ask(TimerInput::ToggleOne(5, now));
    w.ask(TimerInput::Pick(5));
    assert_eq!((w.chosen(), w.sessions(&now)), (1, all));
}

#[test]
fn toi_da_nam_phien_thi_khong_them_duoc_nua() {
    let mut w = counting();
    for _ in 0..4 {
        assert!(w.page().watches.can_add());
        w.ask(TimerInput::Add(after(0)));
    }
    assert!(!w.page().watches.can_add());
    w.ask(TimerInput::Pick(3));
    w.ask(TimerInput::Add(after(MINUTE)));
    assert_eq!((w.sessions(&after(0)).len(), w.chosen()), (5, 3));
}

#[test]
fn xoa_mot_phien_thi_so_cua_no_danh_lai_cho_phien_moi() {
    let mut w = three();
    w.ask(TimerInput::Pick(2));
    w.ask(TimerInput::Remove);
    assert_eq!(w.chosen(), 3, "the one that follows");
    let now = after(4 * MINUTE);
    assert_eq!(w.sessions(&now), numbered(&[(1, "04:00"), (3, "02:00")]));
    w.ask(TimerInput::Add(now));
    assert_eq!(w.chosen(), 2);
    let all = numbered(&[(1, "04:00"), (2, "00:00"), (3, "02:00")]);
    assert_eq!(w.sessions(&now), all, "in the order of their numbers");
    w.ask(TimerInput::Pick(3));
    w.ask(TimerInput::Remove);
    assert_eq!(w.chosen(), 2, "none follows: the one before");
}

#[test]
fn chi_con_mot_phien_thi_khong_xoa_duoc() {
    let mut w = three();
    w.ask(TimerInput::Remove);
    w.ask(TimerInput::Remove);
    assert!(!w.page().watches.can_remove());
    w.ask(TimerInput::Remove);
    let now = after(MINUTE);
    assert_eq!(w.sessions(&now), numbered(&[(1, "01:00")]));
}

#[test]
fn canh_dong_ho_hien_phien_dang_chay_duoc_bam_chay_gan_nhat() {
    let mut w = three();
    let now = after(10 * MINUTE);
    assert_eq!(w.beside_the_time(&now), Some("08:00".into()));
    // Which one is chosen does not matter.
    w.ask(TimerInput::Pick(1));
    assert_eq!(w.beside_the_time(&now), Some("08:00".into()));
    w.ask(TimerInput::ToggleOne(3, now));
    assert_eq!(w.beside_the_time(&now), Some("09:00".into()));
    // Going on counts as starting.
    w.ask(TimerInput::ToggleOne(1, now));
    w.ask(TimerInput::ToggleOne(1, after(11 * MINUTE)));
    let now = after(12 * MINUTE);
    assert_eq!(w.beside_the_time(&now), Some("11:00".into()));
    w.ask(TimerInput::ToggleOne(1, now));
    w.ask(TimerInput::ToggleOne(2, now));
    assert_eq!(w.beside_the_time(&now), None);
}

#[test]
fn bam_vao_gio_thi_chon_phien_dang_hien_o_do() {
    let mut w = three();
    w.ask(TimerInput::Pick(1));
    w.ask(TimerInput::Close);
    w.ask(TimerInput::Open);
    assert_eq!((w.page().part, w.chosen()), (TimerPart::Stopwatch, 3));
    // The countdown stands there: the choice of a session stays as it was.
    w.ask(TimerInput::Pick(1));
    w.ask(TimerInput::Start(5, after(0)));
    w.ask(TimerInput::Close);
    w.ask(TimerInput::Open);
    assert_eq!((w.page().part, w.chosen()), (TimerPart::Countdown, 1));
}

#[test]
fn nhieu_phien_chay_van_chi_mot_nhip_moi_giay() {
    let mut w = counting();
    w.ask(TimerInput::Add(after(300)));
    w.ask(TimerInput::Add(after(700)));
    let next = |w: &World| {
        let beat = w.page().watches.beat();
        beat.map(|watch| watch.ms_to_next_second(&after(10 * SECOND)))
    };
    // The seconds of the one the buttons are about.
    assert_eq!(next(&w), Some(700));
    w.ask(TimerInput::Pick(1));
    assert_eq!(next(&w), Some(1000));
    // It stands still: those of the one started last.
    w.ask(TimerInput::Toggle(after(5 * SECOND)));
    assert_eq!(next(&w), Some(700));
    w.ask(TimerInput::ToggleOne(2, after(5 * SECOND)));
    w.ask(TimerInput::ToggleOne(3, after(5 * SECOND)));
    assert_eq!(next(&w), None);
}

#[test]
fn thoat_khi_con_phien_dang_chay_thi_hoi_mot_lan_va_noi_may_phien() {
    let mut w = three();
    let question = w.question().unwrap();
    assert!(question.starts_with("Đang bấm giờ 3 phiên."), "{question}");
    w.ask(TimerInput::ToggleOne(1, after(5 * MINUTE)));
    w.ask(TimerInput::Start(25, after(0)));
    let question = w.question().unwrap();
    assert!(question.contains("25 phút") && question.contains("2 phiên"));
    w.ask(TimerInput::Stop);
    w.ask(TimerInput::ToggleOne(2, after(5 * MINUTE)));
    let question = w.question().unwrap();
    assert!(question.starts_with("Đang bấm giờ."), "{question}");
    w.ask(TimerInput::ToggleOne(3, after(5 * MINUTE)));
    assert_eq!(w.question(), None);
}

#[test]
fn thu_gon_widget_thi_moi_phien_van_dem() {
    let mut w = three();
    w.app.take_effects();
    w.ask(TimerInput::Pick(1));
    w.used(WidgetInput::Collapse);
    assert_eq!(w.app.take_effects(), []);
    w.open_widget();
    w.ask(TimerInput::Open);
    let now = after(HOUR);
    let all = numbered(&[(1, "1:00:00"), (2, "59:00"), (3, "58:00")]);
    assert_eq!(w.sessions(&now), all);
}

#[test]
fn tat_hen_gio_thi_moi_phien_mat() {
    let mut w = three();
    w.open_page(4);
    w.toggle(FieldId::WidgetTimer, false);
    w.toggle(FieldId::WidgetTimer, true);
    w.ask(TimerInput::Open);
    assert_eq!(w.sessions(&after(HOUR)), numbered(&[(1, "00:00")]));
    assert_eq!(w.settings.borrow().saves, 2, "only the switch was saved");
}

#[test]
fn giao_dien_tieng_anh_thi_danh_sach_phien_cung_tieng_anh() {
    let mut w = three();
    w.open_page(3);
    w.select(FieldId::Language, 1);
    w.ask(TimerInput::Toggle(after(5 * MINUTE)));
    let rows = [
        "Session 1\nrunning",
        "Session 2\nrunning",
        "Session 3\npaused",
    ];
    assert_eq!(w.page().rows, rows);
    let question = w.question().unwrap();
    assert!(question.starts_with("2 stopwatch sessions are running."));
    w.ask(TimerInput::Start(25, after(0)));
    let question = w.question().unwrap();
    assert!(question.contains("25 min") && question.contains("2 stopwatch"));
}
