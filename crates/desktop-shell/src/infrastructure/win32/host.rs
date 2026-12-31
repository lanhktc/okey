//! The hidden window every message comes to, and the message loop of the UI thread.
//!
//! State changes happen in [`update`] while the host is borrowed; anything that waits for the
//! user (menu, question) happens after, so that input events and a second start are still
//! handled meanwhile. Messages from other programs are not trusted: they carry nothing, and
//! at most wake OKey, open its settings window or close it.

use std::cell::{Cell, RefCell};
use std::ptr::{null, null_mut};
use std::sync::Arc;

use windows_input_integration::application::Waker;
use windows_input_integration::domain::context::Surface;
use windows_input_integration::infrastructure::win32::focus::surface_of;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::Diagnostics::Debug::MessageBeep;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::Input::Ime::ImmDisableIME;
use windows_sys::Win32::UI::Shell::{
    ABN_FULLSCREENAPP, NIN_BALLOONUSERCLICK, NIN_SELECT, NINF_KEY,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    ChangeWindowMessageFilterEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GetForegroundWindow, GetMessageTime, GetMessageW, GetWindowThreadProcessId, KillTimer,
    MB_ICONASTERISK, MSG, MSGFLT_ALLOW, PBT_APMRESUMEAUTOMATIC, PostMessageW, PostQuitMessage,
    RegisterClassExW, RegisterWindowMessageW, SetForegroundWindow, SetTimer, TranslateMessage,
    WM_APP, WM_CLOSE, WM_CONTEXTMENU, WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_ENDSESSION,
    WM_HOTKEY, WM_POWERBROADCAST, WM_QUERYENDSESSION, WM_SETTINGCHANGE, WM_TIMER, WNDCLASSEXW,
    WS_OVERLAPPED,
};

#[path = "host_sheets.rs"]
mod sheets;
#[cfg(test)]
#[path = "host_test_api.rs"]
pub(super) mod test_api;
#[path = "host_update.rs"]
mod updates;

pub(super) use self::sheets::{sheet_pressed, with_sheet};
use super::controls::class_name;
use super::crash_note;
use super::drop_target::RawItem;
use super::floating_button::{FloatingButton, screens};
use super::fullscreen_watch::FullScreenWatch;
use super::hotkey::Hotkey;
use super::input::PostWaker;
use super::item_menu::choose_action;
use super::jobs::{Done, Jobs};
use super::message::{Buttons, message_box};
use super::net_process::Connection;
use super::settings_window::{SettingsWindow, Used};
use super::sheet_window::SheetWindow;
use super::tray::{NotifyIcon, Tray, choose_from_menu, notification_area};
use super::widget_window::{WidgetWindow, next_input};
use super::{system, wide};
use crate::application::launching::OpenFailure;
use crate::application::shell::{Effect, Question, SAVE_DELAY_MS, ShellApp};
use crate::application::text::{TextKey, text};
use crate::application::widget::WidgetInput;
use crate::domain::hide_hotkey::HIDE_HOTKEY;
use crate::domain::language::UiLanguage;

/// Class of the hidden window; a second copy finds the running one by it.
pub(super) const HOST_CLASS: &str = "OkeyHost";
/// Input events are waiting.
const WM_OKEY_INPUT: u32 = WM_APP + 1;
/// Something happened to the tray icon.
pub(super) const WM_OKEY_TRAY: u32 = WM_APP + 2;
/// Another copy was started: show yourself.
pub(super) const WM_OKEY_SHOW: u32 = WM_APP + 3;
/// The theme, the scale or the screens changed.
const WM_OKEY_LOOK_CHANGED: u32 = WM_APP + 4;
/// Explorer restarted.
const WM_OKEY_ADD_ICON: u32 = WM_APP + 5;
/// A job on another thread is done.
const WM_OKEY_DONE: u32 = WM_APP + 6;
/// The taskbar reports something (`FullScreenWatch`).
const WM_OKEY_TASKBAR: u32 = WM_APP + 7;

