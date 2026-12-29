//! Feature-Test — the user keeps macros and the list of applications without automatic
//! capitals in the settings window.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "tests"
)]

mod common;

use common::*;
use desktop_shell::application::errors::SaveError;
use desktop_shell::application::launching::OpenFailure;
use desktop_shell::application::menu::MenuCommand;
use desktop_shell::application::ports::LoadNotice;
use desktop_shell::application::settings_form::{Control, FieldId, FieldInput, Put};
use desktop_shell::application::shell::{Effect, Question};
use desktop_shell::domain::macro_catalog::{MAX_CONTENT_CHARS, MacroCatalog};
use desktop_shell::domain::macro_file::read_macro_file;
use desktop_shell::domain::settings::{SettingChange, UserSettings};

const TYPING: usize = 0;
const MACROS: usize = 2;

fn catalog(pairs: &[(&str, &str)]) -> MacroCatalog {
    MacroCatalog::from_file(pairs.iter().copied()).0
}

/// The page is open; these macros were there before and are in use.
fn page(pairs: &[(&str, &str)]) -> World {
    let mut w = World::after(Before {
        macros: catalog(pairs),
        settings: UserSettings::default().with(SettingChange::Macros(true)),
        ..Before::default()
    });
    w.open_page(MACROS);
    w
}

fn type_into(w: &mut World, id: FieldId, text: &str) {
    w.app.field_used(id, FieldInput::Typed(text.to_owned()));
}

fn save(w: &mut World, key: &str, content: &str) {
    type_into(w, FieldId::MacroKey, key);
    type_into(w, FieldId::MacroContent, content);
    w.press(FieldId::MacroSave);
}

fn put(w: &World, id: FieldId) -> Put {
    match w.field(id).unwrap().control {
        Control::Edit { put, .. } => put,
        other => panic!("{other:?}"),
    }
}

fn stored(w: &World) -> Vec<(String, String)> {
    let disk = w.macros.borrow();
    let entries = disk.stored.entries().iter();
    entries
        .map(|e| (e.key().to_owned(), e.content().to_owned()))
        .collect()
}

fn last_table(w: &World) -> usize {
    w.input.borrow().macros.last().unwrap().len()
}

#[test]
fn them_muc_moi_thi_duoc_luu_va_bo_go_nhan_ngay() {
    let mut w = page(&[]);
    save(&mut w, "vn", "Việt Nam");
    assert_eq!(stored(&w), [("vn".to_owned(), "Việt Nam".to_owned())]);
    assert_eq!(last_table(&w), 1);
    assert_eq!(w.list(FieldId::MacroList), ["vn  →  Việt Nam"]);
    assert!(w.note(FieldId::MacroNote).unwrap().contains("Đã lưu"));
    // The boxes are ready for the next one.
    assert_eq!(put(&w, FieldId::MacroKey).text, "");
    save(&mut w, "hn", "Hà Nội");
    assert_eq!(last_table(&w), 2);
}

#[test]
fn trung_tu_khoa_thi_hoi_truoc_khi_ghi_de() {
    let mut w = page(&[("vn", "Việt Nam")]);
    save(&mut w, "VN", "Vietnam");
    let effects = w.app.take_effects();
    let Some(Effect::Ask(Question::ReplaceMacro, question)) = effects.last() else {
        panic!("{effects:?}");
    };
    assert!(question.contains("Việt Nam"), "shows what would be lost");
    w.app.answered(Question::ReplaceMacro, false);
    assert_eq!(stored(&w)[0].1, "Việt Nam");
    w.press(FieldId::MacroSave);
    w.app.answered(Question::ReplaceMacro, true);
    assert_eq!(stored(&w), [("VN".to_owned(), "Vietnam".to_owned())]);
}

#[test]
fn chon_mot_muc_thi_sua_duoc_ngay_trong_hai_o() {
    let mut w = page(&[("hn", "Hà Nội"), ("vn", "Việt Nam")]);
    w.select(FieldId::MacroList, 1);
    let first = put(&w, FieldId::MacroContent);
    assert_eq!(put(&w, FieldId::MacroKey).text, "vn");
    assert_eq!(first.text, "Việt Nam");
    // The same entry again, after the text was changed: put in once more.
    type_into(&mut w, FieldId::MacroContent, "x");
    w.select(FieldId::MacroList, 1);
    assert_ne!(put(&w, FieldId::MacroContent).time, first.time);
    // Saved without a change: nothing to ask.
    w.press(FieldId::MacroSave);
    assert!(w.app.take_effects().is_empty());
}

