//! The window about updates and the ways the host ends, driven by window messages. Nothing
//! connects and no other version is started.

use std::time::Duration;

use software_update::application::change_over::Opening;
use windows_sys::Win32::UI::WindowsAndMessaging::{IDCANCEL, WM_CLOSE};

use super::*;
use crate::application::menu::MenuCommand;
use crate::application::shell::Effect;
use crate::application::updates::UpdateTimer;
use crate::infrastructure::win32::host::Leaving;

/// A notification of the tray was clicked (`NIN_BALLOONUSERCLICK`).
const NOTIFICATION_CLICKED: isize = 0x405;

#[test]
fn the_window_about_updates_opens_from_the_menu_and_closes() {
    let _r = running("OkeyUpdateTest1");
    for close_with_button in [true, false] {
        test_api::with_app(|app| app.menu_command(MenuCommand::CheckForUpdates));
        let window = test_api::update_sheet().unwrap();
        // SAFETY: valid window.
        assert_eq!(unsafe { IsWindowVisible(window) }, 0, "hidden in tests");
        assert_eq!(text_of(window), "OKey — Cập nhật");
        if close_with_button {
            click(window, IDCANCEL);
        } else {
            send(window, WM_CLOSE, 0, 0);
            pump();
        }
        assert_eq!(test_api::update_sheet(), None);
    }
    test_api::finish();
}

#[test]
fn a_click_on_a_notification_without_a_new_version_opens_nothing() {
    let r = running("OkeyUpdateTest2");
    send(r.window, WM_OKEY_TRAY, 0, NOTIFICATION_CLICKED);
    pump();
    assert_eq!(test_api::update_sheet(), None);
    test_api::finish();
}

#[test]
fn leaving_for_another_version_is_told_to_the_caller() {
    for (class, effect, expected) in [
        ("OkeyUpdateTest3", Effect::ChangeOver, Leaving::ChangeOver),
        ("OkeyUpdateTest4", Effect::StartAgain, Leaving::StartAgain),
        ("OkeyUpdateTest5", Effect::Quit, Leaving::ForGood),
    ] {
        let r = running(class);
        test_api::perform(effect, r.window);
        assert!(pump(), "the loop is asked to end");
        assert_eq!(test_api::why_finished(), expected);
    }
}

#[test]
fn timers_start_and_stop_and_a_fetch_that_is_not_there_can_be_stopped() {
    let r = running("OkeyUpdateTest6");
    let timer = |after| Effect::UpdateTimer(UpdateTimer::CleanUp, after);
    test_api::perform(timer(Some(Duration::from_secs(60))), r.window);
    test_api::perform(timer(None), r.window);
    test_api::perform(Effect::StopFetch, r.window);
    test_api::perform(Effect::RaiseUpdate, r.window);
    test_api::fire_timers(r.window);
    assert_eq!(test_api::why_finished(), Leaving::ForGood);
}

#[test]
fn a_new_version_reports_as_soon_as_its_icon_is_there() {
    let answered = StoredLedger::Known(Vec::new());
    let list = World::new(&TestKey::new(), r"C:\okey.exe", answered);
    let updates = Updates {
        opening: Opening::WatchItself,
        ..Updates::impossible(Version::parse("0.2.0").unwrap())
    };
    let r = running_after("OkeyUpdateTest7", &list, updates);
    // Ready: after the time is over it stays instead of starting again.
    test_api::fire_timers(r.window);
    assert!(!pump());
    assert_eq!(test_api::why_finished(), Leaving::ForGood);
}

/// The standard input of a test is closed, so the "previous version" ends without a word.
#[test]
#[allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "waits for the thread that listens"
)]
fn a_watched_version_says_that_it_works_and_goes_on_alone_when_nobody_answers() {
    let answered = StoredLedger::Known(Vec::new());
    let list = World::new(&TestKey::new(), r"C:\okey.exe", answered);
    let updates = Updates {
        opening: Opening::UnderWatch,
        ..Updates::impossible(Version::parse("0.2.0").unwrap())
    };
    let r = running_after("OkeyUpdateTest8", &list, updates);
    let in_order = || {
        let mut in_order = false;
        test_api::with_app(|app| in_order = app.leaves_in_order());
        in_order
    };
    assert!(in_order(), "it works, and somebody watches");
    let start = std::time::Instant::now();
    while in_order() && start.elapsed() < Duration::from_secs(20) {
        std::thread::sleep(Duration::from_millis(5));
        pump();
    }
    assert!(!in_order(), "nobody watches any more");
    test_api::fire_timers(r.window);
    assert!(!pump(), "it stays");
    assert_eq!(test_api::why_finished(), Leaving::ForGood);
}

#[test]
fn a_watched_version_closed_by_the_user_takes_its_leave() {
    let answered = StoredLedger::Known(Vec::new());
    let list = World::new(&TestKey::new(), r"C:\okey.exe", answered);
    let updates = Updates {
        opening: Opening::UnderWatch,
        ..Updates::impossible(Version::parse("0.2.0").unwrap())
    };
    let _r = running_after("OkeyUpdateTest9", &list, updates);
    // The answer has not been looked at yet: it leaves in order.
    assert_eq!(test_api::why_finished(), Leaving::ForGood);
}

#[test]
fn waking_up_and_shutting_down_are_heard() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        PBT_APMRESUMEAUTOMATIC, WM_ENDSESSION, WM_POWERBROADCAST,
    };
    let r = running("OkeyUpdateTest10");
    send(
        r.window,
        WM_POWERBROADCAST,
        PBT_APMRESUMEAUTOMATIC as usize,
        0,
    );
    send(r.window, WM_POWERBROADCAST, 0, 0);
    send(r.window, WM_ENDSESSION, 1, 0);
    assert!(pump());
    assert!(r.log.try_iter().any(|l| l == "stopped"), "no key any more");
    assert_eq!(test_api::why_finished(), Leaving::ForGood);
}