#[cfg(test)]
thread_local! {
    /// Shortcuts that would have been opened, in order.
    pub(super) static OPENED: RefCell<Vec<crate::domain::launcher::ShortcutId>> =
        const { RefCell::new(Vec::new()) };
}

const TIMER_SAVE: usize = 1;
const TIMER_LOOK_AROUND: usize = 2;
const TIMER_TRIM: usize = 3;
const TIMER_ADD_ICON: usize = 4;
const TIMER_STARTED: usize = 5;
/// The countdown ends; 6 to 8 belong to updating.
const TIMER_COUNTDOWN: usize = 9;
/// Looking for other input methods waits until start-up is over.
const LOOK_AROUND_DELAY_MS: u32 = 1_500;
/// The same, when the settings window opens.
const LOOK_AGAIN_DELAY_MS: u32 = 50;
/// Between two attempts to add the tray icon.
const ADD_ICON_DELAY_MS: u32 = 2_000;
/// What can wait until keys are received and the icon is there.
const STARTED_DELAY_MS: u32 = 10;
/// Delay between closing a window and giving its memory back.
const TRIM_DELAY_MS: u32 = 1_000;
/// Enter on the tray icon is reported twice by some Windows versions.
const KEY_REPEAT_MS: i32 = 250;
/// The icon was activated with the keyboard.
const NIN_KEYSELECT: u32 = NIN_SELECT | NINF_KEY;

/// What tests switch off.
#[derive(Clone, Copy)]
pub(super) struct HostOptions {
    class: &'static str,
    /// Visible windows and real questions. Otherwise nothing appears on the screen and every
    /// question is answered yes.
    interactive: bool,
    notify_icon: NotifyIcon,
}

impl HostOptions {
    pub(super) const PRODUCT: Self = Self {
        class: HOST_CLASS,
        interactive: true,
        notify_icon: notification_area,
    };
}

struct Host {
    app: ShellApp,
    window: HWND,
    options: HostOptions,
    tray: Tray,
    settings: Option<SettingsWindow>,
    button: Option<FloatingButton>,
    widget: Option<WidgetWindow>,
    consent: Option<SheetWindow>,
    policy: Option<SheetWindow>,
    import: Option<SheetWindow>,
    removal: Option<SheetWindow>,
    crash: Option<SheetWindow>,
    update: Option<SheetWindow>,
    /// What `okey-net.exe` is doing for OKey now.
    connection: Arc<Connection>,
    leaving: Leaving,
    watch: Option<FullScreenWatch>,
    hotkey: Option<Hotkey>,
    jobs: Jobs,
    /// Window that had the keyboard before the widget opened.
    previous: HWND,
    last_key_select: Option<i32>,
    /// A question is on the screen: no second one on top of it.
    asking: bool,
}

pub(super) use self::updates::Leaving;

thread_local! {
    /// Number of the message Explorer broadcasts when it (re)starts; known without the host.
    static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
    static HOST: RefCell<Option<Host>> = const { RefCell::new(None) };
}

/// Outcome of trying to use the host.
enum Access<R> {
    Done(R),
    /// In use further up the call stack (Windows delivered a message during a call).
    Busy,
    /// Not there yet, or already gone.
    Gone,
}

fn with_host<R>(f: impl FnOnce(&mut Host) -> R) -> Access<R> {
    let access = HOST.try_with(|cell| match cell.try_borrow_mut() {
        Ok(mut guard) => guard.as_mut().map_or(Access::Gone, |h| Access::Done(f(h))),
        Err(_) => Access::Busy,
    });
    // While the thread ends, a window that goes last may still get messages.
    access.unwrap_or(Access::Gone)
}

/// Changes the state, shows the result, then does what the change asked for. `false` when the
/// host was busy and nothing happened.
fn update(f: impl FnOnce(&mut ShellApp)) -> bool {
    let done = with_host(|host| {
        f(&mut host.app);
        host.render();
        (host.app.take_effects(), host.window, host.options)
    });
    match done {
        Access::Done((effects, window, options)) => {
            for effect in effects {
                perform(effect, window, options);
            }
            true
        }
        Access::Busy => false,
        Access::Gone => true,
    }
}

