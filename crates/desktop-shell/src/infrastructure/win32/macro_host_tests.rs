//! The page about macros, driven by window messages.

use windows_sys::Win32::UI::WindowsAndMessaging::{IDCANCEL, IDOK, LB_GETCOUNT};

use super::*;
use crate::application::settings_form::Page;
use crate::domain::macro_file::read_macro_file;

// Fields without a note: on, in English, search, list, key, content, save, delete.
const ON: i32 = FIRST_FIELD;
const SEARCH: i32 = FIRST_FIELD + 2;
const LIST: i32 = FIRST_FIELD + 3;
const KEY: i32 = FIRST_FIELD + 4;
const CONTENT: i32 = FIRST_FIELD + 5;
const SAVE: i32 = FIRST_FIELD + 6;
const DELETE: i32 = FIRST_FIELD + 7;

fn macro_page(r: &Running) -> HWND {
    let settings = open_settings(r);
    let page = Page::ALL.iter().position(|p| *p == Page::Macros).unwrap();
    choose(settings, PAGES, LB_SETCURSEL, page, LBN_SELCHANGE);
    settings
}

/// Puts a text into a box the way typing does: the box reports every change.
fn type_text(window: HWND, id: i32, text: &str) {
    set_text(item(window, id), text);
    pump();
}

fn count(settings: HWND, list: i32) -> isize {
    send(item(settings, list), LB_GETCOUNT, 0, 0)
}

#[test]
fn a_macro_typed_in_the_boxes_is_saved_found_changed_and_deleted() {
    let r = running("OkeyMacroTest1");
    let settings = macro_page(&r);
    type_text(settings, KEY, "vn");
    type_text(settings, CONTENT, "Việt Nam");
    click(settings, SAVE);
    let saved = || r.saved.borrow().macros.entries().len();
    assert_eq!(saved(), 1);
    // The note is the first field now: everything moved by one, and the boxes are empty.
    assert_eq!(text_of(item(settings, KEY + 1)), "");
    assert_eq!(text_of(item(settings, CONTENT + 1)), "");
    assert_eq!(count(settings, LIST + 1), 1);
    type_text(settings, SEARCH + 1, "khong co");
    assert_eq!(count(settings, LIST + 1), 0);
    type_text(settings, SEARCH + 1, "nam");
    assert_eq!(count(settings, LIST + 1), 1);
    // Picking it fills the boxes; the note goes, so the fields move back.
    choose(settings, LIST + 1, LB_SETCURSEL, 0, LBN_SELCHANGE);
    assert_eq!(text_of(item(settings, KEY)), "vn");
    assert_eq!(text_of(item(settings, CONTENT)), "Việt Nam");
    assert_eq!(
        text_of(item(settings, SEARCH)),
        "nam",
        "what was typed stays"
    );
    // Questions are answered with yes here.
    type_text(settings, CONTENT, "Vietnam");
    click(settings, SAVE);
    let content = r
        .saved
        .borrow()
        .macros
        .entries()
        .first()
        .unwrap()
        .content()
        .to_owned();
    assert_eq!(content, "Vietnam");
    type_text(settings, SEARCH + 1, "");
    // Nothing is picked: deleting is not possible.
    assert!(!is_enabled(item(settings, DELETE + 1)));
    choose(settings, LIST + 1, LB_SETCURSEL, 0, LBN_SELCHANGE);
    assert!(is_enabled(item(settings, DELETE)));
    click(settings, DELETE);
    assert_eq!(saved(), 0);
    assert_eq!(text_of(item(settings, KEY + 1)), "");
    test_api::finish();
}

#[test]
fn macros_reach_the_input_threads_only_when_they_are_in_use() {
    let r = running("OkeyMacroTest2");
    test_api::fire_timers(r.window);
    let early: Vec<_> = r.log.try_iter().collect();
    assert!(!early.iter().any(|l| l == "ReplaceMacros"), "{early:?}");
    let settings = macro_page(&r);
    click(settings, ON);
    assert!(r.saved.borrow().settings.input.typing.macros);
    let log: Vec<_> = r.log.try_iter().collect();
    assert!(log.iter().any(|l| l.starts_with("SetOptions")), "{log:?}");
    assert!(
        log.iter().any(|l| l.starts_with("ReplaceMacros")),
        "{log:?}"
    );
    test_api::finish();
}

#[test]
fn the_preview_of_an_import_changes_nothing_until_it_is_confirmed() {
    let r = running("OkeyMacroTest3");
    let read = || test_api::with_app(|app| app.macro_file_read(Ok(read_macro_file(b"a\tx\nb\ty"))));
    read();
    let preview = test_api::import_sheet().unwrap();
    click(preview, IDCANCEL);
    assert_eq!(test_api::import_sheet(), None);
    assert!(r.saved.borrow().macros.entries().is_empty());
    read();
    click(test_api::import_sheet().unwrap(), IDOK);
    assert_eq!(r.saved.borrow().macros.entries().len(), 2);
    test_api::finish();
}
