//! Entry points for `host_tests`.

use super::*;
use crate::domain::tray::TrayGlyph;

pub(in crate::infrastructure::win32) const TIMER_COUNTDOWN: usize = super::TIMER_COUNTDOWN;

pub(in crate::infrastructure::win32) fn start(
    class: &'static str,
    make_app: impl FnOnce(Arc<dyn Waker>) -> ShellApp,
) -> HWND {
    let options = HostOptions {
        class,
        interactive: false,
        notify_icon: |_, _| true,
    };
    super::start(options, make_app).expect("hidden window")
}

pub(in crate::infrastructure::win32) fn finish() {
    let _for_good = super::finish();
}

pub(in crate::infrastructure::win32) fn run_message_loop() {
    super::message_loop();
}

pub(in crate::infrastructure::win32) fn with_app(f: impl FnOnce(&mut ShellApp)) {
    assert!(update(f));
}

pub(in crate::infrastructure::win32) fn settings_window() -> Option<HWND> {
    match with_host(|h| h.settings.as_ref().map(SettingsWindow::handle)) {
        Access::Done(window) => window,
        Access::Busy | Access::Gone => None,
    }
}

pub(in crate::infrastructure::win32) fn widget_window() -> Option<HWND> {
    with_widget(|w| w.handle())
}

pub(in crate::infrastructure::win32) fn accepts_drops() -> bool {
    with_widget(|w| w.accepts_drops()) == Some(true)
}

pub(in crate::infrastructure::win32) fn button_window() -> HWND {
    match with_host(|h| h.button.as_ref().map(FloatingButton::handle)) {
        Access::Done(Some(window)) => window,
        _ => panic!("no floating button"),
    }
}

/// Lets the widget handle a key message as the message loop does.
pub(in crate::infrastructure::win32) fn translate(message: &MSG) -> bool {
    translated(message)
}

pub(in crate::infrastructure::win32) fn glyph() -> TrayGlyph {
    match with_host(|h| h.app.tray_view().icon.glyph) {
        Access::Done(glyph) => glyph,
        Access::Busy | Access::Gone => panic!("no host"),
    }
}

/// Every timer at once, without waiting.
pub(in crate::infrastructure::win32) fn fire_timers(window: HWND) {
    for id in [
        TIMER_SAVE,
        TIMER_LOOK_AROUND,
        TIMER_TRIM,
        TIMER_ADD_ICON,
        TIMER_STARTED,
        TIMER_COUNTDOWN,
        99,
    ]
    .into_iter()
    .chain(updates::TIMERS)
    {
        assert!(on_timer(window, id));
    }
}

/// The window about permissions and the policy.
pub(in crate::infrastructure::win32) fn sheets() -> (Option<HWND>, Option<HWND>) {
    let handle = |s: &Option<SheetWindow>| s.as_ref().map(SheetWindow::handle);
    match with_host(|h| (handle(&h.consent), handle(&h.policy))) {
        Access::Done(windows) => windows,
        Access::Busy | Access::Gone => (None, None),
    }
}

/// The preview of an import.
pub(in crate::infrastructure::win32) fn import_sheet() -> Option<HWND> {
    match with_host(|h| h.import.as_ref().map(SheetWindow::handle)) {
        Access::Done(window) => window,
        Access::Busy | Access::Gone => None,
    }
}

/// The window about updates.
pub(in crate::infrastructure::win32) fn update_sheet() -> Option<HWND> {
    match with_host(|h| h.update.as_ref().map(SheetWindow::handle)) {
        Access::Done(window) => window,
        Access::Busy | Access::Gone => None,
    }
}

/// The window about a failure of the last run.
pub(in crate::infrastructure::win32) fn crash_sheet() -> Option<HWND> {
    match with_host(|h| h.crash.as_ref().map(SheetWindow::handle)) {
        Access::Done(window) => window,
        Access::Busy | Access::Gone => None,
    }
}

/// Ends the host and tells why it ended.
pub(in crate::infrastructure::win32) fn why_finished() -> Leaving {
    super::finish()
}

/// Does what the shell asks the host for.
pub(in crate::infrastructure::win32) fn perform(effect: Effect, window: HWND) {
    let Access::Done(options) = with_host(|h| h.options) else {
        panic!("no host");
    };
    super::perform(effect, window, options);
}

/// The window about removing OKey.
pub(in crate::infrastructure::win32) fn removal_sheet() -> Option<HWND> {
    match with_host(|h| h.removal.as_ref().map(SheetWindow::handle)) {
        Access::Done(window) => window,
        Access::Busy | Access::Gone => None,
    }
}
