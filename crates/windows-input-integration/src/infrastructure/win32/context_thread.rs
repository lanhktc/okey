//! The context thread: listens to foreground/focus changes, computes `ForegroundContext`
//! (process name, privilege, full screen, field kind via a lazily created UI Automation
//! client), runs the watchdog and trims the working set when idle.

use std::ptr::null_mut;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentThreadId, SetProcessWorkingSetSize,
};
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, EVENT_OBJECT_FOCUS, EVENT_SYSTEM_FOREGROUND, GetMessageW, KillTimer, MSG,
    PM_REMOVE, PeekMessageW, SetTimer, TranslateMessage, WINEVENT_OUTOFCONTEXT,
    WINEVENT_SKIPOWNPROCESS, WM_TIMER,
};

use super::focus::focused_window;
use super::fullscreen::fullscreen_state;
use super::messages::{
    Mailbox, WM_OKEY_ARM, WM_OKEY_CLICK, WM_OKEY_CONTEXT_WAKE, WM_OKEY_FOCUS, ensure_queue, post,
};
use super::process::{app_id_of, own_integrity, privilege_of};
use super::uia::{Uia, UiaField};
use super::{Signals, tick};
use crate::application::{InputCommand, StartError};
use crate::domain::app_id::AppId;
use crate::domain::catalog::CompatProfileCatalog;
use crate::domain::channel::{Tick, hook_seems_dropped, watchdog_timer_needed};
use crate::domain::context::{
    FieldKind, FocusHint, FocusTarget, ForegroundContext, Privilege, ProcessKey,
};

/// Watchdog period while the user is active.
const WATCHDOG_PERIOD_MS: u32 = 5_000;
/// After the watchdog stops (10 s idle), trim the working set 20 s later (30 s idle).
const TRIM_DELAY_MS: u32 = 20_000;
/// Idle time before trimming.
const TRIM_IDLE_MS: u32 = 30_000;
/// Delay between releasing the mouse button and re-reading the context, so the application
/// has moved its caret.
const CLICK_SETTLE_MS: u32 = 30;

/// Commands for the context thread.
pub(crate) enum ContextCommand {
    /// New profile catalog (for the UI Automation flag).
    Catalog(Arc<CompatProfileCatalog>),
    /// Compute the context again although the focus did not move.
    Recheck,
    /// Stop the thread.
    Stop,
}

/// Facts cached for the last foreground window (process name and privilege).
struct ProcessFacts {
    pid: u32,
    window: usize,
    app: Option<AppId>,
    privilege: Privilege,
}

struct ContextState {
    input: Option<Mailbox<InputCommand>>,
    signals: Arc<Signals>,
    catalog: Arc<CompatProfileCatalog>,
    commands: Receiver<ContextCommand>,
    own_integrity: Option<u32>,
    uia: Uia,
    last_privilege: Privilege,
    process_cache: Option<ProcessFacts>,
    watchdog_timer: usize,
    trim_timer: usize,
    click_timer: usize,
}

/// Starts the context thread; returns its thread id.
#[allow(
    clippy::disallowed_types,
    reason = "infrastructure::win32 owns the worker threads"
)]
pub(crate) fn spawn(
    input: Option<Mailbox<InputCommand>>,
    catalog: Arc<CompatProfileCatalog>,
    signals: Arc<Signals>,
    commands: Receiver<ContextCommand>,
) -> Result<(u32, JoinHandle<()>), StartError> {
    let (ready_tx, ready_rx) = mpsc::channel();
    let handle = std::thread::Builder::new()
        .name("okey-context".into())
        .spawn(move || run(input, catalog, signals, commands, &ready_tx))
        .map_err(|_| StartError::ThreadUnavailable)?;
    ready_rx
        .recv()
        .map(|tid| (tid, handle))
        .map_err(|_| StartError::ThreadUnavailable)
}

fn run(
    input: Option<Mailbox<InputCommand>>,
    catalog: Arc<CompatProfileCatalog>,
    signals: Arc<Signals>,
    commands: Receiver<ContextCommand>,
    ready: &Sender<u32>,
) {
    ensure_queue();
    let mut state = ContextState {
        input,
        signals,
        catalog,
        commands,
        own_integrity: own_integrity(),
        uia: Uia::default(),
        last_privilege: Privilege::Unknown,
        process_cache: None,
        watchdog_timer: 0,
        trim_timer: 0,
        click_timer: 0,
    };
    let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
    let hook = |event| {
        // SAFETY: out-of-context hook; the callback runs on this thread's message loop.
        unsafe { SetWinEventHook(event, event, null_mut(), Some(win_event_proc), 0, 0, flags) }
    };
    let hooks: [HWINEVENTHOOK; 2] = [hook(EVENT_SYSTEM_FOREGROUND), hook(EVENT_OBJECT_FOCUS)];
    // SAFETY: no arguments.
    let _sent = ready.send(unsafe { GetCurrentThreadId() });
    state.compute();
    message_loop(&mut state);
    for hook in hooks {
        if !hook.is_null() {
            // SAFETY: installed above by this thread, removed once.
            unsafe { UnhookWinEvent(hook) };
        }
    }
    state.kill(TimerKind::Watchdog);
    state.kill(TimerKind::Trim);
    state.kill(TimerKind::Click);
}

