//! The input thread: owns the pipeline (coordinator + typing session), the low-level hooks
//! and the hook callbacks.
//!
//! The callbacks only translate the key, read the focus cheaply, run the pipeline and call
//! `SendInput`. Anything unexpected (re-entrancy, missing state) passes the key through.

use std::cell::RefCell;
use std::ptr::null_mut;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;

use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::Threading::{
    GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_CAPITAL;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT, KillTimer,
    MSG, SetTimer, SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx, WH_KEYBOARD_LL,
    WH_MOUSE_LL, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_RBUTTONDOWN,
    WM_SYSKEYDOWN, WM_TIMER, WM_XBUTTONDOWN,
};

use super::Signals;
use super::clock::QpcClock;
use super::focus::FocusReader;
use super::keymap::{KeyboardState, initial_caps_lock, read_modifiers, translate};
use super::messages::{WM_OKEY_WAKE, ensure_queue};
use super::send::{OWN_MARKER, SendInputBackend};
use crate::application::{
    ChannelSink, Clock, Flow, HookControl, HookVerdict, InputCommand, InputPipeline, StartError,
};
use crate::domain::coordinator::InputCoordinator;

type Pipeline = InputPipeline<SendInputBackend, QpcClock, ChannelSink>;

/// The two low-level hooks.
struct Hooks {
    keyboard: HHOOK,
    mouse: HHOOK,
}

impl Hooks {
    fn install() -> Option<Self> {
        // SAFETY: hook procedures live for the whole program; installed on this thread, which
        // runs the message loop Windows needs to call them.
        let keyboard =
            unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), null_mut(), 0) };
        if keyboard.is_null() {
            return None;
        }
        // SAFETY: as above.
        let mouse = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), null_mut(), 0) };
        if mouse.is_null() {
            // SAFETY: `keyboard` was installed just above and is removed once.
            unsafe { UnhookWindowsHookEx(keyboard) };
            return None;
        }
        Some(Self { keyboard, mouse })
    }

    fn remove(&mut self) {
        for hook in [&mut self.keyboard, &mut self.mouse] {
            if !hook.is_null() {
                // SAFETY: the hook was installed by this thread and is removed once.
                unsafe { UnhookWindowsHookEx(*hook) };
                *hook = null_mut();
            }
        }
    }
}

impl HookControl for Hooks {
    fn reattach(&mut self) -> bool {
        self.remove();
        match Self::install() {
            Some(fresh) => {
                *self = fresh;
                true
            }
            None => false,
        }
    }
}

impl Drop for Hooks {
    fn drop(&mut self) {
        self.remove();
    }
}

/// Caps Lock as seen by the hook: the hook thread never reads keyboard messages, so its own
/// key state can be stale — the toggle is tracked from the key events themselves.
#[derive(Debug, Clone, Copy)]
struct CapsLock {
    on: bool,
    key_down: bool,
}

impl CapsLock {
    fn observe(&mut self, vk: u32, down: bool) {
        if vk != u32::from(VK_CAPITAL) {
            return;
        }
        if down && !self.key_down {
            self.on = !self.on;
        }
        self.key_down = down;
    }
}

/// Everything the input thread owns.
struct State {
    pipeline: Pipeline,
    hooks: Hooks,
    focus: FocusReader,
    signals: Arc<Signals>,
    clock: QpcClock,
    caps: CapsLock,
    commands: Receiver<InputCommand>,
    timer: usize,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// Runs `f` on the thread state; `None` when it is missing or already borrowed (re-entrancy).
fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    STATE.with(|cell| {
        let mut guard = cell.try_borrow_mut().ok()?;
        guard.as_mut().map(f)
    })
}

/// Starts the input thread; returns its thread id once the hooks are attached.
#[allow(
    clippy::disallowed_types,
    reason = "infrastructure::win32 owns the worker threads"
)]
pub(crate) fn spawn(
    coordinator: InputCoordinator,
    sink: ChannelSink,
    signals: Arc<Signals>,
    commands: Receiver<InputCommand>,
) -> Result<(u32, JoinHandle<()>), StartError> {
    let (ready_tx, ready_rx) = mpsc::channel();
    let handle = std::thread::Builder::new()
        .name("okey-input".into())
        .spawn(move || run(coordinator, sink, signals, commands, &ready_tx))
        .map_err(|_| StartError::ThreadUnavailable)?;
    match ready_rx.recv() {
        Ok(Ok(thread_id)) => Ok((thread_id, handle)),
        Ok(Err(e)) => {
            let _joined = handle.join();
            Err(e)
        }
        Err(_) => {
            let _joined = handle.join();
            Err(StartError::ThreadUnavailable)
        }
    }
}

fn run(
    coordinator: InputCoordinator,
    sink: ChannelSink,
    signals: Arc<Signals>,
    commands: Receiver<InputCommand>,
    ready: &Sender<Result<u32, StartError>>,
) {
    // SAFETY: pseudo-handle of the current thread; raising its priority within the normal class.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL) };
    ensure_queue();
    let Some(hooks) = Hooks::install() else {
        let _sent = ready.send(Err(StartError::HookUnavailable));
        return;
    };
    let clock = QpcClock::new();
    let pipeline = InputPipeline::new(coordinator, SendInputBackend, clock, sink);
    let caps = CapsLock {
        on: initial_caps_lock(),
        key_down: false,
    };
    STATE.with(|cell| {
        *cell.borrow_mut() = Some(State {
            pipeline,
            hooks,
            focus: FocusReader::default(),
            signals,
            clock,
            caps,
            commands,
            timer: 0,
        });
    });
    // SAFETY: no arguments.
    let _sent = ready.send(Ok(unsafe { GetCurrentThreadId() }));
    message_loop();
    // Unhooks and wipes the typing buffers (TypingSession zeroizes on drop); queued commands
    // are dropped with the receiver.
    STATE.with(|cell| drop(cell.borrow_mut().take()));
}

