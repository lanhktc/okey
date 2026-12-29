//! Feature-Test — macros from a file: preview first, nothing changes before the user agrees.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "tests"
)]

mod common;

use common::*;
use desktop_shell::application::launching::OpenFailure;
use desktop_shell::application::settings_form::{FieldId, FieldInput};
use desktop_shell::application::sheet::{SheetButton, SheetPart, SheetView};
use desktop_shell::application::shell::Effect;
use desktop_shell::domain::macro_catalog::{MAX_MACROS, MacroCatalog};
use desktop_shell::domain::macro_file::read_macro_file;

const MACROS: usize = 2;

fn page() -> World {
    let mine = [("hn", "Hà Nội"), ("vn", "Việt Nam")];
    let mut w = World::after(Before {
        macros: MacroCatalog::from_file(mine).0,
        ..Before::default()
    });
    w.open_page(MACROS);
    w.press(FieldId::MacroImport);
    assert_eq!(w.app.take_effects(), [Effect::PickMacroFile]);
    w
}

/// The helper read this file.
fn read(w: &mut World, bytes: impl AsRef<[u8]>) {
    w.app.macro_file_read(Ok(read_macro_file(bytes.as_ref())));
}

fn stored(w: &World) -> Vec<String> {
    let disk = w.macros.borrow();
    let entries = disk.stored.entries().iter();
    entries
        .map(|e| format!("{}={}", e.key(), e.content()))
        .collect()
}

fn summary(view: &SheetView) -> &str {
    match &view.parts[0] {
        SheetPart::Text(text) => text,
        other => panic!("{other:?}"),
    }
}

const FILE: &str = "\u{feff}sg\tSài Gòn\r\nvn\tVietnam\r\nhn\tHà Nội\r\n\r\nkhông có tab\r\na b\tx\r\nSG\tlần hai\r\n";

#[test]
fn nhap_file_thi_hien_xem_truoc_so_muc_moi_trung_va_bo_qua_truoc_khi_doi_gi() {
    let mut w = page();
    read(&mut w, FILE);
    assert_eq!(w.app.take_effects(), [Effect::RaiseImport]);
    let view = w.app.import_view().unwrap();
    let text = summary(&view);
    for line in [
        "Mục mới: 1",
        "khác nội dung: 1",
        "y như vậy: 1",
        "Lặp lại trong file, chỉ lấy mục đầu: 1",
        "Dòng không dùng được, bỏ qua: 2",
        "sg  →  Sài Gòn",
    ] {
        assert!(text.contains(line), "{text}");
    }
    assert_eq!(stored(&w), ["hn=Hà Nội", "vn=Việt Nam"]);
    w.app.import_used(SheetButton::Leave, &[true]);
    assert!(w.app.import_view().is_none());
    assert_eq!(stored(&w), ["hn=Hà Nội", "vn=Việt Nam"]);
}

#[test]
fn muc_trung_thi_mac_dinh_giu_muc_dang_co_chon_thay_thi_thay_tat_ca_mot_luot() {
    for (replace, vn) in [(false, "vn=Việt Nam"), (true, "vn=Vietnam")] {
        let mut w = page();
        read(&mut w, FILE);
        let view = w.app.import_view().unwrap();
        assert!(matches!(&view.parts[1], SheetPart::Check { on: false, .. }));
        w.app.import_used(SheetButton::Done, &[replace]);
        assert_eq!(stored(&w), ["hn=Hà Nội", "sg=Sài Gòn", vn]);
        assert_eq!(w.macros.borrow().saves, 1, "all at once");
        assert_eq!(w.input.borrow().macros.last().unwrap().len(), 3);
        let note = w.note(FieldId::MacroNote).unwrap();
        assert!(
            note.contains(if replace { "thay 1" } else { "thay 0" }),
            "{note}"
        );
    }
}