impl Host {
    fn render(&mut self) {
        self.follow_style();
        self.tray.show(self.app.tray_view());
        if !self.tray.is_added() {
            start_timer(self.window, TIMER_ADD_ICON, ADD_ICON_DELAY_MS);
        }
        match (self.app.settings_view(), &mut self.settings) {
            (Some(view), Some(window)) => window.show(view),
            (Some(view), None) => {
                self.settings = SettingsWindow::open(view);
                start_timer(self.window, TIMER_LOOK_AROUND, LOOK_AGAIN_DELAY_MS);
                if self.settings.is_none() {
                    self.app.settings_closed();
                }
            }
            (None, Some(_)) => {
                self.settings = None;
                start_timer(self.window, TIMER_TRIM, TRIM_DELAY_MS);
            }
            (None, None) => {}
        }
        if let Some(button) = &mut self.button {
            button.show(self.app.button_view());
        }
        self.render_sheets();
        self.render_widget();
        self.app.icon_shown(self.tray.is_added());
    }

    fn render_widget(&mut self) {
        match (self.app.widget_view(), &mut self.widget) {
            (Some(view), Some(window)) => window.show(view),
            (Some(view), None) => {
                self.remember_window_of_the_user();
                let button = self.button.as_ref().and_then(FloatingButton::area);
                self.widget = WidgetWindow::open(view, button);
                if self.widget.is_none() {
                    self.app.widget_used(WidgetInput::Collapse);
                }
            }
            (None, Some(window)) => {
                // SAFETY: no arguments.
                let in_front = unsafe { GetForegroundWindow() } == window.handle();
                self.widget = None;
                if in_front && !self.previous.is_null() {
                    // Collapsed with Esc or its button: back to where the user was typing. After
                    // a click elsewhere, that window already has the keyboard.
                    // SAFETY: plain value; a window that is gone only makes the call fail.
                    unsafe { SetForegroundWindow(self.previous) };
                }
                start_timer(self.window, TIMER_TRIM, TRIM_DELAY_MS);
            }
            (None, None) => {}
        }
    }
}

impl Host {
    /// Keeps the window the user works in: it gets the keyboard back when the widget
    /// collapses, after the user worked in other windows meanwhile.
    fn remember_window_of_the_user(&mut self) {
        if let Some(window) = window_of_the_user() {
            self.previous = window;
        }
    }

    /// Explorer forgot the icon and the registration for full-screen reports.
    fn explorer_restarted(&mut self) {
        self.tray.add_again();
        // A full-screen application may have left while nobody reported it.
        self.app.full_screen_changed(false);
        self.watch_full_screen();
    }

    fn watch_full_screen(&mut self) {
        self.watch = None;
        if self.options.interactive {
            self.watch = FullScreenWatch::start(self.window, WM_OKEY_TASKBAR);
        }
    }
}

/// The foreground window, unless it is one of OKey or the taskbar.
fn window_of_the_user() -> Option<HWND> {
    let mut pid = 0;
    // SAFETY: `pid` is valid for writes; the other calls take plain values.
    let (window, own) = unsafe {
        let window = GetForegroundWindow();
        GetWindowThreadProcessId(window, &mut pid);
        (window, pid == GetCurrentProcessId())
    };
    let is_application = surface_of(&class_name(window), own) == Surface::Application;
    (!window.is_null() && is_application).then_some(window)
}

fn start_timer(window: HWND, id: usize, delay_ms: u32) {
    // SAFETY: plain values; the timer is delivered as a message to `window`.
    unsafe { SetTimer(window, id, delay_ms, None) };
}

fn language() -> UiLanguage {
    match with_host(|h| h.app.language()) {
        Access::Done(language) => language,
        Access::Busy | Access::Gone => UiLanguage::default(),
    }
}

