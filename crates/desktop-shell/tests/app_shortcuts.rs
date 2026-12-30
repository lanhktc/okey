//! Feature-Test — shortcuts dropped into the widget.
#![allow(clippy::unwrap_used, clippy::panic, reason = "tests")]

mod common;

use common::*;
use desktop_shell::application::launching::{OpenFailure, OpenRequest};
use desktop_shell::application::shell::Effect;
use desktop_shell::application::widget::{DroppedItem, WidgetInput};
use desktop_shell::domain::launcher::{BOARD_CAPACITY, LauncherBoard, place_while_moving};
use desktop_shell::domain::shortcut::{
    ShortcutHealth, TargetKind, classify_address, classify_path,
};

/// A widget with these files on it, already checked.
fn with_files(paths: &[&str]) -> World {
    let mut w = World::new();
    w.open_widget();
    let items: Vec<_> = paths.iter().map(|p| (*p, false)).collect();
    w.drop_paths(&items);
    w.app.take_effects();
    w
}

fn address(url: &str, title: Option<&str>) -> DroppedItem {
    DroppedItem::Address {
        url: url.to_owned(),
        title: title.map(str::to_owned),
    }
}

fn open_requests(w: &mut World) -> Vec<OpenRequest> {
    w.app
        .take_effects()
        .into_iter()
        .filter_map(|e| match e {
            Effect::OpenShortcut(r) => Some(r),
            _ => None,
        })
        .collect()
}

#[test]
fn tha_ung_dung_thu_muc_tai_lieu_va_dia_chi_web_thi_co_loi_tat_dung_ten_va_duoc_luu() {
    let mut w = World::new();
    w.open_widget();
    w.drop_paths(&[
        (r"C:\Desktop\Zalo.lnk", false),
        (r"C:\Apps\tool.exe", false),
        (r"D:\Dự án", true),
        (r"D:\báo cáo.docx", false),
    ]);
    w.app.items_dropped(vec![
        address("https://www.example.com/a", None),
        address("https://example.com/b", Some("Trang của tôi")),
    ]);
    assert_eq!(
        w.names(),
        [
            "Zalo",
            "tool",
            "Dự án",
            "báo cáo",
            "example.com",
            "Trang của tôi"
        ]
    );
    let kinds: Vec<_> = w.widget().shortcuts.iter().map(|s| s.kind).collect();
    assert_eq!(
        kinds,
        [
            TargetKind::AppLink,
            TargetKind::Executable,
            TargetKind::Folder,
            TargetKind::Document,
            TargetKind::WebUrl,
            TargetKind::WebUrl
        ]
    );
    assert_eq!(w.launcher.borrow().stored.shortcuts().len(), 6);
    assert_eq!(w.widget().hint, None);
}

/// Names of the shortcuts made of one address with these page titles.
fn names_of(url: &str, titles: &[Option<&str>]) -> Vec<String> {
    let mut w = World::new();
    w.open_widget();
    w.app
        .items_dropped(titles.iter().map(|t| address(url, *t)).collect());
    w.names()
}

#[test]
fn trang_web_keo_tu_trinh_duyet_thi_loi_tat_mang_ten_trang() {
    let mut w = World::new();
    w.open_widget();
    w.app.items_dropped(vec![
        address(
            "https://docs.google.com/a",
            Some("Kế hoạch 2027 - Google Tài liệu"),
        ),
        address(
            "https://docs.google.com/b",
            Some(" Danh bạ \u{202E}- Google Trang tính "),
        ),
    ]);
    assert_eq!(
        w.names(),
        [
            "Kế hoạch 2027 - Google Tài liệu",
            "Danh bạ - Google Trang tính"
        ],
        "hai trang của một nơi không trùng tên, ký tự ẩn bị bỏ"
    );
    let stored = w.launcher.borrow();
    assert_eq!(stored.stored.shortcuts()[0].label.as_str(), w.names()[0]);
}

#[test]
fn ten_trang_co_so_thong_bao_o_dau_thi_bo_so_do() {
    let titles = [
        "(3) Facebook",
        "(99+) Tin nhắn",
        "(500) Days of Summer",
        "(3)",
        "(a) Mục a",
    ];
    assert_eq!(
        names_of("https://www.example.com/x", &titles.map(Some)),
        [
            "Facebook",
            "Tin nhắn",
            "(500) Days of Summer",
            "(3)",
            "(a) Mục a"
        ]
    );
}

