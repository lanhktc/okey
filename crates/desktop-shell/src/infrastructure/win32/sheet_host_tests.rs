//! The window of the first start, the request and the policy, driven by window messages with a
//! start-up list of this test only.

use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    IDCANCEL, IDOK, LB_GETCOUNT, WA_INACTIVE, WM_ACTIVATE, WM_CLOSE, WM_DPICHANGED, WM_KEYDOWN,
    WM_SETFOCUS,
};

use super::*;
use crate::application::settings_form::Page;

const ALLOW: i32 = 10;
const POLICY: i32 = 11;
/// Below two paragraphs.
const CHECK: i32 = 102;

/// Answer of [`place_of`]: the keyboard is there.
const THERE: HWND = std::ptr::without_provenance_mut(1);

/// Whether the keyboard is on `control`; otherwise where it is.
fn place_of(control: HWND) -> HWND {
    let now = focus();
    if now == control { THERE } else { now }
}

/// The user goes from `control` of `window` to another window: `window` remembers it.
fn leave_from(window: HWND, control: HWND) {
    let left = || {
        set_focus(control);
        send(window, WM_ACTIVATE, WA_INACTIVE as usize, 0);
        focus()
    };
    undisturbed(left, control);
}

/// Where the keyboard is when `window` gets it.
fn enter(window: HWND) -> HWND {
    set_focus(null_mut());
    send(window, WM_SETFOCUS, 0, 0);
    focus()
}

const EXE: &str = r"C:\okey.exe";

fn entry(world: &World) -> Actual {
    world.actual(SystemChangeKind::StartupRegistration)
}

/// Opens the settings window on the page about permissions.
fn privacy_page(r: &Running) -> HWND {
    let settings = open_settings(r);
    let page = Page::ALL.len() - 1;
    choose(settings, PAGES, LB_SETCURSEL, page, LBN_SELCHANGE);
    settings
}

#[test]
fn allowing_in_the_window_of_the_first_start_adds_the_entry() {
    let key = TestKey::new();
    let world = World::new(&key, EXE, StoredLedger::Missing);
    let _r = running_with("OkeySheetTest1", &world);
    pump();
    let (consent, _) = test_api::sheets();
    let consent = consent.unwrap();
    // SAFETY: valid window.
    assert_eq!(unsafe { IsWindowVisible(consent) }, 0);
    click(consent, POLICY);
    let (still_there, policy) = test_api::sheets();
    assert_eq!(still_there, Some(consent));
    let policy = policy.unwrap();
    send(policy, WM_CLOSE, 0, 0);
    pump();
    assert_eq!(test_api::sheets(), (Some(consent), None));
    assert_eq!(entry(&world), Actual::Absent);
    click(consent, CHECK);
    click(consent, IDOK);
    assert_eq!(test_api::sheets(), (None, None));
    assert_eq!(entry(&world), Actual::Active);
    // SAFETY: plain value.
    assert_eq!(unsafe { IsWindow(consent) }, 0);
    test_api::finish();
}

#[test]
fn closing_the_window_of_the_first_start_allows_nothing() {
    let key = TestKey::new();
    let world = World::new(&key, EXE, StoredLedger::Missing);
    let _r = running_with("OkeySheetTest2", &world);
    let consent = test_api::sheets().0.unwrap();
    click(consent, CHECK);
    send(consent, WM_CLOSE, 0, 0);
    pump();
    assert_eq!(test_api::sheets().0, None);
    assert_eq!(entry(&world), Actual::Absent);
    test_api::finish();
}

#[test]
fn a_permission_is_asked_for_given_and_taken_back_from_the_page() {
    let key = TestKey::new();
    let world = World::new(&key, EXE, StoredLedger::Known(Vec::new()));
    let r = running_with("OkeySheetTest3", &world);
    let settings = privacy_page(&r);
    // State, button.
    let action = FIRST_FIELD + 1;
    let label = || text_of(item(settings, action));
    assert_eq!(label(), "Cấp &quyền…");
    click(settings, action);
    let request = test_api::sheets().0.unwrap();
    click(request, IDCANCEL);
    assert_eq!(entry(&world), Actual::Absent);
    click(settings, action);
    click(test_api::sheets().0.unwrap(), ALLOW);
    assert_eq!(entry(&world), Actual::Active);
    assert_eq!(label(), "Th&u hồi");
    click(settings, action);
    assert_eq!(entry(&world), Actual::Absent);
    // The keyboard stays in the same place, though the button is another one each time.
    let taken_back = || {
        click(settings, action);
        click(test_api::sheets().0.unwrap(), ALLOW);
        set_focus(item(settings, action));
        click(settings, action);
        place_of(item(settings, action))
    };
    undisturbed(taken_back, THERE);
    test_api::finish();
}