fn message_loop(state: &mut ContextState) {
    let mut msg = MSG::default();
    loop {
        // SAFETY: `msg` is valid for writes; standard message loop of this thread.
        let r = unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) };
        if r == -1 {
            break;
        }
        // WHY: WM_QUIT (r == 0) from another process is ignored; only `Stop` ends the thread.
        match msg.message {
            WM_OKEY_FOCUS => {
                let mut extra = MSG::default();
                // SAFETY: coalesces queued focus notifications (no payload).
                while unsafe {
                    PeekMessageW(
                        &mut extra,
                        null_mut(),
                        WM_OKEY_FOCUS,
                        WM_OKEY_FOCUS,
                        PM_REMOVE,
                    )
                } != 0
                {}
                state.compute();
                state.check_watchdog();
            }
            WM_OKEY_CLICK => state.after_click(),
            WM_OKEY_ARM | WM_OKEY_CONTEXT_WAKE => {}
            WM_TIMER => state.on_timer(msg.wParam),
            _ if r != 0 => {
                // SAFETY: standard dispatch of a message read above.
                unsafe {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            _ => {}
        }
        // WHY: a UI Automation call can run a COM modal loop that swallows thread messages;
        // queued commands and a pending arm request are therefore re-checked after every message.
        if !state.drain_commands() {
            break;
        }
        state.ensure_armed();
    }
}

/// WinEvent callback: defers the work to the message loop (no re-entrancy with UIA).
unsafe extern "system" fn win_event_proc(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _hwnd: HWND,
    _object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    // SAFETY: no arguments.
    let me = unsafe { GetCurrentThreadId() };
    post(me, WM_OKEY_FOCUS);
}

fn last_input() -> Option<Tick> {
    let mut info = LASTINPUTINFO {
        cbSize: u32::try_from(size_of::<LASTINPUTINFO>()).ok()?,
        dwTime: 0,
    };
    // SAFETY: `info` is valid for writes and `cbSize` is set.
    (unsafe { GetLastInputInfo(&mut info) } != 0).then_some(Tick(info.dwTime))
}

/// Kind of a field the window itself tells about; `None` when UI Automation has to be asked.
fn field_known_by_window(hint: FocusHint) -> Option<FieldKind> {
    match hint {
        FocusHint::Win32Edit { password: true } | FocusHint::SignInDialog => {
            Some(FieldKind::Password)
        }
        FocusHint::Win32Edit { password: false } => Some(FieldKind::Normal),
        _ => None,
    }
}

/// What is known about the focused field: kind, UI Automation class, caret at the end.
fn field_facts(
    hint: FocusHint,
    answer: Option<UiaField>,
) -> (FieldKind, Option<Box<str>>, Option<bool>) {
    if let Some(kind) = field_known_by_window(hint) {
        return (kind, None, None);
    }
    match answer {
        Some(f) if f.is_password => (
            FieldKind::Password,
            Some(f.class_name.into()),
            f.caret_at_end,
        ),
        Some(f) => (FieldKind::Normal, Some(f.class_name.into()), f.caret_at_end),
        None => (FieldKind::Unknown, None, None),
    }
}

impl ContextState {
    /// Applies queued commands; `false` when asked to stop.
    fn drain_commands(&mut self) -> bool {
        while let Ok(command) = self.commands.try_recv() {
            match command {
                ContextCommand::Catalog(catalog) => self.catalog = catalog,
                ContextCommand::Recheck => self.compute(),
                ContextCommand::Stop => return false,
            }
        }
        true
    }

    fn send_to_input(&self, command: InputCommand) {
        if let Some(input) = &self.input {
            input.send(command);
        }
    }

    fn process_facts(&mut self, pid: u32, window: usize) -> (Option<AppId>, Privilege) {
        // WHY: keyed by process id and top-level window, so a reused process id is re-read.
        if let Some(f) = &self.process_cache
            && f.pid == pid
            && f.window == window
        {
            return (f.app.clone(), f.privilege);
        }
        let app = app_id_of(pid);
        let privilege = privilege_of(pid, self.own_integrity);
        self.process_cache = Some(ProcessFacts {
            pid,
            window,
            app: app.clone(),
            privilege,
        });
        (app, privilege)
    }