#[test]
fn ten_trang_trong_hoac_chinh_la_dia_chi_thi_dung_ten_mien() {
    let titles = [
        None,
        Some("  \u{200B} "),
        Some("https://www.example.com/x"),
        Some("www.example.com/x/"),
        Some("https://example.com/cho-khac"),
    ];
    for name in names_of("https://www.example.com/x", &titles) {
        assert_eq!(name, "example.com");
    }
    // Địa chỉ dài hơn tên dài nhất được giữ.
    let long = format!("example.com/{}", "a".repeat(200));
    let names = names_of(&format!("https://{long}"), &[Some(&long)]);
    assert_eq!(names, ["example.com"]);
}

#[test]
fn icon_cua_loi_tat_web_la_chu_dau_cua_ten_mien_va_nhu_nhau_trong_mot_ten_mien() {
    let mut w = World::new();
    w.open_widget();
    w.app.items_dropped(vec![
        address("https://www.facebook.com/a", Some("Bạn bè")),
        address("http://FACEBOOK.com:8080/b?c", None),
        address("https://docs.google.com", None),
        address("https://192.168.1.1", None),
    ]);
    w.drop_paths(&[(r"C:\Apps\tool.exe", false)]);
    let marks: Vec<_> = w.widget().shortcuts.iter().map(|s| s.mark).collect();
    let letters: Vec<_> = marks.iter().map(|m| m.map(|m| m.letter)).collect();
    assert_eq!(
        letters,
        [Some('F'), Some('F'), Some('D'), Some('1'), None],
        "chỉ lối tắt web có chữ"
    );
    assert_eq!(marks[0], marks[1]);
    assert_ne!(marks[0], marks[2]);
}

#[test]
fn cau_nhac_noi_ro_keo_trang_web_tu_dau() {
    let mut w = World::new();
    w.open_widget();
    let hint = |w: &World| w.widget().hint.unwrap();
    assert!(hint(&w).contains("đầu thanh địa chỉ"), "{}", hint(&w));
    assert!(hint(&w).contains("Bấm dấu +"), "{}", hint(&w));
    w.open_page(3);
    w.select(
        desktop_shell::application::settings_form::FieldId::Language,
        1,
    );
    assert!(hint(&w).contains("address bar"), "{}", hint(&w));
}

#[test]
fn tha_muc_khong_ho_tro_thi_noi_ro_ly_do_va_khong_tao_loi_tat() {
    for (item, reason) in [
        (
            DroppedItem::Path {
                path: r"C:\x\setup.msi".into(),
                is_folder: false,
                icon: None,
            },
            "bộ cài",
        ),
        (
            DroppedItem::Path {
                path: r"C:\x\run.bat".into(),
                is_folder: false,
                icon: None,
            },
            "script",
        ),
        (address("ftp://example.com", None), "địa chỉ web"),
        (address("https://user:pw@example.com", None), "địa chỉ web"),
        (DroppedItem::Unreadable, "Không đọc được"),
        (DroppedItem::Unsupported, "không hỗ trợ"),
    ] {
        let mut w = World::new();
        w.open_widget();
        w.app.items_dropped(vec![item]);
        let message = w.widget().message.unwrap();
        assert!(message.contains(reason), "{message}");
        assert!(w.widget().shortcuts.is_empty());
        assert_eq!(w.launcher.borrow().saves, 0);
    }
}

#[test]
fn tha_nhieu_muc_cung_luc_thi_nhan_muc_hop_le_va_noi_muc_bi_bo() {
    let mut w = World::new();
    w.open_widget();
    w.drop_paths(&[
        (r"C:\a.exe", false),
        (r"C:\b.ps1", false),
        (r"C:\c.exe", false),
    ]);
    assert_eq!(w.names(), ["a", "c"]);
    let message = w.widget().message.unwrap();
    assert!(message.contains("b.ps1"), "{message}");
    assert_eq!(w.launcher.borrow().saves, 1, "saved once");
}