#[test]
fn opening_and_closing_the_sheets_fifty_times_leaves_nothing_behind() {
    let r = running("OkeySheetTest4");
    let settings = privacy_page(&r);
    let action = FIRST_FIELD + 1;
    let round = || {
        click(settings, action);
        let request = test_api::sheets().0.unwrap();
        click(request, POLICY);
        send(test_api::sheets().1.unwrap(), WM_CLOSE, 0, 0);
        pump();
        click(request, IDCANCEL);
        assert_eq!(test_api::sheets(), (None, None));
    };
    // SAFETY: pseudo-handle of this process, plain flags (0: GDI, 1: USER).
    let objects = || [0, 1].map(|kind| unsafe { GetGuiResources(GetCurrentProcess(), kind) });
    for _ in 0..5 {
        round();
    }
    let before = objects();
    for _ in 0..50 {
        round();
    }
    let after = objects();
    for (b, a) in before.iter().zip(after) {
        assert!(a <= b + 5, "{before:?} -> {after:?}");
    }
    test_api::finish();
}

#[test]
fn the_keyboard_starts_at_the_first_choice_comes_back_to_its_place_and_esc_allows_nothing() {
    let key = TestKey::new();
    let world = World::new(&key, EXE, StoredLedger::Missing);
    let _r = running_with("OkeySheetTest5", &world);
    let consent = test_api::sheets().0.unwrap();
    undisturbed(|| enter(consent), item(consent, CHECK));
    leave_from(consent, item(consent, POLICY));
    undisturbed(|| enter(consent), item(consent, POLICY));
    send(consent, WM_DPICHANGED, 0, 0);
    let escape = MSG {
        hwnd: consent,
        message: WM_KEYDOWN,
        wParam: usize::from(VK_ESCAPE),
        ..MSG::default()
    };
    assert!(test_api::translate(&escape));
    pump();
    assert_eq!(test_api::sheets().0, None);
    assert_eq!(entry(&world), Actual::Absent);
    test_api::finish();
}

#[test]
fn a_request_starts_on_cancel_so_a_key_held_down_allows_nothing() {
    let r = running("OkeySheetTest6");
    click(privacy_page(&r), FIRST_FIELD + 1);
    let request = test_api::sheets().0.unwrap();
    undisturbed(|| enter(request), item(request, IDCANCEL));
    test_api::finish();
}

#[test]
fn an_open_request_follows_the_language() {
    let r = running("OkeySheetTest7");
    let settings = privacy_page(&r);
    click(settings, FIRST_FIELD + 1);
    let request = test_api::sheets().0.unwrap();
    assert_eq!(text_of(item(request, ALLOW)), "Cho &phép");
    choose(settings, PAGES, LB_SETCURSEL, 3, LBN_SELCHANGE);
    choose(settings, FIRST_FIELD, CB_SETCURSEL, 1, CBN_SELCHANGE);
    assert_eq!(test_api::sheets().0, Some(request));
    assert_eq!(text_of(item(request, ALLOW)), "&Allow");
    assert_eq!(text_of(request), "OKey — Permission");
    test_api::finish();
}

#[test]
fn the_log_is_saved_and_deleted_from_the_page() {
    let r = running("OkeySheetTest8");
    let settings = privacy_page(&r);
    let action = FIRST_FIELD + 1;
    click(settings, action);
    click(test_api::sheets().0.unwrap(), IDCANCEL);
    // Two permissions with state and button, review, policy, absent, filter, list, save, delete.
    let (list, save, delete) = (FIRST_FIELD + 8, FIRST_FIELD + 9, FIRST_FIELD + 10);
    let entries = |first| send(item(settings, FIRST_FIELD + first), LB_GETCOUNT, 0, 0);
    assert_eq!(entries(8), 2, "asked and cancelled");
    click(settings, save);
    // The result is the first field now; the others moved down.
    assert_eq!(
        text_of(item(settings, FIRST_FIELD)),
        "Đã xuất nhật ký ra file."
    );
    assert_eq!(entries(9), 2);
    click(settings, delete + 1);
    assert_eq!(send(item(settings, list), LB_GETCOUNT, 0, 0), 1);
    test_api::finish();
}

