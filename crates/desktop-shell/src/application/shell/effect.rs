//! What the shell asks of the host window.

use std::fmt;
use std::time::Duration;

use privacy_permissions::domain::connection::ConnectionPermit;

use crate::application::launching::OpenRequest;
use crate::application::updates::UpdateTimer;
use crate::domain::launcher::ShortcutId;
use crate::domain::shortcut::ShortcutTarget;

/// A question answered with yes or no before anything happens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Question {
    /// Restore default settings.
    ResetDefaults,
    /// Delete every remembered mode.
    ForgetAllApps,
    /// Delete a shortcut.
    DeleteShortcut(ShortcutId),
    /// Delete the activity log.
    ClearLog,
    /// Replace the macro with the same key.
    ReplaceMacro,
    /// Delete a macro.
    DeleteMacro,
    /// Leave while a countdown or the stopwatch runs.
    LeaveTimer,
}

/// What the host window must do. `Debug` tells only which: texts can hold macros.
#[derive(PartialEq, Eq)]
pub enum Effect {
    /// Show a tray notification (never takes the focus).
    Notify(String),
    /// Ask, then call [`super::ShellApp::answered`].
    Ask(Question, String),
    /// Show a notification and play the sound of Windows for it.
    Ring(String),
    /// (Re)start the timer of the countdown, once, with this many milliseconds, or stop it; then
    /// call [`super::ShellApp::timer_due`].
    CountdownTimer(Option<u32>),
    /// (Re)start the save timer: [`SAVE_DELAY_MS`], once.
    StartSaveTimer,
    /// Bring the settings window to the front.
    RaiseSettings,
    /// Bring the widget to the front, with the keyboard.
    RaiseWidget,
    /// Show the widget on top, without taking the keyboard from the application the user is in.
    ShowWidget,
    /// Ask Windows to report [`crate::domain::hide_hotkey::HIDE_HOTKEY`] from every application,
    /// then call [`super::ShellApp::hotkey_held`]; or give the keys back (`false`).
    HoldHotkey(bool),
    /// Look whether these targets exist, then call [`super::ShellApp::shortcuts_checked`]. All of
    /// them have a drive letter; a mapped network drive must not be touched.
    CheckShortcuts(Vec<(ShortcutId, ShortcutTarget)>),
    /// Open a shortcut the user asked for, then call [`super::ShellApp::shortcut_opened`].
    OpenShortcut(OpenRequest),
    /// Let the user choose shortcuts on this computer, look at them as at dropped items, then
    /// call [`super::ShellApp::shortcuts_picked`].
    PickShortcuts,
    /// Open [`crate::application::launching::home_page`] in the browser, then call
    /// [`super::ShellApp::home_page_opened`].
    OpenHomePage,
    /// Start the process with the window that converts text, then call
    /// [`super::ShellApp::text_tools_opened`]. No text goes with it.
    OpenTextTools,
    /// Show the window about permissions: `true` in front, `false` (first start) without
    /// taking the keyboard from an application the user is typing in.
    RaiseConsent(bool),
    /// Bring the privacy policy to the front.
    RaisePolicy,
    /// Ask where to save this text, save it, then call [`super::ShellApp::log_exported`].
    ExportLog(String),
    /// Ask where to save the failure report, save it, then call
    /// [`super::ShellApp::crash_saved`].
    ExportCrash(String),
    /// Ask where to save the macros, save them, then call [`super::ShellApp::macros_exported`].
    ExportMacros(String),
    /// Let the user pick a macro file, read it, then call [`super::ShellApp::macro_file_read`].
    PickMacroFile,
    /// Bring the preview of an import to the front.
    RaiseImport,
    /// Show the window about a failure of the last run: `true` in front, `false` without taking
    /// the keyboard.
    RaiseCrash(bool),
    /// Bring the window about removing OKey to the front.
    RaiseRemoval,
    /// Let `okey-net.exe` connect as the permit says, then call
    /// [`super::ShellApp::fetched`].
    Fetch(ConnectionPermit),
    /// End the connection going on; its result still arrives.
    StopFetch,
    /// Bring the window about updates to the front.
    RaiseUpdate,
    /// (Re)start this timer, once, or stop it (`None`); then call
    /// [`super::ShellApp::update_timer`].
    UpdateTimer(UpdateTimer, Option<Duration>),
    /// Tell the previous version, which is watching, that this one receives keys and shows its
    /// icon; then call [`super::ShellApp::watcher_said`] with its answer.
    SayReady,
    /// Leave OKey and put the new version in its place.
    ChangeOver,
    /// Leave OKey and start it again.
    StartAgain,
    /// Show this last message, then leave OKey.
    Goodbye(String),
    /// Leave OKey.
    Quit,
}

impl fmt::Debug for Effect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Notify(_) => "Notify",
            Self::Ask(..) => "Ask",
            Self::StartSaveTimer => "StartSaveTimer",
            Self::RaiseSettings => "RaiseSettings",
            Self::RaiseWidget => "RaiseWidget",
            Self::ShowWidget => "ShowWidget",
            Self::HoldHotkey(_) => "HoldHotkey",
            Self::CheckShortcuts(_) => "CheckShortcuts",
            Self::OpenShortcut(_) => "OpenShortcut",
            Self::PickShortcuts => "PickShortcuts",
            Self::OpenHomePage => "OpenHomePage",
            Self::OpenTextTools => "OpenTextTools",
            Self::RaiseConsent(_) => "RaiseConsent",
            Self::RaisePolicy => "RaisePolicy",
            Self::ExportLog(_) => "ExportLog",
            Self::ExportCrash(_) => "ExportCrash",
            Self::ExportMacros(_) => "ExportMacros",
            Self::PickMacroFile => "PickMacroFile",
            Self::RaiseImport => "RaiseImport",
            Self::RaiseCrash(_) => "RaiseCrash",
            Self::RaiseRemoval => "RaiseRemoval",
            Self::Fetch(_) => "Fetch",
            Self::StopFetch => "StopFetch",
            Self::Ring(_) => "Ring",
            Self::CountdownTimer(_) => "CountdownTimer",
            Self::RaiseUpdate => "RaiseUpdate",
            Self::UpdateTimer(..) => "UpdateTimer",
            Self::SayReady => "SayReady",
            Self::ChangeOver => "ChangeOver",
            Self::StartAgain => "StartAgain",
            Self::Goodbye(_) => "Goodbye",
            Self::Quit => "Quit",
        })
    }
}
