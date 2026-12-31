//! Feature-Test — the window that converts text: opened by the user only, in a process of its
//! own; the clipboard is touched only there and only when the user asks.
#![allow(clippy::unwrap_used, clippy::panic, reason = "tests")]

mod common;

use common::disk::{Disk, dir};
use common::*;
use desktop_shell::application::launching::OpenFailure;
use desktop_shell::application::menu::MenuCommand;
use desktop_shell::application::shell::Effect;
use desktop_shell::application::text_tools::{
    ClipboardProblem, SOURCES, TARGETS, TextToolsForm, TextToolsInput as Input, TextToolsLabels,
};
use desktop_shell::application::widget::WidgetInput;
use desktop_shell::domain::language::UiLanguage;
use desktop_shell::infrastructure::storage::file_store::FileStore;
use text_tools::{MAX_CHARS, SourceCharset};
use typing_engine::OutputCharset;

const TCVN3: &str = "C\u{E9}ng h\u{DF}a x\u{B7} h\u{E9}i chñ ngh\u{DC}a ViÖt Nam";
const UNICODE: &str = "Cộng hòa xã hội chủ nghĩa Việt Nam";

fn form() -> TextToolsForm {
    TextToolsForm::new(UiLanguage::Vietnamese)
}

fn after(inputs: impl IntoIterator<Item = Input>) -> TextToolsForm {
    let mut form = form();
    for input in inputs {
        form.used(input);
    }
    form
}

fn from(charset: SourceCharset) -> usize {
    SOURCES.iter().position(|c| *c == charset).unwrap()
}

fn to(charset: OutputCharset) -> usize {
    TARGETS.iter().position(|c| *c == charset).unwrap()
}

// ---- Opening ---------------------------------------------------------------------------

#[test]
fn mo_tu_menu_khay_va_tu_widget() {
    let mut w = World::new();
    w.app.take_effects();
    w.choose(MenuCommand::OpenTextTools);
    assert_eq!(w.app.take_effects(), [Effect::OpenTextTools]);
    w.open_widget();
    w.app.take_effects();
    w.used(WidgetInput::OpenTextTools);
    assert_eq!(w.app.take_effects(), [Effect::OpenTextTools]);
    assert!(w.widget_is_open(), "the widget stays");
}

#[test]
fn chi_mo_khi_nguoi_dung_chon() {
    let mut w = World::new();
    w.app.second_instance_started();
    w.app.tray_clicked();
    w.app.button_clicked();
    w.app.input_events_arrived();
    w.app.woke_up();
    w.used(WidgetInput::OpenTextTools);
    let effects = w.app.take_effects();
    assert!(
        !effects.contains(&Effect::OpenTextTools),
        "no widget, no click"
    );
}

#[test]
fn khong_mo_duoc_thi_noi_cho_nguoi_dung_mo_duoc_thi_khong_noi_gi() {
    let mut w = World::new();
    w.app.take_effects();
    w.app.text_tools_opened(Ok(()));
    assert_eq!(w.notifications(), [""; 0]);
    w.app.text_tools_opened(Err(OpenFailure::Other));
    let told = w.notifications();
    assert_eq!(told.len(), 1);
    assert!(told[0].contains("Chuyển mã"), "{told:?}");
}

// ---- Converting ------------------------------------------------------------------------

#[test]
fn dan_vao_thi_okey_doan_bang_ma_noi_ra_va_ket_qua_hien_ngay() {
    let form = after([Input::Pasted(TCVN3.into())]);
    let view = form.view();
    assert_eq!(view.from, from(SourceCharset::Tcvn3));
    assert_eq!(view.to, to(OutputCharset::UnicodePrecomposed));
    assert_eq!(view.result, UNICODE);
    assert!(view.can_copy);
    assert!(view.message.contains("đoán") && view.message.contains("TCVN3"));
    assert!(view.message.contains(".VnTimeH"), "capitals of that font");
}

