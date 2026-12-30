//! Feature-Test — interface in Vietnamese and English.
#![allow(clippy::unwrap_used, clippy::panic, reason = "tests")]

mod common;

use common::*;
use desktop_shell::application::launching::OpenFailure;
use desktop_shell::application::ports::LoadNotice;
use desktop_shell::application::removal_text::{self, DataLeft, Done};
use desktop_shell::application::settings_form::{Control, FieldId};
use desktop_shell::application::text::{self, TextKey, text};
use desktop_shell::domain::language::UiLanguage;
use desktop_shell::domain::macro_catalog::{MacroCatalog, MacroEntry};
use desktop_shell::domain::shortcut::{DropRejection, ShortcutHealth};
use typing_engine::InputMode;
use windows_input_integration::domain::chord::ChordRejection;
use windows_input_integration::domain::support::UnsupportedReason;

const GENERAL: usize = 3;

#[test]
fn chua_chon_ngon_ngu_thi_giao_dien_la_tieng_viet() {
    // The language of Windows is not even asked for.
    let w = World::new();
    assert_eq!(w.settings.borrow().stored.language, None);
    assert_eq!(w.app.language(), UiLanguage::Vietnamese);
    assert_eq!(
        w.app.tray_view().tooltip,
        "OKey — Tiếng Việt · Telex · Unicode"
    );
}

#[test]
fn doi_ngon_ngu_thi_menu_goi_y_cua_so_dang_mo_va_thong_bao_doi_ngay() {
    let mut w = World::new();
    w.open_page(GENERAL);
    w.select(FieldId::Language, 1);
    assert_eq!(w.app.language(), UiLanguage::English);
    let view = w.view();
    assert_eq!(view.title, "OKey — Settings");
    assert_eq!(
        view.pages,
        [
            "Vietnamese typing",
            "Switching modes",
            "Macros",
            "General",
            "Button and widget",
            "Permissions & privacy"
        ]
    );
    assert_eq!(view.close, "&Close");
    assert!(w.note(FieldId::About).unwrap().contains("free software"));
    assert_eq!(
        w.app.tray_view().tooltip,
        "OKey — Vietnamese · Telex · Unicode"
    );
    assert!(items(&w.app.menu()).iter().any(|(l, _)| *l == "E&xit"));
    w.app.processes_listed(["UniKeyNT.exe"]);
    assert!(
        w.notifications()
            .iter()
            .all(|n| n.contains("is running together"))
    );
    assert_eq!(
        w.settings.borrow().stored.language,
        Some(UiLanguage::English)
    );
    assert!(
        w.input.borrow().options.is_empty(),
        "typing is not disturbed"
    );
}

#[test]
fn ngon_ngu_da_chon_duoc_giu_cho_lan_mo_sau() {
    for language in UiLanguage::ALL {
        let w = World::after(Before {
            language: Some(language),
            ..Before::default()
        });
        assert_eq!(w.app.language(), language);
    }
}

#[test]
fn khong_chuoi_nao_rong_va_hai_ngon_ngu_deu_co_phim_truy_cap_nhu_nhau() {
    for key in TextKey::ALL {
        let [vi, en] = UiLanguage::ALL.map(|l| text(*key, l));
        assert!(!vi.trim().is_empty() && !en.trim().is_empty(), "{key:?}");
        // The name of a page, in a list or a sentence: shown as it is.
        if vi.contains(" & ") {
            continue;
        }
        assert_eq!(
            access_key(vi).is_some(),
            access_key(en).is_some(),
            "{key:?}: {vi} / {en}"
        );
        for label in [vi, en] {
            assert!(label.replace("&&", "").matches('&').count() <= 1);
        }
    }
}

