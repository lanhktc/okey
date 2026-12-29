//! Feature-Test — Vietnamese/English toggle chord.

mod common;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc;

use common::*;
use typing_engine::InputMode;
use windows_input_integration::application::{
    HookVerdict, InputCommand, InputCoordinatorFactory, InputRuntime, InputService,
    OptionsRejected, ServiceStopped,
};
use windows_input_integration::domain::chord::{
    ChordKey, ChordRejection, LayoutHotkey, Shortcut, ToggleChord, conflicts_with_layout_hotkeys,
};
use windows_input_integration::domain::events::InputEvent;
use windows_input_integration::domain::keystroke::{KeyKind, KeyStroke, ModifierKey, Modifiers};
use windows_input_integration::domain::mode::ModeSource;
use windows_input_integration::domain::options::InputOptions;

const CS: Modifiers = Modifiers {
    ctrl: true,
    shift: true,
    alt: false,
    win: false,
};
const ALT: Modifiers = Modifiers {
    ctrl: false,
    shift: false,
    alt: true,
    win: false,
};

#[test]
fn nhan_roi_nha_ctrl_shift_khong_kem_phim_khac_thi_che_do_dao_va_bieu_tuong_khay_duoc_bao_ngay() {
    let mut h = Harness::new();
    h.enter(&notepad());
    h.take_events();
    h.ctrl_shift();
    assert_eq!(h.mode(), InputMode::English);
    assert_eq!(
        h.take_events(),
        vec![InputEvent::ModeChanged {
            mode: InputMode::English,
            source: ModeSource::UserToggle
        }]
    );
    h.type_text("aa");
    assert_eq!(h.content(), "aa");
    h.ctrl_shift();
    assert_eq!(h.mode(), InputMode::Vietnamese);
}

#[test]
fn ctrl_shift_t_khong_doi_che_do_va_phim_tat_cua_ung_dung_van_hoat_dong() {
    let mut h = Harness::new();
    h.enter(&notepad());
    h.key(KeyStroke::down(KeyKind::Modifier(ModifierKey::Ctrl)));
    h.key(KeyStroke::down(KeyKind::Modifier(ModifierKey::Shift)));
    assert_eq!(h.key(chord_key('t', CS)), HookVerdict::Pass);
    assert_eq!(h.key(KeyStroke::up(kind_of('t'))), HookVerdict::Pass);
    h.key(KeyStroke::up(KeyKind::Modifier(ModifierKey::Shift)));
    h.key(KeyStroke::up(KeyKind::Modifier(ModifierKey::Ctrl)));
    assert_eq!(h.mode(), InputMode::Vietnamese);
}

#[test]
fn alt_z_doi_che_do_va_phim_z_khong_toi_ung_dung() {
    let mut h = Harness::with_options(InputOptions {
        toggle_chord: ToggleChord::AltZ,
        ..InputOptions::default()
    });
    h.enter(&notepad());
    assert_eq!(
        h.key(KeyStroke::down(KeyKind::Modifier(ModifierKey::Alt))),
        HookVerdict::Pass
    );
    assert_eq!(h.key(chord_key('z', ALT)), HookVerdict::Swallow);
    assert_eq!(h.key(KeyStroke::up(kind_of('z'))), HookVerdict::Swallow);
    assert_eq!(
        h.key(KeyStroke::up(KeyKind::Modifier(ModifierKey::Alt))),
        HookVerdict::Pass
    );
    assert_eq!(h.mode(), InputMode::English);
    assert_eq!(h.content(), "");
}

#[test]
fn to_hop_tu_dat_hoat_dong() {
    let chord = ToggleChord::Custom(Shortcut {
        modifiers: CS,
        key: Some(ChordKey::Function(9)),
    });
    let mut h = Harness::with_options(InputOptions {
        toggle_chord: chord,
        ..InputOptions::default()
    });
    h.enter(&notepad());
    assert_eq!(
        h.key(KeyStroke::down(KeyKind::Function(9)).with_modifiers(CS)),
        HookVerdict::Swallow
    );
    assert_eq!(h.mode(), InputMode::English);
}

#[test]
fn doi_che_do_thi_tu_dang_go_bi_bo() {
    let mut h = Harness::new();
    h.enter(&notepad());
    h.type_text("vie");
    h.ctrl_shift();
    h.ctrl_shift();
    h.type_text("e");
    assert_eq!(h.content(), "viee");
}

