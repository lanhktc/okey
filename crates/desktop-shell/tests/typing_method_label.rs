//! Feature-Test — the typing method and the character set can be seen at a glance.
#![allow(clippy::unwrap_used, reason = "tests")]

mod common;

use common::*;
use desktop_shell::application::menu::MenuCommand;
use desktop_shell::application::settings_form::FieldId;
use desktop_shell::application::text;
use desktop_shell::application::widget::WidgetInput;
use desktop_shell::domain::floating::{Screen, place_button, place_labelled, position_of};
use desktop_shell::domain::language::UiLanguage;
use desktop_shell::domain::tray::TrayGlyph;
use typing_engine::{InputMethod, InputMode, OutputCharset, TypingOptions};
use windows_input_integration::domain::events::InputEvent;
use windows_input_integration::domain::mode::ModeSource;
use windows_input_integration::domain::support::UnsupportedReason;

const SCREEN: Screen = Screen {
    left: 0,
    top: 0,
    right: 1920,
    bottom: 1040,
    dpi: 96,
};

/// Text of the label and whether it warns.
fn label(w: &World) -> Option<(&'static str, bool)> {
    let label = w.app.button_view().label?;
    Some((label.text, label.is_warning))
}

#[test]
fn nut_noi_ghi_dung_telex_vni_tcvn3_vni_win() {
    let mut w = World::new();
    assert_eq!(label(&w), Some(("Telex", false)));
    w.choose(MenuCommand::SetInputMethod(InputMethod::Vni));
    assert_eq!(label(&w), Some(("VNI", false)));
    w.choose(MenuCommand::SetCharset(OutputCharset::Tcvn3));
    assert_eq!(label(&w), Some(("TCVN3", true)));
    w.choose(MenuCommand::SetCharset(OutputCharset::VniWindows));
    assert_eq!(label(&w), Some(("VNI Win", true)));
    w.choose(MenuCommand::SetCharset(OutputCharset::UnicodePrecomposed));
    assert_eq!(label(&w), Some(("VNI", false)));
}

#[test]
fn che_do_tieng_anh_hoac_khong_go_duoc_thi_khong_co_the() {
    let mut w = World::new();
    w.choose(MenuCommand::SetCharset(OutputCharset::Tcvn3));
    w.mode(InputMode::English, ModeSource::UserToggle);
    assert_eq!(label(&w), None);
    w.mode(InputMode::Vietnamese, ModeSource::UserToggle);
    assert_eq!(label(&w), Some(("TCVN3", true)));
    w.events([InputEvent::TargetUnsupported {
        reason: UnsupportedReason::HigherPrivilege,
    }]);
    assert_eq!(label(&w), None);
    w.events([InputEvent::TargetSupported]);
    assert!(label(&w).is_some());
    w.events([InputEvent::ChannelFailed { attempts: 3 }]);
    assert_eq!(label(&w), None);
}

#[test]
fn doi_kieu_go_hay_bang_ma_o_cho_nao_thi_the_cung_doi_ngay() {
    let mut w = World::new();
    w.open_widget();
    w.used(WidgetInput::TypeVietnamese(InputMethod::Vni));
    assert_eq!(label(&w), Some(("VNI", false)));
    w.open_page(0);
    w.select(FieldId::InputMethod, 0);
    assert_eq!(label(&w), Some(("Telex", false)));
    w.select(FieldId::OutputCharset, 2);
    assert_eq!(label(&w), Some(("VNI Win", true)));
    w.choose(MenuCommand::SetCharset(OutputCharset::Tcvn3));
    assert_eq!(label(&w), Some(("TCVN3", true)));
    // The picture itself says the mode, as before.
    assert_eq!(w.app.button_view().glyph, TrayGlyph::Vietnamese);
}

#[test]
fn re_chuot_vao_bieu_tuong_khay_thay_du_che_do_kieu_go_bang_ma() {
    let mut w = World::new();
    let tip = |w: &World| w.app.tray_view().tooltip;
    assert_eq!(tip(&w), "OKey — Tiếng Việt · Telex · Unicode");
    let icon = w.app.tray_view().icon;
    w.choose(MenuCommand::SetInputMethod(InputMethod::Vni));
    w.choose(MenuCommand::SetCharset(OutputCharset::VniWindows));
    assert_eq!(tip(&w), "OKey — Tiếng Việt · VNI · VNI Windows");
    assert_eq!(w.app.tray_view().icon, icon, "the picture stays");
    w.mode(InputMode::English, ModeSource::Tray);
    // They do nothing in English mode, so they are not named.
    assert_eq!(tip(&w), "OKey — Tiếng Anh");
    w.open_page(3);
    w.select(FieldId::Language, 1);
    assert_eq!(tip(&w), "OKey — English");
    w.mode(InputMode::Vietnamese, ModeSource::Tray);
    assert_eq!(tip(&w), "OKey — Vietnamese · VNI · VNI Windows");
}

#[test]
fn trinh_doc_man_hinh_doc_du_che_do_kieu_go_bang_ma_tu_ten_cua_nut_noi() {
    let mut w = World::new();
    w.choose(MenuCommand::SetCharset(OutputCharset::Tcvn3));
    assert_eq!(
        w.app.button_view().name,
        "OKey — Tiếng Việt · Telex · TCVN3"
    );
}

#[test]
fn dong_chu_o_bieu_tuong_khay_khong_bi_windows_cat() {
    for language in UiLanguage::ALL {
        for mode in [InputMode::Vietnamese, InputMode::English] {
            for output_charset in [
                OutputCharset::UnicodePrecomposed,
                OutputCharset::Tcvn3,
                OutputCharset::VniWindows,
            ] {
                let typing = TypingOptions {
                    output_charset,
                    ..TypingOptions::default()
                };
                let tip = text::tooltip_mode(mode, &typing, language);
                assert!(tip.encode_utf16().count() < 128, "{tip}");
            }
        }
    }
}

#[test]
fn co_the_thi_nut_giu_vi_tri_da_luu_tru_khi_cham_mep_duoi_man_hinh() {
    let at = |corner| position_of(corner, &[SCREEN]);
    let place = |corner, has_label| place_labelled(at(corner), &[SCREEN], has_label).unwrap();
    let middle = place((100, 200), true);
    assert_eq!((middle.x, middle.y, middle.side), (100, 200, 44));
    assert_eq!(middle.height(), 54, "about 10 pixels more");
    assert_eq!(place((100, 200), false).height(), 44);
    // At the lower edge it moves up just enough, and back when the label goes.
    let low = place((100, 996), true);
    assert_eq!(low.y + low.height(), SCREEN.bottom);
    assert_eq!(place((100, 996), false).y, 996);
    // The default place has room for the label.
    let default = place_labelled(None, &[SCREEN], true).unwrap();
    let plain = place_button(None, &[SCREEN]).unwrap();
    assert_eq!((default.x, default.y, default.side), plain);
    assert_eq!(place_labelled(None, &[], true), None);
}
