//! Feature-Test — typing Vietnamese in common applications through the coordinator.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test helpers: a broken expectation must abort the test"
)]

mod common;

use std::sync::Arc;

use common::*;
use typing_engine::{
    Decision, FieldContext, InputSignal, KeyInput, MacroTable, OutputCharset, TypingOptions,
    TypingSessionFactory,
};
use windows_input_integration::application::{HookVerdict, InputCommand};
use windows_input_integration::domain::app_id::AppId;
use windows_input_integration::domain::context::Privilege;
use windows_input_integration::domain::events::InputEvent;
use windows_input_integration::domain::keystroke::{
    KeyKind, KeyStroke, ModifierKey, Modifiers, NavKey,
};
use windows_input_integration::domain::options::InputOptions;
use windows_input_integration::domain::profile::{CompatProfile, DeliveryStrategy};
use windows_input_integration::domain::support::UnsupportedReason;

/// What typing-engine alone produces for the raw keys.
fn engine_output(raw: &str) -> String {
    let mut s =
        TypingSessionFactory::create(TypingOptions::default(), Arc::new(MacroTable::empty()))
            .unwrap();
    let mut out: Vec<char> = Vec::new();
    for c in raw.chars() {
        let signal = match c {
            ' ' | '\n' | '\t' => InputSignal::WordBoundary(c),
            _ => InputSignal::Char(KeyInput::new(c).unwrap()),
        };
        match s.process(signal, FieldContext::Normal) {
            Decision::PassThrough => out.push(c),
            Decision::Replace { delete, insert } => {
                out.truncate(out.len().saturating_sub(delete));
                out.extend(insert.chars());
            }
        }
    }
    out.into_iter().collect()
}

#[test]
fn go_telex_trong_notepad_thi_o_nhap_hien_dung_chu_viet() {
    let mut h = Harness::new();
    h.enter(&notepad());
    h.type_text("Tieengs Vieetj ddepj");
    assert_eq!(h.content(), "Tiếng Việt đẹp");
}

#[test]
fn bo_ca_go_chuan_qua_bo_dieu_phoi_cho_cung_ket_qua_nhu_goi_typing_engine_truc_tiep() {
    for raw in [
        "vieejt nam",
        "ddieejn thoaij",
        "tuooir trer",
        "thanhf phoos",
        "nhacj vieejt",
        "hoaf binhf",
        "chuyeenj gif",
    ] {
        let mut h = Harness::new();
        h.enter(&word());
        h.type_text(raw);
        assert_eq!(h.content(), engine_output(raw), "{raw}");
    }
}

#[test]
fn doi_cua_so_giua_tu_thi_phien_go_dat_lai_truoc_phim_dau_tien_o_cua_so_moi() {
    let mut h = Harness::new();
    h.enter(&notepad());
    h.type_text("vie");
    h.enter(&word());
    // Without a reset, "e" would complete "vie" from the other window into "viê".
    h.type_text("e");
    assert_eq!(h.content(), "e");
}

#[test]
fn phim_do_chinh_okey_gui_ra_khong_di_vao_bo_go() {
    let mut h = Harness::new();
    h.enter(&notepad());
    h.type_text("a");
    let own = KeyStroke::down(kind_of('a')).injected();
    assert_eq!(h.pipeline.handle_key(own, h.focus), HookVerdict::Pass);
    // The engine never saw the injected 'a': the next 'a' makes "â" from the first one only.
    h.type_text("a");
    assert_eq!(h.content(), "â");
}

#[test]
fn ung_dung_chua_biet_dung_ho_so_mac_dinh_xoa_lui_roi_chen() {
    let mut h = Harness::new();
    h.enter(&word());
    h.type_text("aa");
    assert_eq!(
        h.plans.borrow().as_slice(),
        &[DeliveryStrategy::BackspaceThenInsert]
    );
}

#[test]
fn ho_so_nguoi_dung_thang_ho_so_co_san_va_ho_so_theo_ung_dung_thang_theo_nhom() {
    let mut h = Harness::new();
    let chrome = AppId::from_image_path("chrome.exe").unwrap();
    let rejected = h.pipeline.coordinator().catalog().user_profiles().len();
    assert_eq!(rejected, 0);
    let user = CompatProfile::user("tat-go-chrome", vec![chrome], DeliveryStrategy::PassOnly);
    let catalog = windows_input_integration::domain::catalog::CompatProfileCatalogFactory::build(
        &windows_input_integration::infrastructure::product_profiles::builtin_profiles(),
        vec![user],
    )
    .unwrap()
    .0;
    h.command(InputCommand::SetCatalog(Arc::new(catalog)));
    h.enter(&chrome_page());
    h.type_text("aa");
    assert_eq!(
        h.content(),
        "aa",
        "the user's pass-only exception wins over the built-in browser profile"
    );
    let cat = h.pipeline.coordinator().catalog();
    assert_eq!(
        cat.resolve(AppId::from_image_path("msedge.exe").as_ref())
            .id
            .0
            .as_ref(),
        "chromium-browsers"
    );
    assert_eq!(
        cat.resolve(AppId::from_image_path("notepad.exe").as_ref())
            .id
            .0
            .as_ref(),
        "default"
    );
}