#[test]
fn doi_van_ban_hay_lua_chon_thi_ket_qua_doi_ngay_tu_van_ban_nguon() {
    let mut form = after([Input::Edited("Đường Huế".into())]);
    assert_eq!(form.view().result, "Đường Huế");
    form.used(Input::RemoveMarks(true));
    assert_eq!(form.view().result, "Duong Hue");
    form.used(Input::Upper(true));
    assert_eq!(form.view().result, "DUONG HUE");
    // Capitals or small letters, not both; from the source, not from the last result.
    form.used(Input::Lower(true));
    let view = form.view();
    assert!(view.lower && !view.upper && view.remove_marks);
    assert_eq!(view.result, "duong hue");
    form.used(Input::Lower(false));
    form.used(Input::RemoveMarks(false));
    assert_eq!(form.view().result, "Đường Huế");
    form.used(Input::To(to(OutputCharset::VniWindows)));
    assert_eq!(form.view().result, "Ñ\u{F6}\u{F4}\u{F8}ng Hue\u{E1}");
    assert!(form.view().message.contains("VNI-Times"));
    form.used(Input::Edited(String::new()));
    let view = form.view();
    assert_eq!(
        (view.result, view.can_copy, view.message.as_str()),
        ("", false, "")
    );
}

#[test]
fn nguoi_dung_da_chon_bang_ma_nguon_thi_okey_khong_tu_doi_khi_go_tiep() {
    let mut form = after([
        Input::Edited("c\u{B8}".into()),
        Input::From(from(SourceCharset::Tcvn3)),
    ]);
    assert_eq!(form.view().result, "cá");
    form.used(Input::Edited("c\u{B8} v".into()));
    assert_eq!(form.view().from, from(SourceCharset::Tcvn3));
    // Another text that says nothing keeps the choice; one that is certain does not.
    form.used(Input::Pasted("b\u{B8}n".into()));
    assert_eq!(form.view().result, "bán");
    // The user corrected this very guess: more of the same does not bring it back.
    let mut corrected = after([
        Input::Pasted(TCVN3.into()),
        Input::From(from(SourceCharset::Unicode)),
    ]);
    corrected.used(Input::Pasted(format!("{TCVN3} {TCVN3}")));
    assert_eq!(corrected.view().from, from(SourceCharset::Unicode));
    form.used(Input::Pasted(UNICODE.into()));
    assert_eq!(form.view().from, from(SourceCharset::Unicode));
    assert_eq!(form.view().result, UNICODE);
}

#[test]
fn khong_chac_bang_ma_nao_thi_chon_unicode_va_noi_ra() {
    let form = after([Input::Pasted("c\u{B8}".into())]);
    let view = form.view();
    assert_eq!(
        (view.from, view.result),
        (from(SourceCharset::Unicode), "c\u{B8}")
    );
    assert!(view.message.contains("chưa chắc"), "{}", view.message);
    let form = after([Input::Pasted("plain text".into())]);
    assert_eq!(form.view().message, "", "the same in every character set");
}

#[test]
fn ky_tu_khong_co_trong_bang_ma_dich_thi_bao_so_luong() {
    let mut form = after([Input::Edited("Giá “5 €”".into())]);
    form.used(Input::To(to(OutputCharset::Tcvn3)));
    let view = form.view();
    assert!(view.message.starts_with("3 ký tự"), "{}", view.message);
    assert!(view.message.contains("có thể hiện thành chữ khác"));
    assert!(view.message.contains(".VnTime"));
    assert!(view.result.contains('€'));
}

#[test]
fn qua_mot_trieu_ky_tu_thi_bao_va_khong_co_ket_qua_bi_cat() {
    let mut form = after([Input::Edited("a".repeat(MAX_CHARS + 1))]);
    let view = form.view();
    assert_eq!((view.result, view.can_copy), ("", false));
    assert!(view.message.contains("1 triệu"));
    form.used(Input::Edited("a".into()));
    assert_eq!(form.view().result, "a");
    // Already refused at the clipboard: the text in the window stays.
    form.used(Input::NotPasted(ClipboardProblem::TooLong));
    let view = form.view();
    assert_eq!(view.result, "a");
    assert!(view.message.contains("1 triệu"));
}

#[test]
fn giao_dien_tieng_anh_cung_noi_du() {
    let mut form = TextToolsForm::new(UiLanguage::English);
    form.used(Input::Pasted(TCVN3.into()));
    assert!(form.view().message.contains("in TCVN3"));
    form.used(Input::To(to(OutputCharset::VniWindows)));
    form.used(Input::Pasted("Giá 5 €".into()));
    form.used(Input::From(from(SourceCharset::Unicode)));
    assert!(form.view().message.starts_with("1 character does not"));
    form.used(Input::Edited("Giá “5 €”".into()));
    assert!(form.view().message.starts_with("3 characters do not"));
    // No such choice in the window.
    let before = form.view().result.to_owned();
    form.used(Input::To(99));
    form.used(Input::From(99));
    assert_eq!(form.view().result, before);
}

// ---- Clipboard -------------------------------------------------------------------------