#[test]
fn khay_doi_che_do_cung_phat_su_kien_cho_bieu_tuong() {
    let mut h = Harness::new();
    h.enter(&notepad());
    h.take_events();
    h.command(InputCommand::SetMode(InputMode::English));
    assert_eq!(
        h.take_events(),
        vec![InputEvent::ModeChanged {
            mode: InputMode::English,
            source: ModeSource::Tray
        }]
    );
    h.command(InputCommand::SetMode(InputMode::English));
    assert!(h.take_events().is_empty(), "no event when nothing changes");
}

#[test]
fn to_hop_tu_dat_khong_co_phim_bo_tro_hoac_trung_phim_tat_bi_tu_choi_truoc_khi_luu() {
    let utility = Shortcut {
        modifiers: ALT,
        key: ChordKey::letter('n'),
    };
    let cases = [
        (
            Shortcut {
                modifiers: Modifiers::NONE,
                key: ChordKey::letter('k'),
            },
            ChordRejection::NoModifier,
        ),
        (
            Shortcut {
                modifiers: Modifiers {
                    ctrl: true,
                    ..Modifiers::NONE
                },
                key: ChordKey::letter('v'),
            },
            ChordRejection::SystemShortcut,
        ),
        (utility, ChordRejection::UtilityShortcut),
    ];
    for (shortcut, reason) in cases {
        let options = InputOptions {
            toggle_chord: ToggleChord::Custom(shortcut),
            ..InputOptions::default()
        };
        assert_eq!(
            InputCoordinatorFactory::validate_options(&options, &[utility]),
            Err(OptionsRejected::Chord(reason))
        );
    }
}

/// Runtime that records the commands it would send to the input thread.
struct RecordingRuntime {
    sent: Rc<RefCell<Vec<String>>>,
    stopped: bool,
}

impl InputRuntime for RecordingRuntime {
    fn send(&mut self, command: InputCommand) -> Result<(), ServiceStopped> {
        if self.stopped {
            return Err(ServiceStopped);
        }
        self.sent.borrow_mut().push(format!("{command:?}"));
        Ok(())
    }
    fn shutdown(&mut self) {
        self.stopped = true;
    }
}

#[test]
fn cai_dat_luu_phim_chuyen_qua_dich_vu_thi_phim_sai_bi_tu_choi_va_phim_dung_duoc_ap() {
    let sent = Rc::new(RefCell::new(Vec::new()));
    let (_tx, rx) = mpsc::channel();
    let utility = Shortcut {
        modifiers: ALT,
        key: ChordKey::letter('n'),
    };
    let mut service = InputService::new(
        Box::new(RecordingRuntime {
            sent: sent.clone(),
            stopped: false,
        }),
        rx,
        windows_input_integration::infrastructure::product_profiles::builtin_profiles(),
        vec![utility],
    );
    let bad = InputOptions {
        toggle_chord: ToggleChord::Custom(utility),
        ..InputOptions::default()
    };
    assert_eq!(
        service.set_options(bad),
        Err(OptionsRejected::Chord(ChordRejection::UtilityShortcut).into())
    );
    assert!(sent.borrow().is_empty());
    service
        .set_options(InputOptions {
            toggle_chord: ToggleChord::AltZ,
            ..InputOptions::default()
        })
        .unwrap();
    service.set_mode(InputMode::English).unwrap();
    assert_eq!(sent.borrow().len(), 2);
    service.stop();
}

#[test]
fn canh_bao_khi_phim_chuyen_trung_phim_doi_bo_cuc_ban_phim_cua_windows() {
    assert!(conflicts_with_layout_hotkeys(
        ToggleChord::CtrlShift,
        &[LayoutHotkey::CtrlShift],
        2
    ));
    assert!(!conflicts_with_layout_hotkeys(
        ToggleChord::CtrlShift,
        &[LayoutHotkey::CtrlShift],
        1
    ));
    assert!(!conflicts_with_layout_hotkeys(
        ToggleChord::AltZ,
        &[LayoutHotkey::AltShift],
        2
    ));
}

#[test]
fn alt_z_gui_phim_che_de_ung_dung_khong_mo_thanh_menu_khi_nha_alt() {
    let mut h = Harness::with_options(InputOptions {
        toggle_chord: ToggleChord::AltZ,
        ..InputOptions::default()
    });
    h.enter(&notepad());
    h.key(KeyStroke::down(KeyKind::Modifier(ModifierKey::Alt)));
    h.key(chord_key('z', ALT));
    assert_eq!(h.masks.get(), 1);
    // Ctrl+Shift needs no mask (it opens no menu).
    let mut h2 = Harness::new();
    h2.enter(&notepad());
    h2.ctrl_shift();
    assert_eq!(h2.masks.get(), 0);
}