#[test]
fn xoa_muc_thi_hoi_lai_va_ban_luu_truoc_do_cung_khong_con_muc_ay() {
    let mut w = page(&[("hn", "Hà Nội"), ("vn", "Việt Nam")]);
    w.select(FieldId::MacroList, 0);
    w.press(FieldId::MacroDelete);
    w.app.answered(Question::DeleteMacro, false);
    assert_eq!(stored(&w).len(), 2);
    w.select(FieldId::MacroList, 0);
    w.press(FieldId::MacroDelete);
    w.app.answered(Question::DeleteMacro, true);
    assert_eq!(w.list(FieldId::MacroList), ["vn  →  Việt Nam"]);
    assert_eq!(w.macros.borrow().forgotten, 1);
    assert_eq!(last_table(&w), 1);
    // The boxes no longer hold it: saving must not bring it back.
    assert_eq!(put(&w, FieldId::MacroContent).text, "");
    assert!(
        !w.field(FieldId::MacroDelete).unwrap().enabled,
        "nothing is picked"
    );
    w.press(FieldId::MacroDelete);
    w.app.answered(Question::DeleteMacro, true);
    assert_eq!(stored(&w).len(), 1, "nothing was asked");
}

#[test]
fn muc_khong_dung_duoc_thi_noi_ro_ly_do_va_khong_luu() {
    let mut w = page(&[]);
    let long = "a".repeat(MAX_CONTENT_CHARS + 1);
    for (key, content, word) in [
        ("", "x", "nhập từ khoá"),
        ("a b", "x", "dấu cách"),
        ("a.b", "x", "dấu câu"),
        ("a", "", "nhập nội dung"),
        ("a", "x\ty", "một dòng"),
        ("a", long.as_str(), "2.000"),
    ] {
        save(&mut w, key, content);
        let note = w.note(FieldId::MacroNote).unwrap();
        assert!(note.contains(word), "{note}");
    }
    assert_eq!(w.macros.borrow().saves, 0);
}

#[test]
fn tim_thay_muc_theo_tu_khoa_hoac_noi_dung_va_xoa_dung_muc_dang_hien() {
    let mut w = page(&[("hn", "Hà Nội"), ("sg", "Sài Gòn"), ("vn", "Việt Nam")]);
    type_into(&mut w, FieldId::MacroSearch, "NAM");
    assert_eq!(w.list(FieldId::MacroList), ["vn  →  Việt Nam"]);
    w.select(FieldId::MacroList, 0);
    w.press(FieldId::MacroDelete);
    w.app.answered(Question::DeleteMacro, true);
    let keys: Vec<_> = stored(&w).into_iter().map(|(k, _)| k).collect();
    assert_eq!(keys, ["hn", "sg"]);
}

#[test]
fn danh_sach_dai_chi_hien_500_muc_va_noi_con_bao_nhieu() {
    let names: Vec<_> = (0..600).map(|i| format!("k{i:03}")).collect();
    let pairs: Vec<_> = names.iter().map(|n| (n.as_str(), "x")).collect();
    let mut w = page(&pairs);
    let list = w.list(FieldId::MacroList);
    assert_eq!(list.len(), 501);
    assert!(list[500].contains("100"));
    // The last line is no macro.
    w.select(FieldId::MacroList, 500);
    w.press(FieldId::MacroDelete);
    assert!(w.app.take_effects().is_empty());
}

#[test]
fn go_tat_dang_tat_thi_khong_doc_file_luc_khoi_dong_bat_len_moi_doc() {
    let mut w = World::after(Before {
        macros: catalog(&[("vn", "Việt Nam")]),
        ..Before::default()
    });
    w.app.started();
    assert_eq!(w.macros.borrow().loads, 0);
    w.open_page(MACROS);
    assert!(!w.is_on(FieldId::MacrosOn), "off by default");
    assert!(!w.field(FieldId::MacrosInEnglish).unwrap().enabled);
    w.toggle(FieldId::MacrosOn, true);
    assert_eq!(w.macros.borrow().loads, 1);
    assert_eq!(last_table(&w), 1);
    let sent = w.input.borrow().options.last().unwrap().typing;
    assert!(sent.macros && !sent.macros_in_english);
    w.toggle(FieldId::MacrosInEnglish, true);
    assert!(
        w.input
            .borrow()
            .options
            .last()
            .unwrap()
            .typing
            .macros_in_english
    );
    w.toggle(FieldId::MacrosOn, false);
    let sent = w.input.borrow().options.last().unwrap().typing;
    assert!(!sent.macros && !sent.macros_in_english);
}