    fn compute(&mut self) {
        // Read first: whatever is found out below is about this field or a later one.
        let field_epoch = self.signals.field_epoch.load(Ordering::Acquire);
        let Some(focused) = focused_window() else {
            // Secure desktop / lock screen: nothing to type into; never flag the hook as dropped.
            self.last_privilege = Privilege::Unknown;
            return;
        };
        let (foreground, focus, pid) = (focused.foreground, focused.focus, focused.pid);
        let (app, privilege) = self.process_facts(pid, foreground as usize);
        let surface = focused.surface();
        let fullscreen = fullscreen_state(foreground);
        let hint = focused.hint();
        let catalog = Arc::clone(&self.catalog);
        let profile = catalog.resolve(app.as_ref());
        let ask = privilege != Privilege::Higher
            && (profile.flags.needs_uia || hint.is_asked_about(profile.flags.plain_fields));
        let is_address_bar =
            |class: &str| profile.flags.autocomplete_prone && profile.is_address_bar_class(class);
        let answer = field_known_by_window(hint).map_or_else(
            || {
                let owners = [pid, focused.field_pid];
                ask.then(|| self.uia.focused_field(owners, is_address_bar))
                    .flatten()
            },
            |_| None,
        );
        let (field, focused_class, caret_at_end) = field_facts(hint, answer);
        self.last_privilege = privilege;
        let context = ForegroundContext {
            target: FocusTarget(focus as usize as u64),
            process: ProcessKey(pid),
            app,
            fullscreen,
            privilege,
            field,
            focused_class,
            caret_at_end,
            field_epoch,
            surface,
        };
        self.send_to_input(InputCommand::Context(Box::new(context)));
    }

    fn check_watchdog(&self) {
        let Some(system) = last_input() else { return };
        let hook = Tick(self.signals.last_hook_tick.load(Ordering::Relaxed));
        if hook_seems_dropped(system, hook, self.last_privilege) {
            self.send_to_input(InputCommand::ChannelSuspected);
        }
    }

    /// Starts the watchdog timer when the hooks asked for it and it is not running.
    fn ensure_armed(&mut self) {
        if self.watchdog_timer == 0 && self.signals.watchdog_armed.load(Ordering::Relaxed) {
            self.arm();
        }
    }

    fn arm(&mut self) {
        self.kill(TimerKind::Trim);
        if self.watchdog_timer == 0 {
            // SAFETY: thread timer (no window), delivered as WM_TIMER to this thread.
            self.watchdog_timer = unsafe { SetTimer(null_mut(), 0, WATCHDOG_PERIOD_MS, None) };
            if self.watchdog_timer == 0 {
                // No timer available: let the next hook call ask again.
                self.signals.watchdog_armed.store(false, Ordering::Relaxed);
            }
        }
    }

    /// The mouse button was released: re-read the context once the application settled.
    fn after_click(&mut self) {
        self.kill(TimerKind::Click);
        // SAFETY: thread timer (no window), delivered as WM_TIMER to this thread.
        self.click_timer = unsafe { SetTimer(null_mut(), 0, CLICK_SETTLE_MS, None) };
        if self.click_timer == 0 {
            self.compute();
        }
    }

    fn kill(&mut self, which: TimerKind) {
        let slot = match which {
            TimerKind::Watchdog => &mut self.watchdog_timer,
            TimerKind::Trim => &mut self.trim_timer,
            TimerKind::Click => &mut self.click_timer,
        };
        if *slot != 0 {
            // SAFETY: thread timer created by this thread.
            unsafe { KillTimer(null_mut(), *slot) };
            *slot = 0;
        }
    }

    fn on_timer(&mut self, id: usize) {
        if id != 0 && id == self.click_timer {
            self.kill(TimerKind::Click);
            self.compute();
            return;
        }
        let Some(input) = last_input() else { return };
        let now = Tick(tick());
        if id != 0 && id == self.watchdog_timer {
            self.check_watchdog();
            if !watchdog_timer_needed(now, input) {
                self.kill(TimerKind::Watchdog);
                self.signals.watchdog_armed.store(false, Ordering::Relaxed);
                // SAFETY: thread timer (no window).
                self.trim_timer = unsafe { SetTimer(null_mut(), 0, TRIM_DELAY_MS, None) };
            }
        } else if id != 0 && id == self.trim_timer {
            self.kill(TimerKind::Trim);
            if now.0.wrapping_sub(input.0) >= TRIM_IDLE_MS {
                // SAFETY: (SIZE_T)-1 for both bounds asks Windows to trim this process's working set.
                unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) };
            }
        }
    }
}