#[test]
fn dan_hay_chep_khong_duoc_thi_noi_ly_do_chep_xong_thi_bao() {
    let mut form = after([Input::Edited("a".into())]);
    for (problem, words) in [
        (ClipboardProblem::Busy, "thử lại"),
        (ClipboardProblem::NoText, "không có chữ"),
    ] {
        form.used(Input::NotPasted(problem));
        assert!(form.view().message.contains(words), "{problem:?}");
    }
    form.used(Input::Copied(Err(ClipboardProblem::Busy)));
    assert!(form.view().message.contains("thử lại"));
    form.used(Input::Copied(Ok(())));
    assert!(form.view().message.contains("Đã chép"));
    // Said once: it is no longer true for another result.
    form.used(Input::Upper(true));
    assert!(!form.view().message.contains("Đã chép"));
}

#[test]
fn chi_cua_so_chuyen_ma_dung_toi_clipboard() {
    /// Every way to the clipboard Windows has, and a message that makes a box use it.
    const WAYS: [&str; 18] = [
        "OpenClipboard",
        "GetClipboardData",
        "SetClipboardData",
        "EmptyClipboard",
        "EnumClipboardFormats",
        "CountClipboardFormats",
        "IsClipboardFormatAvailable",
        "GetPriorityClipboardFormat",
        "GetClipboardSequenceNumber",
        "GetClipboardOwner",
        "GetUpdatedClipboardFormats",
        "SetClipboardViewer",
        "AddClipboardFormatListener",
        "OleGetClipboard",
        "OleSetClipboard",
        "DataTransfer",
        "WM_COPY",
        "WM_CUT",
    ];
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = 0;
    let mut callers = Vec::new();
    for entry in read_dir(&crates) {
        for (name, source) in sources(&entry.join("src")) {
            files += 1;
            // Renamed, it would escape the names looked for here.
            for alias in ["clipboard as ", "text_tools_window as ", "opener as "] {
                assert!(!source.contains(alias), "{name}: {alias}");
            }
            let is_here = entry.ends_with("desktop-shell");
            if !is_here || (name != "clipboard.rs" && name != "clipboard_tests.rs") {
                let found = WAYS.iter().find(|w| source.contains(**w));
                assert!(found.is_none(), "{name}: {found:?}");
                assert!(!source.contains("WM_PASTE") || name.starts_with("text_tools_window"));
            }
            // Tests only name its problems; they do not come with the program.
            if name.ends_with("_tests.rs") {
                continue;
            }
            if source.contains("clipboard::") {
                callers.push(name.clone());
            }
            if source.contains("text_tools_window::") {
                callers.push(name);
            }
        }
    }
    assert!(files > 100, "looked at {files} files");
    callers.sort();
    // The window is only reached through the process started for it.
    assert_eq!(callers, ["opener.rs", "text_tools_window.rs"]);
    let opener = include_str!("../src/infrastructure/win32/opener.rs");
    let helper = opener.split("pub(super) fn run_helper(").nth(1).unwrap();
    let helper = helper.split("\n}\n").next().unwrap();
    assert!(helper.contains("text_tools_window::run("));
    let used: Vec<_> = opener.split("text_tools_window::").skip(1).collect();
    let is_known = |rest: &&str| rest.starts_with("run(version)") || rest.starts_with("ARGUMENT");
    assert!(used.iter().all(is_known));
    assert_eq!(opener.matches("text_tools_window::run").count(), 1);
    // And that one runs what a helper was started for, before OKey does anything else.
    let start = include_str!("../src/infrastructure/win32/mod.rs");
    assert_eq!(start.matches("run_helper(").count(), 1);
    assert!(start.contains("leave(opener::run_helper(helper, product.version));"));
    for (name, source) in sources(&crates.join("desktop-shell/src")) {
        let may = ["mod.rs", "opener.rs"].contains(&name.as_str());
        assert!(may || !source.contains("run_helper"), "{name}");
    }
}

#[test]
fn cua_so_chuyen_ma_khong_co_chuoi_giao_dien_viet_cung() {
    let sources = [
        include_str!("../src/infrastructure/win32/text_tools_window.rs"),
        include_str!("../src/infrastructure/win32/clipboard.rs"),
    ];
    let names = [
        "--convert-text",
        "OkeyTextTools",
        r"Local\okey-text-tools",
        "STATIC",
        "EDIT",
        "BUTTON",
        "",
        // Line ends, as written in the source.
        r"\r\n",
        r"\n",
    ];
    for line in sources.iter().flat_map(|s| s.lines()) {
        let line = line.split("//").next().unwrap();
        if line.contains("reason = ") || line.contains("#[path") || line.contains("extern") {
            continue;
        }
        for literal in line.split('"').skip(1).step_by(2) {
            assert!(names.contains(&literal), "{literal:?} belongs in `text.rs`");
        }
    }
}