#[test]
fn what_is_checked_stays_when_the_language_changes() {
    let key = TestKey::new();
    let world = World::new(&key, EXE, StoredLedger::Missing);
    let r = running_with("OkeySheetTest9", &world);
    let consent = test_api::sheets().0.unwrap();
    click(consent, CHECK);
    let settings = open_settings(&r);
    choose(settings, PAGES, LB_SETCURSEL, 3, LBN_SELCHANGE);
    choose(settings, FIRST_FIELD, CB_SETCURSEL, 1, CBN_SELCHANGE);
    assert_eq!(text_of(item(consent, IDOK)), "&Done");
    click(consent, IDOK);
    assert_eq!(entry(&world), Actual::Active);
    test_api::finish();
}

#[test]
fn the_keyboard_comes_back_to_the_button_that_opened_the_request() {
    let r = running("OkeySheetTest10");
    let settings = privacy_page(&r);
    let action = FIRST_FIELD + 1;
    click(settings, action);
    // As when the request comes to the front.
    leave_from(settings, item(settings, action));
    let request = test_api::sheets().0.unwrap();
    // The button is another one afterwards ("take back"), in the same place.
    click(request, ALLOW);
    undisturbed(|| enter(settings), item(settings, action));
    test_api::finish();
}

#[test]
fn closing_a_sheet_gives_the_keyboard_back_to_the_window_below() {
    let key = TestKey::new();
    let world = World::new(&key, EXE, StoredLedger::Missing);
    let r = running_with("OkeySheetTest11", &world);
    let consent = test_api::sheets().0.unwrap();
    // Closes the policy while `window` is the active one and the keyboard is on `control`.
    let close_policy = |window, control| {
        click(consent, POLICY);
        // SAFETY: window of this thread; only its own message queue is affected.
        unsafe { SetActiveWindow(window) };
        set_focus(control);
        send(test_api::sheets().1.unwrap(), WM_CLOSE, 0, 0);
        pump();
        focus()
    };
    leave_from(consent, item(consent, POLICY));
    undisturbed(|| close_policy(consent, null_mut()), item(consent, POLICY));
    let settings = privacy_page(&r);
    let action = item(settings, FIRST_FIELD + 1);
    undisturbed(|| close_policy(settings, action), action);
    test_api::finish();
}

#[test]
fn removing_okey_takes_the_entry_back_and_ends_the_program() {
    let key = TestKey::new();
    let world = World::new(&key, EXE, StoredLedger::Missing);
    let r = running_with("OkeySheetTest12", &world);
    let consent = test_api::sheets().0.unwrap();
    click(consent, CHECK);
    click(consent, IDOK);
    assert_eq!(entry(&world), Actual::Active);
    let settings = privacy_page(&r);
    let remove = child_ids(settings).iter().map(|c| c.0).max().unwrap();
    assert!(text_of(item(settings, remove)).contains("Gỡ O&Key"));
    click(settings, remove);
    click(test_api::removal_sheet().unwrap(), IDCANCEL);
    assert_eq!(test_api::removal_sheet(), None);
    assert_eq!(entry(&world), Actual::Active);
    click(settings, remove);
    let sheet = test_api::removal_sheet().unwrap();
    // Not `click`: the program ends, and nothing may be asked of it afterwards.
    // Enter outside of a button must not remove anything.
    send(sheet, WM_COMMAND, IDOK as usize, 0);
    pump();
    assert_eq!(entry(&world), Actual::Active);
    send(item(sheet, ALLOW), BM_CLICK, 0, 0);
    assert!(pump(), "asked to leave");
    assert_eq!(entry(&world), Actual::Absent);
    test_api::finish();
}

#[test]
fn a_failure_of_the_last_run_is_shown_after_start_and_saved_or_discarded() {
    const FOUND: &str =
        "okey-crash 1\r\nversion 0.1.0\r\ntime 2026-12-28T14:03:22+07:00\r\ncause program ?\r\n";
    for (class, button) in [
        ("OkeySheetTest13", Some(ALLOW)),
        ("OkeySheetTest14", Some(IDCANCEL)),
        ("OkeySheetTest15", None),
    ] {
        NOTE.with(|n| *n.borrow_mut() = Some(FOUND.to_owned()));
        let r = running(class);
        assert_eq!(test_api::crash_sheet(), None, "keys and icon first");
        test_api::fire_timers(r.window);
        let sheet = test_api::crash_sheet().unwrap();
        assert!(text_of(item(sheet, 101)).contains("Phiên bản OKey: 0.1.0"));
        match button {
            Some(button) => click(sheet, button),
            None => {
                send(sheet, WM_CLOSE, 0, 0);
                pump();
            }
        }
        assert_eq!(test_api::crash_sheet(), None);
        assert_eq!(NOTE.with(|n| n.borrow().clone()), None);
        test_api::finish();
    }
}
