//! Connects the shell to the input integration: starting it, sending options, being woken.

use std::sync::Arc;

use typing_engine::{InputMode, MacroTable};
use windows_input_integration::application::{
    InputService, ServiceError, StartConfig, StartError, Waker,
};
use windows_input_integration::domain::catalog::RejectedProfile;
use windows_input_integration::domain::chord::ToggleChord;
use windows_input_integration::domain::events::InputEvent;
use windows_input_integration::domain::options::InputOptions;
use windows_input_integration::infrastructure::win32::layout_toggle_conflict;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::application::ports::{InputControl, InputStarter, ModeMemory};

/// Starts the input integration (`windows_input_integration::infrastructure::win32::start` in
/// the product).
pub type StartInput = fn(
    StartConfig,
    Option<Arc<dyn Waker>>,
) -> Result<(InputService, Vec<RejectedProfile>), StartError>;

/// Wakes the UI thread: posts a message that carries nothing and returns at once.
pub(super) struct PostWaker {
    window: usize,
    message: u32,
}

impl PostWaker {
    pub(super) fn new(window: HWND, message: u32) -> Self {
        Self {
            window: window as usize,
            message,
        }
    }
}

impl Waker for PostWaker {
    fn wake(&self) {
        // SAFETY: plain values; a window that is gone only makes the call fail.
        unsafe { PostMessageW(self.window as HWND, self.message, 0, 0) };
    }
}

pub(super) struct Win32InputStarter {
    start: StartInput,
    waker: Arc<dyn Waker>,
}

impl Win32InputStarter {
    pub(super) fn new(start: StartInput, waker: Arc<dyn Waker>) -> Self {
        Self { start, waker }
    }
}

struct Running(InputService);

impl InputStarter for Win32InputStarter {
    fn start(&mut self, config: StartConfig) -> Result<Box<dyn InputControl>, StartError> {
        // The shell passes no user profile, so none can be refused.
        let (service, _none) = (self.start)(config, Some(Arc::clone(&self.waker)))?;
        Ok(Box::new(Running(service)))
    }

    fn collides_with_layout_switch(&self, chord: ToggleChord) -> bool {
        layout_toggle_conflict(chord)
    }
}

impl InputControl for Running {
    fn set_options(&mut self, options: InputOptions) -> Result<(), ServiceError> {
        self.0.set_options(options)
    }

    fn set_mode(&mut self, mode: InputMode) -> Result<(), ServiceError> {
        self.0.set_mode(mode)
    }

    fn replace_mode_memory(&mut self, memory: ModeMemory) -> Result<(), ServiceError> {
        self.0.replace_mode_memory(memory)
    }

    fn replace_macros(&mut self, table: Arc<MacroTable>) -> Result<(), ServiceError> {
        self.0.replace_macros(table)
    }

    fn retry_channel(&mut self) -> Result<(), ServiceError> {
        self.0.retry_channel()
    }

    fn recheck_context(&mut self) -> Result<(), ServiceError> {
        self.0.recheck_context()
    }

    fn next_event(&mut self) -> Option<InputEvent> {
        self.0.try_next_event()
    }

    fn stop(self: Box<Self>) {
        self.0.stop();
    }
}