#[test]
fn bang_day_thi_tu_choi_va_noi_ro() {
    let paths: Vec<_> = (0..=BOARD_CAPACITY)
        .map(|i| format!(r"C:\{i}.exe"))
        .collect();
    let paths: Vec<_> = paths.iter().map(String::as_str).collect();
    let w = with_files(&paths);
    assert_eq!(w.names().len(), BOARD_CAPACITY);
    assert!(w.widget().message.unwrap().contains("48"));
}

#[test]
fn loi_tat_chi_mo_khi_nguoi_dung_mo_no() {
    let mut w = with_files(&[r"C:\a.exe", r"C:\b.exe"]);
    // Nothing else opens a shortcut: opening the widget, checking, moving, renaming.
    let id = w.id(1);
    w.app.shortcuts_checked(vec![(id, ShortcutHealth::Ok)]);
    w.used(WidgetInput::Move(id, 0));
    w.used(WidgetInput::Rename(id, "B".into()));
    w.used(WidgetInput::Collapse);
    w.open_widget();
    w.app.save_pending();
    assert!(open_requests(&mut w).is_empty());
    w.used(WidgetInput::Open(id));
    let requests = open_requests(&mut w);
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].id(), id);
    assert_eq!(requests[0].target().location(), r"C:\b.exe");
}

#[test]
fn mo_khong_duoc_thi_bao_ngay_trong_widget_va_loi_tat_khong_bi_xoa() {
    let mut w = with_files(&[r"C:\Bí mật\a.exe"]);
    let id = w.id(0);
    w.used(WidgetInput::Open(id));
    w.app.shortcut_opened(id, Err(OpenFailure::NotFound));
    let message = w.widget().message.unwrap();
    assert!(
        message.contains("a") && message.contains("không còn"),
        "{message}"
    );
    assert!(!message.contains("Bí mật"), "no path in messages");
    assert_eq!(w.widget().shortcuts[0].health, Some(ShortcutHealth::Broken));
    assert_eq!(w.launcher.borrow().stored.shortcuts().len(), 1);
    // It works again: the mark goes away.
    w.app.shortcut_opened(id, Ok(()));
    assert_eq!(w.widget().shortcuts[0].health, Some(ShortcutHealth::Ok));
    assert_eq!(w.widget().message, None);
    // The user closed the question of Windows themselves: nothing to report.
    w.app.shortcut_opened(id, Err(OpenFailure::Cancelled));
    assert_eq!(w.widget().message, None);
}

#[test]
fn dich_khong_con_thi_hien_hong_dich_tren_mang_thi_chua_kiem_va_khong_bi_cham_toi() {
    let mut w = World::new();
    w.open_widget();
    w.drop_paths(&[(r"C:\a.exe", false), (r"\\nas\share\b.exe", false)]);
    w.app.items_dropped(vec![address("https://a.com", None)]);
    let to_check: Vec<_> = w
        .app
        .take_effects()
        .into_iter()
        .filter_map(|e| match e {
            Effect::CheckShortcuts(list) => Some(list),
            _ => None,
        })
        .flatten()
        .map(|(_, t)| t.location().to_owned())
        .collect();
    assert_eq!(to_check, [r"C:\a.exe"], "only what is on this computer");
    let id = w.id(0);
    w.app.shortcuts_checked(vec![(id, ShortcutHealth::Broken)]);
    let view = w.widget();
    let health: Vec<_> = view.shortcuts.iter().map(|s| s.health).collect();
    assert_eq!(
        health,
        [
            Some(ShortcutHealth::Broken),
            Some(ShortcutHealth::NotChecked),
            Some(ShortcutHealth::Ok)
        ]
    );
    assert!(view.shortcuts[0].caption.contains("không tìm thấy"));
    assert!(view.shortcuts[1].caption.contains("chưa kiểm"));
    assert_eq!(view.shortcuts[2].caption, "a.com");
    assert_eq!(w.names().len(), 3, "a broken shortcut is not removed");
}

#[test]
fn doi_ten_sap_xep_duoc_va_luu_ngay() {
    let mut w = with_files(&[r"C:\a.exe", r"C:\b.exe", r"C:\c.exe"]);
    let (a, c) = (w.id(0), w.id(2));
    w.used(WidgetInput::Rename(a, " Ứng dụng A ".into()));
    w.used(WidgetInput::Rename(c, "   ".into()));
    w.used(WidgetInput::Move(c, 0));
    assert_eq!(w.names(), ["c", "Ứng dụng A", "b"]);
    let stored = w.launcher.borrow().stored.clone();
    let mut next = World::after(Before {
        launcher: stored,
        ..Before::default()
    });
    next.open_widget();
    assert_eq!(next.names(), ["c", "Ứng dụng A", "b"]);
}