/// Runs without holding the host.
fn perform(effect: Effect, window: HWND, options: HostOptions) {
    match effect {
        Effect::Notify(message) => {
            let title = text(TextKey::AppName, language());
            with_host(|h| h.tray.notify(title, &message));
        }
        Effect::Ring(message) => {
            let title = text(TextKey::AppName, language());
            with_host(|h| h.tray.notify_quietly(title, &message));
            if options.interactive {
                // WHY not the sound of the notification: "do not disturb" silences it too.
                // SAFETY: plain value; the sound is the one the user chose in Windows.
                unsafe { MessageBeep(MB_ICONASTERISK) };
            }
        }
        Effect::CountdownTimer(Some(delay)) => start_timer(window, TIMER_COUNTDOWN, delay),
        Effect::CountdownTimer(None) => {
            // SAFETY: plain values; a timer that does not run only makes the call fail.
            unsafe { KillTimer(window, TIMER_COUNTDOWN) };
        }
        Effect::Ask(question, message) => {
            let asked = with_host(|h| {
                let already = std::mem::replace(&mut h.asking, true);
                // Above the window the question is about.
                let widget = h.widget.as_ref().map(WidgetWindow::handle);
                let settings = h.settings.as_ref().map(SettingsWindow::handle);
                let owner = match question {
                    Question::DeleteShortcut(_) => widget,
                    // The widget lies on top of everything else.
                    Question::LeaveTimer => widget.or(settings),
                    // About something in the settings window.
                    _ => settings,
                };
                // Leaving is never swallowed, also while another question waits.
                let asks = !already || question == Question::LeaveTimer;
                asks.then_some((owner.unwrap_or(window), already))
            });
            let Access::Done(Some((owner, already))) = asked else {
                return;
            };
            let yes = !options.interactive || message_box(owner, &message, Buttons::YesNo);
            with_host(|h| h.asking = already);
            update(|app| app.answered(question, yes));
        }
        Effect::StartSaveTimer => start_timer(window, TIMER_SAVE, SAVE_DELAY_MS),
        Effect::RaiseSettings => {
            if options.interactive {
                // WHY: raising sends messages to OKey's own windows; they only need the host
                // for what the user does, which arrives later.
                with_host(|h| {
                    if let Some(settings) = &h.settings {
                        settings.raise();
                    }
                });
            }
        }
        Effect::RaiseWidget => {
            if options.interactive {
                with_widget(|w| w.raise());
            }
        }
        Effect::ShowWidget => {
            if options.interactive {
                with_widget(|w| w.show_quietly());
            }
        }
        Effect::HoldHotkey(true) => {
            let held = with_host(|h| {
                if options.interactive && h.hotkey.is_none() {
                    h.hotkey = Hotkey::hold(window, HIDE_HOTKEY);
                }
                h.hotkey.is_some() || !options.interactive
            });
            if let Access::Done(held) = held {
                update(|app| app.hotkey_held(held));
            }
        }
        Effect::HoldHotkey(false) => {
            with_host(|h| h.hotkey = None);
        }
        Effect::CheckShortcuts(targets) => {
            with_host(|h| h.jobs.check(targets));
        }
        Effect::OpenShortcut(request) => {
            if options.interactive {
                with_host(|h| h.jobs.open(request));
            } else {
                #[cfg(test)]
                OPENED.with_borrow_mut(|o| o.push(request.id()));
                update(|app| app.shortcut_opened(request.id(), Ok(())));
            }
        }
        Effect::OpenHomePage => {
            if options.interactive {
                with_host(|h| h.jobs.open_home_page());
            } else {
                update(|app| app.home_page_opened(Ok(())));
            }
        }
        Effect::PickShortcuts => {
            if options.interactive {
                with_host(|h| h.jobs.pick_shortcuts());
            } else {
                update(|app| app.shortcuts_picked(Err(OpenFailure::Other)));
            }
        }
        Effect::OpenTextTools => {
            if options.interactive {
                with_host(|h| h.jobs.open_text_tools());
            }
        }
        Effect::RaiseConsent(_)
        | Effect::RaisePolicy
        | Effect::RaiseImport
        | Effect::RaiseRemoval
        | Effect::RaiseCrash(_)
        | Effect::ExportLog(_)
        | Effect::ExportCrash(_)
        | Effect::ExportMacros(_)
        | Effect::PickMacroFile => sheets::perform(effect, options.interactive),
        Effect::Fetch(_)
        | Effect::StopFetch
        | Effect::RaiseUpdate
        | Effect::UpdateTimer(..)
        | Effect::SayReady
        | Effect::ChangeOver
        | Effect::StartAgain => updates::perform(effect, window, options.interactive),
        Effect::Goodbye(message) => {
            crash_note::note_nothing_more();
            if options.interactive {
                message_box(window, &message, Buttons::Done);
            }
            perform(Effect::Quit, window, options);
        }
        Effect::Quit => {
            // SAFETY: window of this thread; destroyed once (a second call only fails).
            unsafe { DestroyWindow(window) };
        }
    }
}