#[test]
fn chuoi_co_tham_so_chua_du_tham_so_trong_ca_hai_ngon_ngu() {
    for l in UiLanguage::ALL {
        assert!(text::other_imes(&["UniKey", "EVKey"], l).contains("UniKey, EVKey"));
        assert!(text::about("9.8.7", l).contains("9.8.7"));
        for mode in [InputMode::Vietnamese, InputMode::English] {
            let line = text::remembered_app("code.exe", mode, l);
            assert!(line.contains("code.exe") && line.contains(text::mode_name(mode, l)));
        }
        for reason in [
            UnsupportedReason::HigherPrivilege,
            UnsupportedReason::StrategyUnavailable,
            UnsupportedReason::ChannelFailed,
        ] {
            let tip = text::tooltip_unsupported(reason, l);
            assert!(tip.encode_utf16().count() < 128, "Windows cuts it: {tip}");
        }
    }
    let distinct = |f: &dyn Fn(UiLanguage) -> String| {
        assert_ne!(f(UiLanguage::Vietnamese), f(UiLanguage::English));
    };
    for notice in [
        LoadNotice::RecoveredFromBackup,
        LoadNotice::ResetToDefaults,
        LoadNotice::SomeEntriesReset,
        LoadNotice::NewerVersion,
        LoadNotice::Unreadable,
    ] {
        distinct(&|l| text::load_notice(notice, l).to_owned());
        distinct(&|l| text::macro_load_notice(notice, l).to_owned());
    }
    for reason in [
        ChordRejection::NoModifier,
        ChordRejection::ModifierOnlyNeedsTwo,
        ChordRejection::WindowsKeyReserved,
        ChordRejection::SystemShortcut,
        ChordRejection::UtilityShortcut,
    ] {
        distinct(&|l| text::chord_rejection(reason, l).to_owned());
    }
    distinct(&text::tooltip_failed);
    for has_entry in [true, false] {
        distinct(&|l| removal_text::steps(has_entry, l).to_owned());
    }
    distinct(&|l| removal_text::data("D:/x", l));
    distinct(&|l| removal_text::folder("D:/x", l));
    distinct(&|l| removal_text::other_entry("D:/x", l));
    distinct(&|l| removal_text::failed(&["mục".to_owned()], l));
    for left in [DataLeft::Kept, DataLeft::OnlyOthers] {
        let about = |data| Done {
            program: None,
            data,
            other_entry: None,
        };
        distinct(&|l| {
            let whole = removal_text::done(about(Some(("D:/x", left))), l);
            whole.replace(&removal_text::done(about(None), l), "")
        });
        distinct(&|l| removal_text::done(about(None), l));
    }
    let entry = |content: &str| MacroEntry::new("vn", content).unwrap();
    let (macros, _) = MacroCatalog::from_file([("vn", "Việt Nam")]);
    let plan = macros.plan_import(vec![entry("khác")]);
    for l in UiLanguage::ALL {
        assert!(text::replace_macro(&entry("x"), l).contains("vn"));
        assert!(text::delete_macro(&entry("x"), l).contains("vn"));
        assert!(text::import_summary(&plan, 9, 8, l).contains('9'));
    }
    let long = text::macro_line(&entry(&"a".repeat(500)));
    assert!(long.chars().count() < 100 && long.ends_with('…'));
    distinct(&|l| text::replace_macro(&entry("x"), l));
    distinct(&|l| text::delete_macro(&entry("x"), l));
    distinct(&|l| text::import_summary(&plan, 9, 8, l));
    distinct(&|l| text::import_replace(3, l));
    distinct(&|l| text::import_done(3, 4, l));
    distinct(&|l| text::import_nothing(3, false, l));
    distinct(&|l| text::import_nothing(3, true, l));
    distinct(&|l| text::macros_more(3, l));
    for reason in [
        DropRejection::Unsupported,
        DropRejection::ScriptOrInstaller,
        DropRejection::BadAddress,
        DropRejection::Unreadable,
        DropRejection::BoardFull,
    ] {
        distinct(&|l| text::drop_refused(Some("TÊN"), reason, 0, l));
        distinct(&|l| text::drop_refused(None, reason, 2, l));
        for l in UiLanguage::ALL {
            assert!(text::drop_refused(Some("TÊN"), reason, 0, l).contains("TÊN"));
            assert!(text::drop_refused(None, reason, 2, l).contains('2'));
        }
    }
    for failure in [
        OpenFailure::NotFound,
        OpenFailure::NoProgram,
        OpenFailure::Denied,
        OpenFailure::Other,
    ] {
        distinct(&|l| text::open_failed(Some("TÊN"), failure, l));
        assert!(
            UiLanguage::ALL
                .iter()
                .all(|l| text::open_failed(Some("TÊN"), failure, *l).contains("TÊN"))
        );
    }
    for health in [ShortcutHealth::Broken, ShortcutHealth::NotChecked] {
        distinct(&|l| text::shortcut_caption("TÊN", Some(health), l));
    }
    distinct(&|l| text::shortcuts_added(1, l));
    distinct(&|l| text::shortcuts_added(5, l));
    distinct(&|l| text::delete_shortcut("TÊN", l));
    distinct(&|l| text::permission_state("X", true, l));
    distinct(&|l| text::permission_state("X", false, l));
    distinct(&|l| text::other_copy("C:/x.exe", l));
    distinct(&|l| text::other_copy_replaced("C:/x.exe", l));
    distinct(&|l| text::log_more(7, l));
    distinct(&|l| text::log_unreadable(7, l));
    distinct(&|l| text::log_header(l).to_owned());
    for l in UiLanguage::ALL {
        assert!(text::other_copy("C:/x.exe", l).contains("C:/x.exe"));
        assert!(text::log_more(7, l).contains('7'));
        assert!(text::log_unreadable(7, l).contains('7'));
        assert_eq!(text::log_header(l).matches('\t').count(), 2);
    }
}