#[test]
fn tha_loi_tat_vao_o_nao_thi_no_nam_dung_o_do() {
    let names = ["a", "b", "c", "d"];
    for from in 0..names.len() {
        for to in 0..names.len() {
            let mut w = with_files(&[r"C:\a.exe", r"C:\b.exe", r"C:\c.exe", r"C:\d.exe"]);
            // What the user sees while dragging: the others make room.
            let mut expected = [""; 4];
            for (i, name) in names.iter().enumerate() {
                expected[place_while_moving(i, from, to)] = name;
            }
            assert_eq!(expected[to], names[from]);
            let id = w.id(from);
            w.used(WidgetInput::Move(id, to));
            let shown = w.widget().shortcuts;
            let shown: Vec<_> = shown.iter().map(|s| s.label.as_str()).collect();
            assert_eq!(shown, expected, "{from} to {to}");
        }
    }
}

#[test]
fn xoa_loi_tat_phai_xac_nhan_va_noi_ro_khong_xoa_muc_dich() {
    let mut w = with_files(&[r"C:\a.exe", r"C:\b.exe"]);
    let id = w.id(0);
    w.used(WidgetInput::Delete(id));
    let effects = w.app.take_effects();
    let Some(Effect::Ask(question, text)) = effects.first() else {
        panic!("{effects:?}");
    };
    assert!(
        text.contains("\"a\"") && text.contains("không bị xoá"),
        "{text}"
    );
    w.app.answered(*question, false);
    assert_eq!(w.names(), ["a", "b"]);
    w.app.answered(*question, true);
    assert_eq!(w.names(), ["b"]);
    assert_eq!(w.launcher.borrow().stored.shortcuts().len(), 1);
}

#[test]
fn okey_chay_quyen_quan_tri_thi_khong_mo_loi_tat_va_noi_ly_do() {
    let mut board = LauncherBoard::default();
    board
        .add(classify_path(r"C:\a.exe", false).unwrap(), None, None)
        .unwrap();
    let mut w = World::after(Before {
        elevated: true,
        launcher: board,
        ..Before::default()
    });
    w.open_widget();
    let id = w.id(0);
    w.used(WidgetInput::Open(id));
    assert!(open_requests(&mut w).is_empty());
    assert!(w.widget().message.unwrap().contains("quyền quản trị"));
}

/// Programs the user picked in the dialog.
fn picked(paths: &[&str]) -> Vec<DroppedItem> {
    let item = |path: &&str| DroppedItem::Path {
        path: (*path).to_owned(),
        is_folder: false,
        icon: None,
    };
    paths.iter().map(item).collect()
}

#[test]
fn bam_o_cong_thi_chon_duoc_loi_tat_tren_may() {
    let mut w = World::new();
    w.open_widget();
    assert!(w.widget().can_add, "chưa có lối tắt nào cũng thêm được");
    w.app.take_effects();
    w.used(WidgetInput::AddShortcut);
    assert_eq!(w.app.take_effects(), [Effect::PickShortcuts]);
    w.used(WidgetInput::AddShortcut);
    assert!(w.app.take_effects().is_empty(), "hộp chọn đang mở");
    w.app
        .shortcuts_picked(Ok(picked(&[r"C:\Zalo.lnk", r"C:\tool.exe", r"C:\x.bat"])));
    assert_eq!(w.names(), ["Zalo", "tool"]);
    let message = w.widget().message.unwrap();
    assert!(message.contains("x.bat"), "mục bị từ chối: {message}");
    assert_eq!(w.launcher.borrow().stored.shortcuts().len(), 2);
    w.app.take_effects();
    w.used(WidgetInput::AddShortcut);
    assert_eq!(w.app.take_effects(), [Effect::PickShortcuts]);
}