#[test]
fn khong_co_muc_trung_thi_khong_hoi_ve_muc_trung() {
    let mut w = page();
    read(&mut w, "a\tx");
    assert_eq!(w.app.import_view().unwrap().parts.len(), 1);
}

#[test]
fn file_bang_ma_la_hoac_khong_phai_van_ban_thi_bo_qua_tung_dong_khong_dung_ca_qua_trinh() {
    let mut w = page();
    let mut bytes = b"tcvn\t\xB5\xB8\r\nok\tdung duoc\r\n".to_vec();
    bytes.extend([0_u8, 1, 2, 0xFF]);
    read(&mut w, bytes);
    let view = w.app.import_view().unwrap();
    assert!(summary(&view).contains("Mục mới: 1"));
    assert!(summary(&view).contains("không dùng được, bỏ qua: 2"));
}

#[test]
fn file_khong_co_gi_de_nhap_huy_hop_chon_hay_khong_doc_duoc_thi_noi_ro() {
    let mut w = page();
    w.app.macro_file_read(Err(OpenFailure::Cancelled));
    assert!(w.note(FieldId::MacroNote).is_none());
    for (result, word) in [
        (
            Ok(b"hn\tH\xC3\xA0 N\xE1\xBB\x99i\nrac".to_vec()),
            "bỏ qua 1 dòng",
        ),
        (Ok(Vec::new()), "không có mục mới"),
        (Err(OpenFailure::Other), "Không đọc được"),
    ] {
        w.press(FieldId::MacroImport);
        w.app
            .macro_file_read(result.map(|bytes| read_macro_file(&bytes)));
        assert!(w.app.import_view().is_none());
        let note = w.note(FieldId::MacroNote).unwrap();
        assert!(note.contains(word), "{note}");
    }
}

#[test]
fn dong_cai_dat_khi_dang_chon_file_thi_xem_truoc_van_hien_va_ket_qua_bao_bang_thong_bao() {
    let mut w = page();
    w.app.settings_closed();
    read(&mut w, FILE);
    assert!(w.app.import_view().is_some());
    w.app.import_used(SheetButton::Done, &[]);
    assert!(w.notifications().iter().any(|n| n.contains("thêm 1 mục")));
}

#[test]
fn them_muc_khi_dang_xem_truoc_thi_ban_xem_truoc_van_mo_va_tinh_lai() {
    let mut w = page();
    read(&mut w, FILE);
    assert!(
        !w.field(FieldId::MacroImport).unwrap().enabled,
        "one file at a time"
    );
    w.app
        .field_used(FieldId::MacroKey, FieldInput::Typed("sg".into()));
    w.app
        .field_used(FieldId::MacroContent, FieldInput::Typed("Khác".into()));
    w.press(FieldId::MacroSave);
    let view = w.app.import_view().unwrap();
    let text = summary(&view);
    assert!(
        text.contains("Mục mới: 0") && text.contains("khác nội dung: 2"),
        "{text}"
    );
    w.app.import_used(SheetButton::Done, &[false]);
    assert_eq!(stored(&w), ["hn=Hà Nội", "sg=Khác", "vn=Việt Nam"]);
}

#[test]
fn danh_sach_day_thi_noi_la_day_chu_khong_noi_khong_co_muc_moi() {
    let names: Vec<_> = (0..MAX_MACROS - 1).map(|i| format!("k{i:05}")).collect();
    let mine = names.iter().map(|n| (n.as_str(), "x"));
    let mut w = World::after(Before {
        macros: MacroCatalog::from_file(mine).0,
        ..Before::default()
    });
    w.open_page(MACROS);
    read(&mut w, "a\t1\nb\t2\n");
    let view = w.app.import_view().unwrap();
    assert!(summary(&view).contains("Không còn chỗ (tối đa 10.000 mục): 1"));
    w.app.import_used(SheetButton::Done, &[]);
    read(&mut w, "c\t3\n");
    assert!(w.app.import_view().is_none());
    assert!(w.note(FieldId::MacroNote).unwrap().contains("đã đầy"));
}