#[test]
fn moi_o_trong_cua_so_cai_dat_dung_duoc_bang_ban_phim_trong_ca_hai_ngon_ngu() {
    for language in UiLanguage::ALL {
        for page in 0..6 {
            let mut w = World::after(Before {
                language: Some(language),
                ..Before::default()
            });
            w.open_page(page);
            w.toggle(FieldId::AutoCapitalize, true);
            if page == 1 {
                w.select(FieldId::ToggleChord, 2);
            }
            let view = w.view();
            let mut labels = vec![view.close];
            for field in &view.fields {
                match &field.control {
                    Control::Choice { label, .. }
                    | Control::Check { label, .. }
                    | Control::List { label, .. }
                    | Control::Button { label }
                    | Control::Edit { label, .. }
                    | Control::ReadOnly { label, .. } => labels.push(label),
                    Control::Note { .. } => {}
                }
            }
            let mut keys: Vec<_> = labels
                .iter()
                .map(|l| access_key(l).unwrap_or_else(|| panic!("no access key: {l}")))
                .collect();
            keys.sort_unstable();
            let unique = {
                let mut k = keys.clone();
                k.dedup();
                k.len()
            };
            assert_eq!(unique, keys.len(), "page {page} {language:?}: {labels:?}");
        }
    }
}