#[test]
fn dong_hop_chon_thi_khong_doi_gi_va_mo_lai_duoc() {
    let mut w = with_files(&[r"C:\a.exe"]);
    let before = w.widget().message;
    w.used(WidgetInput::AddShortcut);
    w.app.shortcuts_picked(Err(OpenFailure::Cancelled));
    assert_eq!(w.names(), ["a"]);
    assert_eq!(w.widget().message, before);
    w.used(WidgetInput::AddShortcut);
    w.app.shortcuts_picked(Err(OpenFailure::Other));
    assert!(w.widget().message.unwrap().contains("hộp chọn"));
    w.app.take_effects();
    w.used(WidgetInput::AddShortcut);
    assert_eq!(w.app.take_effects(), [Effect::PickShortcuts]);
    // The widget was collapsed while the dialog was open.
    w.used(WidgetInput::Collapse);
    w.app.shortcuts_picked(Ok(picked(&[r"C:\b.exe"])));
    assert_eq!(w.launcher.borrow().stored.shortcuts().len(), 2);
    assert_eq!(w.notifications().len(), 1);
}

#[test]
fn okey_chay_quyen_quan_tri_thi_khong_mo_hop_chon_va_noi_ly_do() {
    let mut w = World::after(Before {
        elevated: true,
        ..Before::default()
    });
    w.open_widget();
    w.app.take_effects();
    w.used(WidgetInput::AddShortcut);
    assert!(w.app.take_effects().is_empty());
    assert!(w.widget().message.unwrap().contains("quyền quản trị"));
}

#[test]
fn bang_day_thi_khong_con_o_cong() {
    let mut w = World::new();
    w.open_widget();
    let paths: Vec<_> = (0..BOARD_CAPACITY)
        .map(|i| format!(r"C:\a{i}.exe"))
        .collect();
    let paths: Vec<_> = paths.iter().map(String::as_str).collect();
    w.app.items_dropped(picked(&paths[1..]));
    assert!(w.widget().can_add);
    w.app.items_dropped(picked(&paths[..1]));
    assert!(!w.widget().can_add);
}

#[test]
fn khong_luu_duoc_bang_loi_tat_thi_van_dung_duoc_va_duoc_bao() {
    let mut w = World::new();
    w.launcher.borrow_mut().fail = Some(desktop_shell::application::errors::SaveError::Io);
    w.open_widget();
    w.drop_paths(&[(r"C:\a.exe", false)]);
    assert_eq!(w.names(), ["a"]);
    assert!(w.widget().message.unwrap().contains("Chưa lưu được"));
    w.launcher.borrow_mut().fail = None;
    w.app.shut_down();
    assert_eq!(w.launcher.borrow().stored.shortcuts().len(), 1);
}

#[test]
fn duong_dan_khong_lot_vao_yeu_cau_mo_khi_in_ra() {
    let mut w = with_files(&[r"C:\Users\someone\a.exe"]);
    let id = w.id(0);
    w.used(WidgetInput::Open(id));
    let effects = w.app.take_effects();
    assert!(!format!("{effects:?}").contains("someone"));
    let url = classify_address("https://a.com/someone").unwrap();
    assert!(!format!("{url:?}").contains("someone"));
}

#[test]
fn widget_da_dong_truoc_khi_co_loi_mo_thi_nguoi_dung_van_duoc_bao() {
    let mut w = with_files(&[r"C:\a.exe"]);
    let id = w.id(0);
    w.used(WidgetInput::Open(id));
    w.used(WidgetInput::Collapse);
    assert!(!w.widget_is_open());
    w.app.take_effects();
    w.app.shortcut_opened(id, Err(OpenFailure::NoProgram));
    assert!(w.notifications()[0].contains("chưa có ứng dụng nào"));
    // Results about a shortcut that is gone, or for a closed widget, change nothing.
    w.app.shortcuts_checked(vec![(id, ShortcutHealth::Broken)]);
    w.open_widget();
    w.used(WidgetInput::Delete(id));
    w.app.answered(
        desktop_shell::application::shell::Question::DeleteShortcut(id),
        true,
    );
    w.app.shortcut_opened(id, Err(OpenFailure::Denied));
    w.app.take_effects();
    for input in [
        WidgetInput::Open(id),
        WidgetInput::Rename(id, "x".into()),
        WidgetInput::Move(id, 0),
        WidgetInput::Delete(id),
    ] {
        w.used(input);
    }
    assert!(
        w.app
            .take_effects()
            .iter()
            .all(|e| !matches!(e, Effect::Ask(..) | Effect::OpenShortcut(_)))
    );
    assert_eq!(w.widget().message, None);
}