/// The user did something in the settings window.
pub(super) fn settings_used(id: usize, code: u32) {
    let used = with_host(|h| h.settings.as_ref().and_then(|s| s.used(id, code)));
    let Access::Done(Some(used)) = used else {
        return;
    };
    update(|app| match used {
        Used::Page(index) => app.page_selected(index),
        Used::Field(id, input) => app.field_used(id, input),
        Used::Close => app.settings_closed(),
    });
}

/// The settings window lost (`false`) or got (`true`) the keyboard: remembers and restores
/// the field the user was in.
pub(super) fn settings_focus(gained: bool) {
    with_host(|h| {
        if let Some(settings) = &mut h.settings {
            if gained {
                settings.restore_focus();
            } else {
                settings.remember_focus();
            }
        }
    });
}

/// The settings window moved to a screen with another DPI.
pub(super) fn settings_dpi_changed() {
    with_host(|h| {
        if let Some(settings) = &mut h.settings {
            settings.dpi_changed();
        }
    });
}

/// The floating button was clicked.
pub(super) fn button_clicked() {
    update(ShellApp::button_clicked);
}

/// The floating button and the widget, as far as they are there.
pub(super) fn button_and_widget() -> [Option<HWND>; 2] {
    let windows = with_host(|h| {
        let button = h.button.as_ref().filter(|b| b.area().is_some());
        let widget = h.widget.as_ref().map(WidgetWindow::handle);
        [button.map(FloatingButton::handle), widget]
    });
    match windows {
        Access::Done(windows) => windows,
        Access::Busy | Access::Gone => [None; 2],
    }
}

/// The user moved the floating button, the widget or both to where they are now: the place of
/// the button is remembered.
pub(super) fn carried() {
    let area = || match with_host(|h| h.button.as_ref().and_then(FloatingButton::area)) {
        Access::Done(area) => area,
        Access::Busy | Access::Gone => None,
    };
    let Some(before) = area() else {
        // Switched off: the place of the widget alone is not remembered.
        return;
    };
    update(|app| app.button_moved((before.left, before.top), &screens()));
    if let Some(after) = area()
        && after.right - after.left != before.right - before.left
    {
        // On a screen with another scale both have another size.
        with_widget(|w| w.stand_beside(after));
    }
}

/// Runs `f` on the open widget; `None` when it is closed or the host is busy.
pub(super) fn with_widget<R>(f: impl FnOnce(&mut WidgetWindow) -> R) -> Option<R> {
    match with_host(|h| h.widget.as_mut().map(f)) {
        Access::Done(result) => result,
        Access::Busy | Access::Gone => None,
    }
}

/// Handles what the user did in the widget, in order.
pub(super) fn widget_inputs() {
    while let Some(input) = next_input() {
        update(|app| app.widget_used(input));
    }
}

/// Shows the menu of the selected shortcut. `asked` is the window that was right-clicked.
pub(super) fn widget_menu(window: HWND, asked: usize, lparam: LPARAM) {
    let interactive = matches!(with_host(|h| h.options.interactive), Access::Done(true));
    let Some(Some(menu)) = with_widget(|w| w.item_menu(asked as HWND)) else {
        return;
    };
    // From the keyboard Windows gives no position (-1): the menu opens on the shortcut.
    let position = usize::try_from(lparam).map_or(menu.place, point);
    let action = interactive
        .then(|| choose_action(window, position, &menu.entries))
        .flatten();
    if let Some(action) = action {
        with_widget(|w| w.item_action(menu.id, action));
    }
}