#[test]
fn phim_tat_co_ctrl_alt_win_duoc_nhuong_va_dat_lai_phien_go() {
    let mut h = Harness::new();
    h.enter(&notepad());
    h.type_text("vie");
    let ctrl = Modifiers {
        ctrl: true,
        ..Modifiers::NONE
    };
    assert_eq!(h.key(chord_key('c', ctrl)), HookVerdict::Pass);
    h.type_text("e");
    assert_eq!(
        h.content(),
        "viee",
        "the word was dropped: 'e' does not complete 'vie'"
    );
}

#[test]
fn phim_dieu_huong_va_click_chuot_dat_lai_phien_go() {
    let mut h = Harness::new();
    h.enter(&notepad());
    h.type_text("vie");
    assert_eq!(h.nav(NavKey::Right), HookVerdict::Pass);
    h.type_text("e");
    assert_eq!(h.content(), "viee");

    let mut h = Harness::new();
    h.enter(&notepad());
    h.type_text("vie");
    h.click();
    h.type_text("e");
    assert_eq!(h.content(), "viee");
}

#[test]
fn quyen_chua_ro_van_go_duoc_neu_dua_ky_tu_that_bai_thi_bao_khong_ho_tro() {
    let mut h = Harness::new();
    let mut f = word();
    f.context.privilege = Privilege::Unknown;
    h.enter(&f);
    h.type_text("aa");
    assert_eq!(h.content(), "â", "unknown privilege is still served");
    h.take_events();
    h.backend_mode.set(BackendMode::SendsNothing);
    h.type_text(" aa");
    let events = h.take_events();
    assert!(
        events.contains(&InputEvent::TargetUnsupported {
            reason: UnsupportedReason::StrategyUnavailable
        }),
        "{events:?}"
    );
    // From now on keys pass through untouched in this application.
    h.backend_mode.set(BackendMode::Works);
    h.type_text(" aa");
    assert!(h.content().ends_with(" aa"), "{}", h.content());
}

#[test]
fn phim_bo_tro_don_le_va_phim_khac_di_toi_ung_dung() {
    let mut h = Harness::new();
    h.enter(&notepad());
    assert_eq!(
        h.key(KeyStroke::down(KeyKind::Modifier(ModifierKey::Shift))),
        HookVerdict::Pass
    );
    assert_eq!(
        h.key(KeyStroke::down(KeyKind::Function(5))),
        HookVerdict::Pass
    );
    assert_eq!(h.key(KeyStroke::down(KeyKind::Other)), HookVerdict::Pass);
    h.type_text("Aa");
    assert_eq!(h.content(), "Â");
}

#[test]
fn enter_tab_va_space_ket_thuc_tu_duoc_gui_bang_phim_that_de_ung_dung_xu_ly() {
    for (key, boundary) in [
        (
            '\n',
            windows_input_integration::domain::delivery::BoundaryKey::Enter,
        ),
        (
            '\t',
            windows_input_integration::domain::delivery::BoundaryKey::Tab,
        ),
        (
            ' ',
            windows_input_integration::domain::delivery::BoundaryKey::Space,
        ),
    ] {
        let mut h = Harness::new();
        h.enter(&notepad());
        // An invalid word is restored at the boundary: the engine replaces it.
        h.type_text("windows");
        let raw = format!("windows{key}");
        h.type_text(&key.to_string());
        assert_eq!(h.content(), engine_output(&raw));
        assert_eq!(
            h.screen.borrow().pressed,
            vec![boundary],
            "{key:?} pressed as a key"
        );
    }
}

#[test]
fn backspace_xoa_ca_chu_hai_ky_tu_cua_vni_windows_trong_ung_dung_that_su() {
    let mut options = InputOptions::default();
    options.typing.output_charset = OutputCharset::VniWindows;
    for field in [notepad(), word(), vscode()] {
        let mut h = Harness::with_options(options.clone());
        h.enter(&field);
        h.type_text("Tieengs bas");
        assert_eq!(h.content(), "Tie\u{E1}ng ba\u{F9}");
        let backspace = KeyStroke::down(KeyKind::Backspace);
        // Two characters: OKey deletes them, the key itself must not delete a third.
        assert_eq!(h.key(backspace), HookVerdict::Swallow);
        assert_eq!(h.content(), "Tie\u{E1}ng b");
        // One character: the key goes its own way.
        assert_eq!(h.key(backspace), HookVerdict::Pass);
        assert_eq!(h.content(), "Tie\u{E1}ng ");
        h.type_text("ddaauf");
        assert_eq!(h.content(), "Tie\u{E1}ng \u{F1}a\u{E0}u");
    }
}