#[test]
fn muc_duoc_tha_khong_lo_duong_dan_khi_in_ra() {
    let items = [
        DroppedItem::Path {
            path: r"C:\Users\someone".into(),
            is_folder: true,
            icon: None,
        },
        address("https://someone.example", Some("someone")),
        DroppedItem::Unreadable,
        DroppedItem::Unsupported,
    ];
    assert_eq!(
        format!("{items:?}"),
        "[Path, Address, Unreadable, Unsupported]"
    );
}

#[test]
fn dang_go_ten_moi_ma_widget_thu_gon_thi_ten_khong_mat() {
    let mut w = with_files(&[r"C:\a.exe"]);
    let id = w.id(0);
    // Collapsing comes first, then the end of typing.
    w.used(WidgetInput::Collapse);
    w.used(WidgetInput::Rename(id, "Tên mới".into()));
    assert!(!w.widget_is_open());
    let stored = w.launcher.borrow().stored.clone();
    assert_eq!(stored.shortcuts()[0].label.as_str(), "Tên mới");
}

#[test]
fn widget_da_thu_gon_truoc_khi_doc_xong_muc_vua_tha_thi_loi_tat_van_duoc_them_va_bao() {
    let mut w = World::new();
    w.open_widget();
    w.used(WidgetInput::Collapse);
    w.drop_paths(&[(r"E:\cham\a.exe", false)]);
    assert_eq!(w.launcher.borrow().stored.shortcuts().len(), 1);
    assert!(w.notifications()[0].contains("Đã thêm 1"));
    assert!(!w.widget_is_open(), "it does not open by itself");
}

#[test]
fn dang_mo_mot_loi_tat_thi_khong_mo_them_lan_nua_cho_toi_khi_xong() {
    let mut w = with_files(&[r"C:\a.exe", r"C:\b.exe"]);
    let (a, b) = (w.id(0), w.id(1));
    for id in [a, a, b, a] {
        w.used(WidgetInput::Open(id));
    }
    assert_eq!(open_requests(&mut w).len(), 2, "one for each");
    w.app.shortcut_opened(a, Ok(()));
    w.used(WidgetInput::Open(a));
    assert_eq!(open_requests(&mut w).len(), 1);
}

#[test]
fn thong_bao_cua_windows_khong_chua_ten_loi_tat() {
    // Windows keeps notifications in its own list, outside the files of OKey.
    let mut w = with_files(&[r"C:\DuAnMat.exe"]);
    let id = w.id(0);
    w.used(WidgetInput::Open(id));
    w.used(WidgetInput::Collapse);
    w.app.take_effects();
    w.app.shortcut_opened(id, Err(OpenFailure::NotFound));
    w.drop_paths(&[(r"C:\DuAnMat.bat", false)]);
    let notes = w.notifications();
    assert_eq!(notes.len(), 2);
    assert!(notes.iter().all(|n| !n.contains("DuAnMat")), "{notes:?}");
}

#[test]
fn xoa_loi_tat_thi_khong_con_ban_luu_truoc_nao_giu_no() {
    let mut w = with_files(&[r"C:\a.exe"]);
    let id = w.id(0);
    w.used(WidgetInput::Delete(id));
    w.app.answered(
        desktop_shell::application::shell::Question::DeleteShortcut(id),
        true,
    );
    assert_eq!(w.launcher.borrow().forgotten, 1);
}

#[test]
fn xoa_loi_tat_ma_ghi_loi_thi_lan_ghi_lai_van_xoa_ca_ban_truoc() {
    let mut w = with_files(&[r"C:\a.exe"]);
    let id = w.id(0);
    w.launcher.borrow_mut().fail = Some(desktop_shell::application::errors::SaveError::Io);
    let question = desktop_shell::application::shell::Question::DeleteShortcut(id);
    w.app.answered(question, true);
    assert_eq!(w.launcher.borrow().forgotten, 0);
    w.launcher.borrow_mut().fail = None;
    w.app.save_pending();
    assert_eq!(w.launcher.borrow().forgotten, 1);
}