#[derive(Clone, Copy)]
enum TimerKind {
    Watchdog,
    Trim,
    Click,
}

#[cfg(test)]
mod tests {
    use windows_sys::Win32::UI::WindowsAndMessaging::WM_QUIT;

    use super::*;
    use crate::domain::catalog::CompatProfileCatalogFactory;
    use crate::infrastructure::product_profiles::builtin_profiles;

    fn catalog() -> Arc<CompatProfileCatalog> {
        Arc::new(
            CompatProfileCatalogFactory::build(&builtin_profiles(), vec![])
                .unwrap()
                .0,
        )
    }

    #[test]
    fn starts_computes_ignores_a_foreign_quit_and_stops_on_its_own_command() {
        let signals = Arc::new(Signals::new());
        let (input_tx, input_rx) = mpsc::channel();
        // Input thread id 0: the wake-up cannot be delivered, but the command is queued.
        let input = Mailbox::new(input_tx, 0, 0);
        let (tx, rx) = mpsc::channel();
        let (tid, join) = spawn(Some(input), catalog(), Arc::clone(&signals), rx).unwrap();
        let context = Mailbox::new(tx, tid, WM_OKEY_CONTEXT_WAKE);
        assert!(post(tid, WM_OKEY_FOCUS));
        assert!(post(tid, WM_OKEY_ARM));
        assert!(
            post(tid, WM_QUIT),
            "a foreign WM_QUIT does not stop the thread"
        );
        assert!(context.send(ContextCommand::Catalog(catalog())));
        assert!(context.send(ContextCommand::Recheck));
        assert!(context.send(ContextCommand::Stop));
        join.join().unwrap();
        // The first context was computed at start (when a window has focus on this desktop).
        let _maybe_context = input_rx.try_recv();
    }

    #[test]
    fn the_window_decides_first_then_ui_automation_and_silence_is_unknown() {
        let answer = |is_password| {
            Some(UiaField {
                is_password,
                class_name: "x".into(),
                caret_at_end: Some(true),
            })
        };
        let facts = |hint, answer| field_facts(hint, answer).0;
        let edit = |password| FocusHint::Win32Edit { password };
        assert_eq!(facts(edit(true), None), FieldKind::Password);
        assert_eq!(facts(edit(false), answer(true)), FieldKind::Normal);
        assert_eq!(
            facts(FocusHint::SignInDialog, answer(false)),
            FieldKind::Password
        );
        let web = FocusHint::ChromiumContent;
        assert_eq!(facts(web, None), FieldKind::Unknown);
        assert_eq!(facts(web, answer(false)), FieldKind::Normal);
        let (kind, class, caret) = field_facts(web, answer(true));
        assert_eq!(kind, FieldKind::Password);
        assert_eq!((class.as_deref(), caret), (Some("x"), Some(true)));
    }

    #[test]
    fn timers_and_watchdog_rules_run_on_the_state() {
        let (_tx, rx) = mpsc::channel();
        let mut state = ContextState {
            input: None,
            signals: Arc::new(Signals::new()),
            catalog: catalog(),
            commands: rx,
            own_integrity: own_integrity(),
            uia: Uia::default(),
            last_privilege: Privilege::Same,
            process_cache: None,
            watchdog_timer: 0,
            trim_timer: 0,
            click_timer: 0,
        };
        ensure_queue();
        state.signals.watchdog_armed.store(true, Ordering::Relaxed);
        state.ensure_armed();
        assert_ne!(state.watchdog_timer, 0);
        state.arm();
        state.check_watchdog();
        let watchdog = state.watchdog_timer;
        state.on_timer(watchdog);
        state.after_click();
        assert_ne!(state.click_timer, 0);
        let click = state.click_timer;
        state.on_timer(click);
        assert_eq!(state.click_timer, 0, "one-shot");
        state.trim_timer = 7;
        state.on_timer(7);
        state.on_timer(0);
        state.kill(TimerKind::Watchdog);
        state.kill(TimerKind::Trim);
        assert_eq!((state.watchdog_timer, state.trim_timer), (0, 0));
        let me = std::process::id();
        let first = state.process_facts(me, 1);
        assert_eq!(state.process_facts(me, 1), first, "cached");
        let _reread = state.process_facts(me, 2);
        state.compute();
        assert!(state.drain_commands());
        assert!(last_input().is_some());
    }
}