/// Items were dropped on the widget.
pub(super) fn dropped(items: Vec<RawItem>) {
    with_host(|h| h.jobs.look_at(items));
}

/// Takes in the results of finished jobs.
fn jobs_done() -> bool {
    loop {
        let done = match with_host(|h| h.jobs.next()) {
            Access::Done(Some(done)) => done,
            Access::Done(None) | Access::Gone => return true,
            Access::Busy => return false,
        };
        update(|app| match done {
            Done::Looked(items) => app.items_dropped(items),
            Done::Picked(result) => app.shortcuts_picked(result),
            Done::Checked(results) => app.shortcuts_checked(results),
            Done::Opened(id, result) => app.shortcut_opened(id, result),
            Done::HomePage(result) => app.home_page_opened(result),
            Done::TextTools(result) => app.text_tools_opened(result),
            Done::Exported(result) => app.log_exported(result),
            Done::CrashSaved(result) => app.crash_saved(result),
            Done::MacrosExported(result) => app.macros_exported(result),
            Done::MacroFile(result) => app.macro_file_read(result),
            Done::Fetched(fetched) => app.fetched(fetched),
            Done::PreviousSaid(stay) => app.watcher_said(stay),
        });
    }
}

fn show_tray_menu(window: HWND, position: (i32, i32)) {
    let Access::Done((entries, true)) = with_host(|h| (h.app.menu(), h.options.interactive)) else {
        return;
    };
    if let Some(command) = choose_from_menu(window, position, &entries) {
        update(|app| app.menu_command(command));
    }
}

/// `true` when this keyboard activation is not the echo of the previous one.
fn is_new_key_select() -> bool {
    // SAFETY: no arguments.
    let now = unsafe { GetMessageTime() };
    let fresh = with_host(|h| {
        let previous = h.last_key_select.replace(now);
        previous.is_none_or(|p| now.wrapping_sub(p) > KEY_REPEAT_MS)
    });
    matches!(fresh, Access::Done(true))
}

/// Position packed in a message parameter.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    reason = "two signed 16-bit coordinates, as documented"
)]
pub(super) fn point(packed: usize) -> (i32, i32) {
    (
        i32::from(packed as u16 as i16),
        i32::from((packed >> 16) as u16 as i16),
    )
}

fn on_timer(window: HWND, id: usize) -> bool {
    // SAFETY: plain values; every timer of this window fires once.
    unsafe { KillTimer(window, id) };
    match id {
        TIMER_SAVE => update(ShellApp::save_pending),
        TIMER_STARTED => update(|app| {
            app.started();
            app.arrange_hotkey();
        }),
        TIMER_COUNTDOWN => update(|app| app.timer_due(system::now())),
        // Drawing again tries to add the missing icon, and starts the timer again if needed.
        TIMER_ADD_ICON => update(|_| {}),
        TIMER_LOOK_AROUND => update(|app| app.processes_listed(system::process_names())),
        TIMER_TRIM => {
            system::trim_working_set();
            true
        }
        _ => updates::timer_of(id).is_none_or(|timer| update(|app| app.update_timer(timer))),
    }
}