#[test]
fn go_tat_dang_bat_thi_nap_mot_lan_ngay_sau_khi_da_nhan_phim() {
    let mut w = page(&[("vn", "Việt Nam")]);
    assert_eq!(w.input.borrow().starts, 1);
    w.app.started();
    w.app.started();
    assert_eq!(w.macros.borrow().loads, 1);
    assert_eq!(last_table(&w), 1);
}

#[test]
fn them_muc_khi_go_tat_dang_tat_thi_nhac_bat_len() {
    let mut w = World::new();
    w.open_page(MACROS);
    save(&mut w, "vn", "Việt Nam");
    assert!(w.note(FieldId::MacroNote).unwrap().contains("đang tắt"));
}

#[test]
fn khong_ghi_duoc_file_thi_noi_chua_luu_chu_khong_noi_da_luu_va_lan_sau_ghi_lai() {
    let mut w = page(&[]);
    w.macros.borrow_mut().fail = Some(SaveError::Io);
    save(&mut w, "vn", "Việt Nam");
    assert!(w.note(FieldId::MacroNote).is_none());
    assert!(w.note(FieldId::StorageNote).unwrap().contains("Chưa lưu"));
    assert_eq!(last_table(&w), 1, "works until OKey ends");
    w.macros.borrow_mut().fail = None;
    w.app.shut_down();
    assert_eq!(stored(&w).len(), 1);
}

#[test]
fn xoa_ma_ghi_file_loi_thi_lan_ghi_lai_van_xoa_ca_ban_truoc() {
    let mut w = page(&[("a", "bí mật"), ("b", "x")]);
    w.macros.borrow_mut().fail = Some(SaveError::Io);
    w.select(FieldId::MacroList, 0);
    w.press(FieldId::MacroDelete);
    w.app.answered(Question::DeleteMacro, true);
    w.macros.borrow_mut().fail = None;
    // Another change before the next try: still nothing of the deleted macro may stay.
    save(&mut w, "c", "y");
    assert_eq!(w.macros.borrow().forgotten, 1);
    save(&mut w, "d", "z");
    assert_eq!(w.macros.borrow().forgotten, 1, "once is enough");
}

#[test]
fn file_dang_loi_thi_van_noi_ro_vi_sao_mot_muc_khong_dung_duoc() {
    let mut w = page(&[]);
    w.macros.borrow_mut().fail = Some(SaveError::Io);
    save(&mut w, "vn", "Việt Nam");
    save(&mut w, "a b", "x");
    assert!(w.note(FieldId::MacroNote).unwrap().contains("dấu cách"));
    w.press(FieldId::MacroExport);
    w.app.macros_exported(Ok(()));
    assert!(w.note(FieldId::MacroNote).unwrap().contains("Đã xuất"));
}

#[test]
fn ky_tu_an_hoac_dao_chieu_trong_noi_dung_thi_hien_ro_trong_danh_sach_va_cau_hoi() {
    let mut w = page(&[("a", "x\u{202E}y"), ("e", "👨\u{200D}👩")]);
    let list = w.list(FieldId::MacroList);
    assert_eq!(list, ["a  →  x<U+202E>y", "e  →  👨\u{200D}👩"]);
    w.select(FieldId::MacroList, 0);
    w.press(FieldId::MacroDelete);
    let effects = w.app.take_effects();
    assert!(matches!(effects.last(), Some(Effect::Ask(_, q)) if q.contains("<U+202E>")));
}

#[test]
fn doi_o_tim_thi_muc_da_chon_ma_khong_con_hien_se_khong_xoa_duoc() {
    let mut w = page(&[("hn", "Hà Nội"), ("vn", "Việt Nam")]);
    w.select(FieldId::MacroList, 1);
    assert!(w.field(FieldId::MacroDelete).unwrap().enabled);
    type_into(&mut w, FieldId::MacroSearch, "Hà");
    assert!(!w.field(FieldId::MacroDelete).unwrap().enabled);
}

#[test]
fn noi_dung_go_tat_khong_lot_vao_thong_tin_go_loi() {
    let mut w = page(&[("khoa", "BI-MAT")]);
    w.select(FieldId::MacroList, 0);
    w.press(FieldId::MacroDelete);
    w.press(FieldId::MacroExport);
    let shown = format!("{:?} {:?}", w.view(), w.app.take_effects());
    let typed = format!("{:?}", FieldInput::Typed("BI-MAT".into()));
    assert!(!shown.contains("BI-MAT") && !typed.contains("BI-MAT"));
}

#[test]
fn file_go_tat_cua_ban_moi_hon_thi_bao_ro_danh_sach_dang_trong() {
    let mut w = World::after(Before {
        macros_notice: Some(LoadNotice::NewerVersion),
        ..Before::default()
    });
    w.app.open_settings();
    w.app.page_selected(MACROS);
    assert!(w.note(FieldId::StorageNote).is_some());
    assert!(
        w.notifications()
            .iter()
            .any(|n| n.contains("danh sách đang trống"))
    );
}

