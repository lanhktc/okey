//! The host and its sheets (the window about permissions, the privacy policy, the preview of an
//! import, removing OKey, updates, a failure) and the file dialogs.

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetActiveWindow, GetFocus};
use windows_sys::Win32::UI::WindowsAndMessaging::MSG;

use super::{
    Access, Host, TIMER_TRIM, TRIM_DELAY_MS, start_timer, update, window_of_the_user, with_host,
};
use crate::application::sheet::{SheetButton, SheetView};
use crate::application::shell::Effect;
use crate::infrastructure::win32::paint::use_style;
use crate::infrastructure::win32::sheet_window::SheetWindow;

/// What a sheet is about.
#[derive(Clone, Copy)]
enum About {
    Consent,
    Policy,
    Import,
    Removal,
    Update,
    Crash,
}

/// Brings a sheet in line with its view; `true` when it was closed.
fn render(sheet: &mut Option<SheetWindow>, view: Option<SheetView>) -> bool {
    match (view, sheet.as_mut()) {
        (Some(view), Some(window)) => window.show(view),
        (Some(view), None) => *sheet = SheetWindow::open(view),
        (None, Some(_)) => {
            *sheet = None;
            return true;
        }
        (None, None) => {}
    }
    false
}

impl Host {
    /// Paints everything that is open again when the user chose another look. The floating
    /// button looks after itself.
    pub(super) fn follow_style(&mut self) {
        if !use_style(self.app.style()) {
            return;
        }
        if let Some(settings) = &self.settings {
            settings.style_changed();
        }
        if let Some(widget) = &mut self.widget {
            widget.style_changed();
        }
        self.sheets().for_each(|s| s.style_changed());
    }

    pub(super) fn render_sheets(&mut self) {
        let closed = [
            render(&mut self.consent, self.app.consent_view()),
            render(&mut self.policy, self.app.policy_view()),
            render(&mut self.import, self.app.import_view()),
            render(&mut self.removal, self.app.removal_view()),
            render(&mut self.update, self.app.update_view()),
            render(&mut self.crash, self.app.crash_view()),
        ];
        if closed.contains(&true) {
            start_timer(self.window, TIMER_TRIM, TRIM_DELAY_MS);
        }
    }

    /// WHY: a window that is raised takes the keyboard while the host is in use, so the window
    /// that loses it cannot ask the host to remember where the keyboard was.
    pub(super) fn remember_focus(&mut self) {
        if let Some(settings) = &mut self.settings {
            settings.remember_focus();
        }
        self.sheets().for_each(SheetWindow::remember_focus);
    }

    /// The same the other way round: a sheet was closed and `active` has the keyboard now.
    fn restore_focus(&mut self, active: HWND) {
        if let Some(settings) = &self.settings
            && settings.handle() == active
        {
            settings.restore_focus();
        }
        if let Some(sheet) = self.sheets().find(|s| s.handle() == active) {
            sheet.restore_focus();
        }
    }

    fn sheets(&mut self) -> impl Iterator<Item = &mut SheetWindow> {
        let sheets = self.consent.iter_mut().chain(&mut self.policy);
        sheets
            .chain(&mut self.import)
            .chain(&mut self.removal)
            .chain(&mut self.update)
            .chain(&mut self.crash)
    }
}

/// Does what a change asked for: brings a sheet to the front, or asks for a file. Not
/// `interactive`: nothing appears, saving succeeds and picking a file never ends.
pub(super) fn perform(effect: Effect, interactive: bool) {
    if !interactive {
        update(|app| match effect {
            Effect::ExportLog(_) => app.log_exported(Ok(())),
            Effect::ExportCrash(_) => app.crash_saved(Ok(())),
            Effect::ExportMacros(_) => app.macros_exported(Ok(())),
            _ => {}
        });
        return;
    }
    let is_free = window_of_the_user().is_none();
    // WHY raising inside: it sends messages to OKey's own windows; they only need the host for
    // what the user does, which arrives later.
    with_host(|h| {
        h.remember_focus();
        match effect {
            // On the first start the window takes the keyboard only when the user is not
            // working in an application.
            Effect::RaiseConsent(in_front) => raise(h.consent.as_ref(), in_front || is_free),
            Effect::RaisePolicy => raise(h.policy.as_ref(), true),
            Effect::RaiseImport => raise(h.import.as_ref(), true),
            Effect::RaiseRemoval => raise(h.removal.as_ref(), true),
            Effect::RaiseCrash(in_front) => raise(h.crash.as_ref(), in_front),
            Effect::ExportLog(text) => h.jobs.export(text),
            Effect::ExportCrash(text) => h.jobs.export_crash(text),
            Effect::ExportMacros(text) => h.jobs.export_macros(text),
            Effect::PickMacroFile => h.jobs.pick_macro_file(),
            _ => {}
        }
    });
}

fn raise(sheet: Option<&SheetWindow>, in_front: bool) {
    if let Some(sheet) = sheet {
        sheet.raise(in_front);
    }
}

/// Runs `f` on the sheet with this window, unless the host is busy.
pub(in crate::infrastructure::win32) fn with_sheet(window: HWND, f: impl FnOnce(&mut SheetWindow)) {
    with_host(|h| {
        if let Some(sheet) = h.sheets().find(|s| s.handle() == window) {
            f(sheet);
        }
    });
}

/// A button of a sheet was pressed, or the sheet is being closed.
pub(in crate::infrastructure::win32) fn sheet_pressed(window: HWND, id: usize) {
    let is = |sheet: &Option<SheetWindow>| sheet.as_ref().is_some_and(|s| s.handle() == window);
    let pressed = with_host(|h| {
        let about = if is(&h.policy) {
            About::Policy
        } else if is(&h.import) {
            About::Import
        } else if is(&h.removal) {
            About::Removal
        } else if is(&h.update) {
            About::Update
        } else if is(&h.crash) {
            About::Crash
        } else {
            About::Consent
        };
        let sheet = h.sheets().find(|s| s.handle() == window);
        sheet.and_then(|s| s.pressed(id)).map(|p| (about, p))
    });
    let Access::Done(Some((about, (button, checks)))) = pressed else {
        return;
    };
    update(|app| match (about, button) {
        (About::Policy, SheetButton::Leave) => app.policy_closed(),
        (About::Policy, _) => {}
        (About::Import, button) => app.import_used(button, &checks),
        (About::Removal, button) => app.removal_used(button, &checks),
        (About::Update, button) => app.update_used(button),
        (About::Crash, button) => app.crash_used(button),
        (About::Consent, button) => app.consent_used(button, &checks),
    });
    if button == SheetButton::Policy {
        return;
    }
    // SAFETY: no arguments.
    let (active, focus) = unsafe { (GetActiveWindow(), GetFocus()) };
    // On one of its controls it is where the user put it.
    if focus.is_null() || focus == active {
        with_host(|h| h.restore_focus(active));
    }
}

/// Lets the sheet a message belongs to handle its keys.
pub(super) fn translated(message: &MSG) -> bool {
    let handles = with_host(|h| h.sheets().map(|s| s.handle()).collect::<Vec<_>>());
    let Access::Done(handles) = handles else {
        return false;
    };
    // The host is not held while keys are handled: that may need it.
    handles
        .into_iter()
        .any(|window| SheetWindow::is_dialog_message(window, message))
}