#[allow(
    clippy::disallowed_methods,
    reason = "reads the sources of the workspace"
)]
fn read_dir(folder: &std::path::Path) -> Vec<std::path::PathBuf> {
    let entries = std::fs::read_dir(folder).unwrap();
    entries.map(|e| e.unwrap().path()).collect()
}

/// Every source file below a folder.
#[allow(
    clippy::disallowed_methods,
    reason = "reads the sources of the workspace"
)]
fn sources(folder: &std::path::Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for path in read_dir(folder) {
        if path.is_dir() {
            out.extend(sources(&path));
        } else if path.extension().is_some_and(|e| e == "rs") {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            out.push((name, std::fs::read_to_string(&path).unwrap()));
        }
    }
    out
}

// ---- The window ------------------------------------------------------------------------

#[test]
fn cua_so_noi_ro_chi_chep_chu_va_moi_nut_co_phim_truy_cap_rieng() {
    let notes = ["không giữ phông", "not the font"];
    for (language, note) in UiLanguage::ALL.into_iter().zip(notes) {
        let labels = TextToolsLabels::new(language, "9.8.7");
        assert_eq!(labels.version, "OKey 9.8.7");
        assert!(labels.note.contains(note), "{}", labels.note);
        let all = [
            labels.source,
            labels.result,
            labels.paste,
            labels.remove_marks,
            labels.upper,
            labels.lower,
            labels.copy,
        ];
        let mut keys: Vec<_> = all.iter().map(|l| access_key(l).unwrap()).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), all.len(), "{all:?}");
        // Twice in the window: no access key that would mean two things.
        assert!(labels.charsets.iter().all(|l| access_key(l).is_none()));
    }
}

#[test]
fn cua_so_chi_doc_ngon_ngu_trong_thu_muc_du_lieu_khong_ghi_gi() {
    let settings = |text: &str| {
        let disk = Disk::default();
        disk.put("settings.toml", text);
        let store = FileStore::new(disk.clone(), Some(dir()));
        let before = disk.names();
        let language = store.appearance().0;
        assert_eq!(disk.names(), before, "nothing written, nothing set aside");
        language
    };
    assert_eq!(
        settings("schema = 1\nlanguage = \"en\"\n"),
        UiLanguage::English
    );
    assert_eq!(settings("schema = 1\n"), UiLanguage::Vietnamese);
    assert_eq!(settings("<<< damaged"), UiLanguage::Vietnamese);
    let nowhere = FileStore::new(Disk::default(), None);
    assert_eq!(nowhere.appearance().0, UiLanguage::Vietnamese);
}

#[test]
fn chan_doan_khong_in_ra_noi_dung() {
    let mut form = after([Input::Pasted("BiMat".into())]);
    form.used(Input::RemoveMarks(true));
    for (input, name) in [
        (Input::NotPasted(ClipboardProblem::Busy), "NotPasted"),
        (Input::Copied(Ok(())), "Copied"),
        (Input::From(0), "From"),
        (Input::To(0), "To"),
        (Input::RemoveMarks(true), "RemoveMarks"),
        (Input::Upper(true), "Upper"),
        (Input::Lower(true), "Lower"),
    ] {
        assert_eq!(format!("{input:?}"), name);
    }
    // What the shell asks for is named, never quoted.
    for (effect, name) in [
        (Effect::OpenTextTools, "OpenTextTools"),
        (Effect::RaiseSettings, "RaiseSettings"),
        (Effect::RaiseWidget, "RaiseWidget"),
        (Effect::RaisePolicy, "RaisePolicy"),
        (Effect::RaiseImport, "RaiseImport"),
        (Effect::RaiseRemoval, "RaiseRemoval"),
        (Effect::CheckShortcuts(Vec::new()), "CheckShortcuts"),
        (Effect::ExportMacros("BiMat".into()), "ExportMacros"),
    ] {
        assert_eq!(format!("{effect:?}"), name);
    }
    let printed = format!(
        "{form:?} {:?} {:?} {:?}",
        form.view(),
        Input::Pasted("BiMat".into()),
        Input::Edited("BiMat".into())
    );
    assert!(printed.contains("TextToolsForm") && printed.contains("Pasted"));
    assert!(!printed.contains("BiMat"), "{printed}");
}
