//! Feature-Test — typed characters never leave the processing of a key: not in events,
//! errors, nor in the `Debug` output of any public type (canary).

mod common;

use common::*;
use windows_input_integration::application::{InputCoordinatorFactory, OptionsRejected};
use windows_input_integration::domain::chord::{ChordKey, Shortcut, ToggleChord};
use windows_input_integration::domain::keystroke::{KeyKind, KeyStroke, Modifiers};
use windows_input_integration::domain::options::InputOptions;

/// Canary letters: never part of any identifier, profile name or event name used here.
const CANARY: &str = "qqjjwwqjw";

#[test]
fn ky_tu_danh_dau_khong_xuat_hien_trong_su_kien_loi_hay_debug_cua_kieu_cong_khai() {
    let mut h = Harness::new();
    h.enter(&notepad());
    h.type_text("vieetj ");
    h.type_text(CANARY);
    h.ctrl_shift();
    h.ctrl_shift();
    h.enter(&chrome_address_bar());
    h.type_text(CANARY);
    let mut dumps = vec![
        format!("{:?}", h.take_events()),
        format!("{:?}", h.pipeline.coordinator()),
        format!("{:?}", KeyStroke::down(kind_of('q'))),
        format!("{:?}", KeyKind::Boundary('j')),
        format!("{:?}", chrome_address_bar().context),
    ];
    let bad = InputOptions {
        toggle_chord: ToggleChord::Custom(Shortcut {
            modifiers: Modifiers::NONE,
            key: ChordKey::letter('q'),
        }),
        ..InputOptions::default()
    };
    let err: OptionsRejected = InputCoordinatorFactory::validate_options(&bad, &[]).unwrap_err();
    dumps.push(format!("{err:?} {err}"));
    for dump in dumps {
        for needle in ["qqj", "ệ", "vieetj", "'q'", "'j'"] {
            assert!(!dump.contains(needle), "{needle} leaked in {dump}");
        }
    }
}

#[test]
fn bo_dieu_phoi_khong_giu_ky_tu_ngoai_tu_dang_go() {
    let mut h = Harness::new();
    h.enter(&notepad());
    h.type_text("vieetj nam");
    assert!(
        h.pipeline.coordinator().composing_len() <= 3,
        "only the current word 'nam' may be buffered"
    );
    h.click();
    assert_eq!(h.pipeline.coordinator().composing_len(), 0);
}