#[test]
fn xuat_ra_file_roi_nhap_lai_thi_du_moi_muc() {
    let mut w = page(&[("hn", "Hà Nội"), ("vn", " Việt \"Nam\" ")]);
    w.press(FieldId::MacroExport);
    let Some(Effect::ExportMacros(text)) = w.app.take_effects().pop() else {
        panic!("no export");
    };
    assert_eq!(text, "hn\tHà Nội\r\nvn\t Việt \"Nam\" \r\n");
    let back = read_macro_file(text.as_bytes());
    assert_eq!(back.skipped, 0);
    assert_eq!(back.entries, w.macros.borrow().stored.entries());
    // One dialog at a time.
    assert!(!w.field(FieldId::MacroImport).unwrap().enabled);
    w.press(FieldId::MacroImport);
    assert!(w.app.take_effects().is_empty());
    w.app.macros_exported(Err(OpenFailure::Cancelled));
    assert!(w.note(FieldId::MacroNote).is_none());
    for (result, word) in [(Ok(()), "Đã xuất"), (Err(OpenFailure::Denied), "Chưa xuất")] {
        w.press(FieldId::MacroExport);
        w.app.macros_exported(result);
        assert!(w.note(FieldId::MacroNote).unwrap().contains(word));
    }
}

#[test]
fn chay_voi_quyen_quan_tri_thi_khong_mo_hop_chon_file() {
    let mut w = World::after(Before {
        elevated: true,
        ..Before::default()
    });
    w.open_page(MACROS);
    for id in [FieldId::MacroImport, FieldId::MacroExport] {
        w.press(id);
        assert!(w.app.take_effects().is_empty());
        assert!(
            w.note(FieldId::MacroNote)
                .unwrap()
                .contains("quyền quản trị")
        );
    }
}

#[test]
fn roi_trang_go_tat_thi_noi_dung_dang_go_do_khong_con_trong_o() {
    let mut w = page(&[("vn", "Việt Nam")]);
    w.select(FieldId::MacroList, 0);
    type_into(&mut w, FieldId::MacroSearch, "zz");
    w.app.page_selected(TYPING);
    w.app.page_selected(MACROS);
    assert_eq!(put(&w, FieldId::MacroContent).text, "");
    assert_eq!(w.list(FieldId::MacroList).len(), 1);
}

#[test]
fn khoi_phuc_mac_dinh_khong_xoa_go_tat() {
    let mut w = page(&[("vn", "Việt Nam")]);
    w.app.answered(Question::ResetDefaults, true);
    assert_eq!(stored(&w).len(), 1);
    assert!(!w.is_on(FieldId::MacrosOn));
}

#[test]
fn bat_tu_viet_hoa_thi_hien_danh_sach_loai_tru_them_bot_duoc() {
    let mut w = World::new();
    w.open_page(TYPING);
    assert!(!w.is_on(FieldId::AutoCapitalize), "off by default");
    assert!(w.field(FieldId::NoCapitalizeApps).is_none());
    w.toggle(FieldId::AutoCapitalize, true);
    let before = w.list(FieldId::NoCapitalizeApps);
    assert!(before.contains(&"code.exe".to_owned()));
    w.press_with(FieldId::NoCapitalizeAdd, None, "winword.exe");
    let options = w.input.borrow().options.last().unwrap().clone();
    assert!(options.typing.auto_capitalize);
    assert!(options.is_without_capitals(&app("winword.exe")));
    let at = before.iter().position(|n| n == "code.exe");
    w.press_with(FieldId::NoCapitalizeRemove, at, "");
    let options = w.input.borrow().options.last().unwrap().clone();
    assert!(!options.is_without_capitals(&app("code.exe")));
    w.press_with(FieldId::NoCapitalizeAdd, None, " ");
    assert!(w.field(FieldId::GameExceptionNote).is_some());
    w.app.page_selected(1);
    assert!(w.field(FieldId::GameExceptionNote).is_none());
}

#[test]
fn thu_nhan_phim_lai_sau_khi_that_bai_thi_go_tat_van_co() {
    let mut w = World::after(Before {
        macros: catalog(&[("vn", "Việt Nam")]),
        settings: UserSettings::default().with(SettingChange::Macros(true)),
        cannot_start: true,
        ..Before::default()
    });
    w.app.started();
    assert!(w.input.borrow().macros.is_empty());
    w.input.borrow_mut().cannot_start = false;
    w.choose(MenuCommand::Retry);
    assert_eq!(last_table(&w), 1);
}