/// Handles a message. `None`: not one of ours. `Some(false)`: ours, but the host was busy.
fn handle(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> Option<bool> {
    match message {
        WM_OKEY_INPUT => {
            // One of the events is a new foreground window.
            with_host(Host::remember_window_of_the_user);
            Some(update(ShellApp::input_events_arrived))
        }
        WM_OKEY_SHOW => Some(update(ShellApp::second_instance_started)),
        WM_HOTKEY => Some(update(ShellApp::hotkey_pressed)),
        WM_OKEY_TRAY => {
            #[allow(clippy::cast_sign_loss, reason = "low word: an event number")]
            let event = (lparam & 0xFFFF) as u32;
            match event {
                NIN_SELECT => Some(update(ShellApp::tray_clicked)),
                NIN_BALLOONUSERCLICK => Some(update(ShellApp::notification_clicked)),
                NIN_KEYSELECT => Some(!is_new_key_select() || update(ShellApp::tray_clicked)),
                WM_CONTEXTMENU => {
                    show_tray_menu(window, point(wparam));
                    Some(true)
                }
                _ => Some(true),
            }
        }
        WM_TIMER => Some(on_timer(window, wparam)),
        WM_OKEY_LOOK_CHANGED => {
            let theme = system::taskbar_theme();
            Some(update(|app| app.theme_changed(theme)))
        }
        WM_OKEY_DONE => Some(jobs_done()),
        WM_OKEY_TASKBAR => {
            let full_screen = lparam != 0;
            let about_that = u32::try_from(wparam) == Ok(ABN_FULLSCREENAPP);
            Some(!about_that || update(|app| app.full_screen_changed(full_screen)))
        }
        WM_OKEY_ADD_ICON => match with_host(Host::explorer_restarted) {
            Access::Busy => Some(false),
            Access::Done(()) | Access::Gone => Some(update(|_| {})),
        },
        // WHY: these can arrive while the host is busy and cannot be posted again themselves
        // (Windows only allows sending them), so a message of OKey stands in for them.
        WM_SETTINGCHANGE | WM_DPICHANGED | WM_DISPLAYCHANGE => {
            post(window, WM_OKEY_LOOK_CHANGED);
            Some(true)
        }
        WM_POWERBROADCAST => {
            let woke = u32::try_from(wparam) == Ok(PBT_APMRESUMEAUTOMATIC);
            // Timers do not count the time asleep.
            let wake = |app: &mut ShellApp| {
                app.woke_up();
                app.timer_due(system::now());
            };
            Some(!woke || update(wake))
        }
        WM_CLOSE => {
            perform(Effect::Quit, window, HostOptions::PRODUCT);
            Some(true)
        }
        _ if message != 0 && message == TASKBAR_CREATED.get() => {
            post(window, WM_OKEY_ADD_ICON);
            Some(true)
        }
        _ => None,
    }
}

fn post(window: HWND, message: u32) {
    // SAFETY: plain values.
    unsafe { PostMessageW(window, message, 0, 0) };
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_QUERYENDSESSION => {
            update(ShellApp::save_everything);
            return 1;
        }
        WM_ENDSESSION => {
            if wparam != 0 {
                // Windows may end the process as soon as this returns.
                with_host(updates::leave_in_order);
                update(ShellApp::shut_down);
                // SAFETY: window of this thread; without key handling there is nothing left to
                // run for.
                unsafe { DestroyWindow(window) };
            }
            return 0;
        }
        WM_DESTROY => {
            // While the window still exists: Explorer ignores requests of a window that is gone.
            with_host(|h| {
                h.tray.remove();
                h.watch = None;
                h.hotkey = None;
            });
            // SAFETY: plain value.
            unsafe { PostQuitMessage(0) };
            return 0;
        }
        _ => {}
    }
    match handle(window, message, wparam, lparam) {
        Some(true) => 0,
        Some(false) => {
            // SAFETY: plain values: these are messages of OKey, timers and requests to close;
            // none carries a pointer. Tried again once the current call is over.
            unsafe { PostMessageW(window, message, wparam, lparam) };
            0
        }
        // SAFETY: default handling with the arguments received.
        None => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}

/// Creates the hidden window. A top-level window, not a message-only one: only those are told
/// that Explorer restarted.
fn create_window(options: HostOptions, taskbar_created: u32) -> Option<HWND> {
    let class = wide(options.class);
    // SAFETY: complete structure and NUL-terminated texts that outlive the calls. The filter
    // lets Explorer and a second copy reach OKey when OKey runs as administrator: only these
    // two messages, and neither carries anything.
    let window = unsafe {
        RegisterClassExW(&WNDCLASSEXW {
            cbSize: u32::try_from(size_of::<WNDCLASSEXW>()).unwrap_or(0),
            lpfnWndProc: Some(window_proc),
            hInstance: GetModuleHandleW(null()),
            lpszClassName: class.as_ptr(),
            ..WNDCLASSEXW::default()
        });
        let window = CreateWindowExW(
            0,
            class.as_ptr(),
            class.as_ptr(),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        if !window.is_null() {
            for message in [taskbar_created, WM_OKEY_SHOW] {
                ChangeWindowMessageFilterEx(window, message, MSGFLT_ALLOW, null_mut());
            }
        }
        window
    };
    (!window.is_null()).then_some(window)
}

/// Creates the window and the state: from here on keys are handled and the tray icon shows.
fn start(options: HostOptions, make_app: impl FnOnce(Arc<dyn Waker>) -> ShellApp) -> Option<HWND> {
    // WHY: the first window of OKey that gets the keyboard would load the input method editor
    // of Windows, which keeps about 30 handles until OKey exits.
    // OKey types into its own windows through its hook, like anywhere else.
    // SAFETY: plain value; 0 is this thread, which has created no window yet.
    unsafe { ImmDisableIME(0) };
    let name = wide("TaskbarCreated");
    // SAFETY: NUL-terminated name that outlives the call.
    let taskbar_created = unsafe { RegisterWindowMessageW(name.as_ptr()) };
    TASKBAR_CREATED.set(taskbar_created);
    let window = create_window(options, taskbar_created)?;
    let app = make_app(Arc::new(PostWaker::new(window, WM_OKEY_INPUT)));
    HOST.with(|cell| {
        *cell.borrow_mut() = Some(Host {
            app,
            window,
            options,
            tray: Tray::new(window, WM_OKEY_TRAY, options.notify_icon),
            settings: None,
            button: FloatingButton::new(options.interactive),
            widget: None,
            consent: None,
            policy: None,
            import: None,
            removal: None,
            crash: None,
            update: None,
            connection: Arc::default(),
            leaving: Leaving::default(),
            watch: None,
            hotkey: None,
            jobs: Jobs::new(Arc::new(PostWaker::new(window, WM_OKEY_DONE))),
            previous: null_mut(),
            last_key_select: None,
            asking: false,
        });
    });
    with_host(Host::watch_full_screen);
    update(|_| {});
    start_timer(window, TIMER_STARTED, STARTED_DELAY_MS);
    start_timer(window, TIMER_LOOK_AROUND, LOOK_AROUND_DELAY_MS);
    Some(window)
}

/// Saves, stops handling keys, removes the icon and every window.
fn finish() -> Leaving {
    let host = HOST.with(|cell| cell.borrow_mut().take());
    let Some(mut host) = host else {
        return Leaving::default();
    };
    updates::leave_in_order(&mut host);
    host.app.shut_down();
    host.leaving
}

/// Lets the window a message belongs to handle its keys first.
fn translated(message: &MSG) -> bool {
    let settings = match with_host(|h| h.settings.as_ref().map(SettingsWindow::handle)) {
        Access::Done(window) => window,
        Access::Busy | Access::Gone => None,
    };
    // The host is not held while keys are handled: that may need it.
    let widget = with_widget(|w| w.keys());
    widget.is_some_and(|w| w.translate(message))
        || sheets::translated(message)
        || settings.is_some_and(|w| SettingsWindow::is_dialog_message(w, message))
}

fn message_loop() {
    let mut message = MSG::default();
    // SAFETY: `message` is valid for writes; standard loop of this thread.
    while unsafe { GetMessageW(&mut message, null_mut(), 0, 0) } > 0 {
        if translated(&message) {
            continue;
        }
        // SAFETY: standard dispatch of the message read above.
        unsafe {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

/// Runs until the user leaves, or the new version takes over.
pub(super) fn run_host(
    options: HostOptions,
    make_app: impl FnOnce(Arc<dyn Waker>) -> ShellApp,
) -> Leaving {
    if start(options, make_app).is_some() {
        message_loop();
    }
    finish()
}