fn message_loop() {
    let mut msg = MSG::default();
    loop {
        // SAFETY: `msg` is valid for writes; standard message loop of this thread.
        let r = unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) };
        if r == -1 {
            break;
        }
        // WHY: r == 0 is WM_QUIT, which any process could post; OKey stops only through its
        // own `Stop` command, so it is ignored like any other foreign message.
        match msg.message {
            WM_TIMER => {
                let id = msg.wParam;
                with_state(|st| {
                    if id != 0 && id == st.timer {
                        let State {
                            pipeline, hooks, ..
                        } = st;
                        pipeline.channel_tick(hooks);
                        schedule_recovery(st);
                    }
                });
            }
            WM_OKEY_WAKE => {}
            _ if r != 0 => {
                // SAFETY: standard dispatch of a message read above.
                unsafe {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            _ => {}
        }
        if with_state(drain_commands) == Some(Flow::Stop) {
            break;
        }
    }
}

/// Applies every queued command (after any message: a lost wake-up is caught up here).
fn drain_commands(st: &mut State) -> Flow {
    while let Ok(command) = st.commands.try_recv() {
        let focus = st.focus.read();
        let State {
            pipeline, hooks, ..
        } = st;
        let flow = pipeline.apply(command, hooks, focus);
        schedule_recovery(st);
        if flow == Flow::Stop {
            return Flow::Stop;
        }
    }
    Flow::Continue
}

/// Arms a one-shot thread timer for the next re-attach attempt, if any.
fn schedule_recovery(st: &mut State) {
    if st.timer != 0 {
        // SAFETY: thread timer created by this thread.
        unsafe { KillTimer(null_mut(), st.timer) };
        st.timer = 0;
    }
    if let Some(at) = st.pipeline.next_channel_attempt() {
        let delay_ms = at.saturating_since(st.clock.now()).0 / 1_000;
        let delay = u32::try_from(delay_ms).unwrap_or(u32::MAX).max(1);
        // SAFETY: thread timer (no window), delivered as WM_TIMER to this thread.
        st.timer = unsafe { SetTimer(null_mut(), 0, delay, None) };
    }
}

fn handle_keyboard(wparam: WPARAM, info: &KBDLLHOOKSTRUCT) -> HookVerdict {
    with_state(|st| {
        st.signals.note_hook_call();
        if info.dwExtraInfo == OWN_MARKER {
            return HookVerdict::Pass;
        }
        let message = u32::try_from(wparam).unwrap_or(0);
        let down = message == WM_KEYDOWN || message == WM_SYSKEYDOWN;
        st.caps.observe(info.vkCode, down);
        let state = KeyboardState {
            modifiers: read_modifiers(),
            caps_lock: st.caps.on,
        };
        let stroke = translate(info.vkCode, down, false, state);
        let focus = st.focus.read();
        let verdict = st.pipeline.handle_key(stroke, focus);
        st.signals
            .publish_epoch(st.pipeline.coordinator().field_epoch());
        verdict
    })
    .unwrap_or(HookVerdict::Pass)
}

/// Low-level keyboard hook procedure.
unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == i32::try_from(HC_ACTION).unwrap_or(0) && lparam != 0 {
        // SAFETY: for WH_KEYBOARD_LL with HC_ACTION, lParam points to a KBDLLHOOKSTRUCT valid
        // for the duration of the call.
        let info = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
        if handle_keyboard(wparam, info) == HookVerdict::Swallow {
            return 1;
        }
    }
    // SAFETY: forwards the unchanged arguments to the next hook.
    unsafe { CallNextHookEx(null_mut(), code, wparam, lparam) }
}

/// Low-level mouse hook procedure: every event proves the channel alive; a button press
/// drops the composing word.
unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == i32::try_from(HC_ACTION).unwrap_or(0) {
        let message = u32::try_from(wparam).unwrap_or(0);
        let press = matches!(
            message,
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN
        );
        with_state(|st| {
            st.signals.note_hook_call();
            if press {
                st.pipeline.handle_mouse_click();
                st.signals
                    .publish_epoch(st.pipeline.coordinator().field_epoch());
            } else if message == WM_LBUTTONUP {
                st.signals.request_click_refresh();
            }
        });
    }
    // SAFETY: forwards the unchanged arguments to the next hook.
    unsafe { CallNextHookEx(null_mut(), code, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caps_lock_toggles_once_per_press_and_ignores_other_keys() {
        let mut c = CapsLock {
            on: false,
            key_down: false,
        };
        let caps = u32::from(VK_CAPITAL);
        c.observe(caps, true);
        c.observe(caps, true);
        assert!(c.on, "auto-repeat does not toggle again");
        c.observe(caps, false);
        c.observe(0x41, true);
        assert!(c.on);
        c.observe(caps, true);
        c.observe(caps, false);
        assert!(!c.on);
    }
}