#[test]
fn lop_ve_giao_dien_khong_chua_chuoi_nao_viet_cung() {
    const ALLOWED: [&str; 66] = [
        // Window classes, messages and the lock.
        "BUTTON",
        "COMBOBOX",
        "EDIT",
        "LISTBOX",
        "STATIC",
        "TaskbarCreated",
        "SysListView32",
        "OkeyButton",
        "OkeyGroup",
        "OkeyHost",
        "OkeySettings",
        "OkeyWidget",
        r"Local\okey-single-instance",
        // Registry value read for the taskbar color.
        "SystemUsesLightTheme",
        r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
        // Look of the selection in a list.
        "Explorer",
        // Fonts of Windows with icons.
        "Segoe Fluent Icons",
        "Segoe MDL2 Assets",
        // Drag and drop, icons, file types, threads, the helper process.
        "UniformResourceLocatorW",
        "text/x-moz-url",
        "+",
        "--pick-shortcuts",
        "*.lnk;*.exe;*.url",
        "*.*",
        "shell32.dll",
        "exe",
        "{}\\\\",
        "dll",
        "ico",
        r"\\?\",
        "lnk",
        "url",
        ".{extension}",
        "{letter}:\\\\",
        "okey-job",
        "--open-shortcut",
        "--read-pictures",
        "--export-log",
        "--export-macros",
        "--pick-macro-file",
        "okey-go-tat.txt",
        "\\u{feff}{text}",
        "OkeySheet",
        // Registry: start-up list and policy (names, not texts); the file dialog.
        "OKey",
        r"Software\Microsoft\Windows\CurrentVersion\Run",
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
        r"Software\Policies\OKey",
        "StartupWithWindows",
        "Updates",
        // The new version and the previous one: argument and words between them; thread.
        r"Local\okey-update-watch",
        "--after-update",
        "ready",
        "left",
        "stay",
        "\\n",
        "okey-net",
        "okey-nhat-ky.txt",
        // Failure reports: argument, name offered, where Windows keeps its build number.
        "--export-crash",
        "okey-bao-loi.txt",
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        "CurrentBuildNumber",
        "{note}",
        "*.txt\\0*.txt\\0",
        "txt",
        // Rust itself, and empty texts filled in later.
        "system",
        "",
    ];
    const SOURCES: [(&str, &str); 43] = [
        (
            "message",
            include_str!("../src/infrastructure/win32/message.rs"),
        ),
        (
            "update_place",
            include_str!("../src/infrastructure/win32/update_place.rs"),
        ),
        (
            "net_process",
            include_str!("../src/infrastructure/win32/net_process.rs"),
        ),
        (
            "update_run",
            include_str!("../src/infrastructure/win32/update_run.rs"),
        ),
        (
            "host_update",
            include_str!("../src/infrastructure/win32/host_update.rs"),
        ),
        (
            "file_dialog",
            include_str!("../src/infrastructure/win32/file_dialog.rs"),
        ),
        (
            "host_sheets",
            include_str!("../src/infrastructure/win32/host_sheets.rs"),
        ),
        (
            "privacy_system",
            include_str!("../src/infrastructure/win32/privacy_system.rs"),
        ),
        (
            "quiet_crash",
            include_str!("../src/infrastructure/win32/quiet_crash.rs"),
        ),
        (
            "crash_note",
            include_str!("../src/infrastructure/win32/crash_note.rs"),
        ),
        (
            "sheet_window",
            include_str!("../src/infrastructure/win32/sheet_window.rs"),
        ),
        (
            "startup",
            include_str!("../src/infrastructure/win32/startup.rs"),
        ),
        (
            "drop_target",
            include_str!("../src/infrastructure/win32/drop_target.rs"),
        ),
        (
            "floating_button",
            include_str!("../src/infrastructure/win32/floating_button.rs"),
        ),
        (
            "fullscreen_watch",
            include_str!("../src/infrastructure/win32/fullscreen_watch.rs"),
        ),
        ("jobs", include_str!("../src/infrastructure/win32/jobs.rs")),
        (
            "launcher_grid",
            include_str!("../src/infrastructure/win32/launcher_grid.rs"),
        ),
        (
            "link_reader",
            include_str!("../src/infrastructure/win32/link_reader.rs"),
        ),
        (
            "opener",
            include_str!("../src/infrastructure/win32/opener.rs"),
        ),
        (
            "widget_window",
            include_str!("../src/infrastructure/win32/widget_window.rs"),
        ),
        (
            "grid_events",
            include_str!("../src/infrastructure/win32/grid_events.rs"),
        ),
        (
            "fields",
            include_str!("../src/infrastructure/win32/fields.rs"),
        ),
        (
            "files",
            include_str!("../src/infrastructure/win32/files.rs"),
        ),
        ("icon", include_str!("../src/infrastructure/win32/icon.rs")),
        ("mod", include_str!("../src/infrastructure/win32/mod.rs")),
        ("host", include_str!("../src/infrastructure/win32/host.rs")),
        ("tray", include_str!("../src/infrastructure/win32/tray.rs")),
        (
            "controls",
            include_str!("../src/infrastructure/win32/controls.rs"),
        ),
        (
            "instance",
            include_str!("../src/infrastructure/win32/instance.rs"),
        ),
        (
            "system",
            include_str!("../src/infrastructure/win32/system.rs"),
        ),
        (
            "input",
            include_str!("../src/infrastructure/win32/input.rs"),
        ),
        (
            "settings_window",
            include_str!("../src/infrastructure/win32/settings_window.rs"),
        ),
        (
            "settings_layout",
            include_str!("../src/infrastructure/win32/settings_layout.rs"),
        ),
        (
            "theme",
            include_str!("../src/infrastructure/win32/theme.rs"),
        ),
        (
            "paint",
            include_str!("../src/infrastructure/win32/paint.rs"),
        ),
        (
            "grid_drag",
            include_str!("../src/infrastructure/win32/grid_drag.rs"),
        ),
        (
            "widget_board",
            include_str!("../src/infrastructure/win32/widget_board.rs"),
        ),
        (
            "group_box",
            include_str!("../src/infrastructure/win32/group_box.rs"),
        ),
        (
            "layered",
            include_str!("../src/infrastructure/win32/layered.rs"),
        ),
        (
            "site_mark",
            include_str!("../src/infrastructure/win32/site_mark.rs"),
        ),
        (
            "item_menu",
            include_str!("../src/infrastructure/win32/item_menu.rs"),
        ),
        (
            "own_message",
            include_str!("../src/infrastructure/win32/own_message.rs"),
        ),
        (
            "widget_keys",
            include_str!("../src/infrastructure/win32/widget_keys.rs"),
        ),
    ];
    for (name, source) in SOURCES {
        // Test code sits at the end of each file.
        let product = source.split("#[cfg(test)]\nmod tests").next().unwrap();
        let product = product
            .split("/// Entry points for `host_tests`")
            .next()
            .unwrap();
        for line in product.lines() {
            let line = line.split("//").next().unwrap();
            if line.contains("reason = ") || line.contains("#[path") {
                continue;
            }
            for literal in line.split('"').skip(1).step_by(2) {
                assert!(
                    ALLOWED.contains(&literal),
                    "{name}: {literal:?} looks like interface text; put it in `text.rs`"
                );
            }
        }
    }
}
