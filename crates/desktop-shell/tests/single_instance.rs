//! Feature-Test — only one OKey runs, other input methods are pointed out.
#![allow(clippy::unwrap_used, reason = "tests")]

mod common;

use common::*;
use desktop_shell::application::launch::{
    InstanceGate, Launch, decide_launch, decide_start, keep_others_away,
};
use desktop_shell::application::settings_form::FieldId;
use desktop_shell::application::shell::Effect;

/// Another copy: `lock` is held until that many pauses passed, `answers` from that many on.
struct Other {
    releases_after: Option<u32>,
    answers_after: Option<u32>,
    pauses: u32,
    signals: u32,
    releases: u32,
}

impl InstanceGate for Other {
    fn acquire(&mut self) -> bool {
        self.releases_after.is_some_and(|n| self.pauses >= n)
    }
    fn release(&mut self) {
        self.releases += 1;
    }
    fn signal_running(&mut self) -> bool {
        let reached = self.answers_after.is_some_and(|n| self.pauses >= n);
        self.signals += u32::from(reached);
        reached
    }
    fn pause(&mut self) {
        self.pauses += 1;
    }
}

fn other(releases_after: Option<u32>, answers_after: Option<u32>) -> Other {
    Other {
        releases_after,
        answers_after,
        pauses: 0,
        signals: 0,
        releases: 0,
    }
}

#[test]
fn chua_co_ban_nao_chay_thi_okey_chay_ngay() {
    let mut gate = other(Some(0), None);
    assert_eq!(decide_launch(&mut gate), Launch::Run);
    assert_eq!((gate.pauses, gate.signals), (0, 0));
}

#[test]
fn mo_lai_khi_dang_chay_thi_bao_ban_dang_chay_roi_thoat_khong_co_ban_thu_hai() {
    let mut gate = other(None, Some(0));
    assert_eq!(decide_launch(&mut gate), Launch::HandedOver);
    assert_eq!(gate.signals, 1);
}

#[test]
fn ban_dang_chay_dang_khoi_dong_hoac_dang_thoat_thi_cho_mot_chut() {
    assert_eq!(
        decide_launch(&mut other(None, Some(5))),
        Launch::HandedOver,
        "still starting"
    );
    assert_eq!(
        decide_launch(&mut other(Some(5), None)),
        Launch::Run,
        "was exiting"
    );
}

#[test]
fn ban_dang_chay_khong_tra_loi_thi_bao_nguoi_dung_chu_khong_chay_ban_thu_hai() {
    let mut gate = other(None, None);
    assert_eq!(decide_launch(&mut gate), Launch::Stuck);
    assert!(gate.pauses < 20, "about two seconds at most");
}

#[test]
fn ban_dang_chay_mo_widget_khi_okey_duoc_mo_lai() {
    let mut w = World::new();
    w.app.second_instance_started();
    assert!(w.app.take_effects().contains(&Effect::RaiseWidget));
    assert!(w.widget_is_open());
    // Already open: it stays open and comes to the front.
    w.app.second_instance_started();
    assert!(w.app.take_effects().contains(&Effect::RaiseWidget));
    assert!(w.widget_is_open());
    assert!(w.app.settings_view().is_none());
    assert_eq!(w.input.borrow().starts, 1);
}

#[test]
fn phat_hien_bo_go_khac_thi_canh_bao_mot_lan_va_ghi_trong_cai_dat() {
    let mut w = World::new();
    w.app.processes_listed([
        "explorer.exe",
        "UniKeyNT.exe",
        "EVKey64.exe",
        "UniKeyNT.exe",
    ]);
    let notes = w.notifications();
    assert_eq!(notes.len(), 1);
    assert!(notes[0].contains("UniKey, EVKey"));
    w.open_page(3);
    assert!(w.note(FieldId::OtherImeNote).unwrap().contains("UniKey"));
}

#[test]
fn khong_co_bo_go_khac_thi_khong_canh_bao() {
    let mut w = World::new();
    w.app.processes_listed(["explorer.exe", "okey.exe"]);
    assert!(w.app.take_effects().is_empty());
    w.open_page(3);
    assert!(w.field(FieldId::OtherImeNote).is_none());
}

#[test]
fn tat_bo_go_kia_roi_mo_lai_cai_dat_thi_dong_canh_bao_bien_mat() {
    let mut w = World::new();
    w.app.processes_listed(["UniKeyNT.exe"]);
    assert_eq!(w.notifications().len(), 1);
    w.open_page(3);
    // The list is read again when the window opens; the notification is not repeated.
    w.app.processes_listed(["UniKeyNT.exe"]);
    assert!(w.notifications().is_empty());
    w.app.processes_listed(["explorer.exe"]);
    assert!(w.field(FieldId::OtherImeNote).is_none());
}

/// The lock of an update: answers in this order, then with the last one.
struct Watch {
    free: Vec<bool>,
    asked: usize,
    held: bool,
}

impl InstanceGate for Watch {
    fn acquire(&mut self) -> bool {
        let answer = self.free.get(self.asked).or(self.free.last());
        self.asked += 1;
        self.held = answer.copied().unwrap();
        self.held
    }
    fn release(&mut self) {
        self.held = false;
    }
    fn signal_running(&mut self) -> bool {
        false
    }
    fn pause(&mut self) {}
}

fn watch(free: &[bool]) -> Watch {
    Watch {
        free: free.to_vec(),
        asked: 0,
        held: false,
    }
}

// Going back to the previous version.
#[test]
fn dang_doi_ban_ma_mo_okey_lan_nua_thi_ban_thu_ba_thoat_khong_dung_toi_gi() {
    // Both versions are at work.
    let (mut main, mut lock) = (other(Some(0), None), watch(&[false]));
    assert_eq!(
        decide_start(&mut main, &mut lock, false),
        Launch::HandedOver
    );
    assert_eq!(main.releases, 0, "never taken");
    // It got in just when the previous version gave up its lock.
    let (mut main, mut lock) = (other(Some(3), None), watch(&[true, false]));
    assert_eq!(
        decide_start(&mut main, &mut lock, false),
        Launch::HandedOver
    );
    assert_eq!(main.releases, 1, "given back to the new version");
    // The new version itself does not look at the lock.
    let (mut main, mut lock) = (other(Some(3), None), watch(&[false]));
    assert_eq!(decide_start(&mut main, &mut lock, true), Launch::Run);
    // No update: as always.
    let (mut main, mut lock) = (other(Some(0), None), watch(&[true]));
    assert_eq!(decide_start(&mut main, &mut lock, false), Launch::Run);
    assert!(!lock.held && main.releases == 0);
    let mut main = other(None, None);
    assert_eq!(decide_start(&mut main, &mut lock, false), Launch::Stuck);
}

#[test]
fn ban_cu_chi_doi_ban_khi_da_giu_duoc_khoa_ngan_ban_thu_ba() {
    let mut lock = watch(&[false, false, true]);
    assert!(keep_others_away(&mut lock) && lock.held);
    assert!(!keep_others_away(&mut watch(&[false])));
}
