//! `InputService` — the API desktop-shell uses (logical design §6). Validates synchronously,
//! then hands immutable commands to the input thread; never blocks on it.

use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use typing_engine::{InputMode, MacroTable};

use super::commands::InputCommand;
use super::errors::{ServiceError, ServiceStopped};
use super::factory::InputCoordinatorFactory;
use crate::domain::app_id::AppId;
use crate::domain::catalog::{CompatProfileCatalogFactory, RejectedProfile};
use crate::domain::chord::Shortcut;
use crate::domain::events::InputEvent;
use crate::domain::options::InputOptions;
use crate::domain::profile::CompatProfile;

/// Transport to the worker threads (Win32 threads in the product, a fake in tests).
pub trait InputRuntime {
    /// Queues a command for the input thread (and the context thread when relevant).
    ///
    /// # Errors
    ///
    /// Returns [`ServiceStopped`] when the threads are gone.
    fn send(&mut self, command: InputCommand) -> Result<(), ServiceStopped>;

    /// Stops the threads, removes the hooks and wipes buffers. Idempotent.
    fn shutdown(&mut self);
}

/// Handle owned by desktop-shell.
pub struct InputService {
    runtime: Box<dyn InputRuntime>,
    events: Receiver<InputEvent>,
    builtin: Vec<CompatProfile>,
    utility_shortcuts: Vec<Shortcut>,
}

impl InputService {
    /// Wraps a running runtime.
    pub fn new(
        runtime: Box<dyn InputRuntime>,
        events: Receiver<InputEvent>,
        builtin: Vec<CompatProfile>,
        utility_shortcuts: Vec<Shortcut>,
    ) -> Self {
        Self {
            runtime,
            events,
            builtin,
            utility_shortcuts,
        }
    }

    /// Applies new options; refused options change nothing.
    ///
    /// # Errors
    ///
    /// [`ServiceError::Rejected`] when invalid, [`ServiceError::Stopped`] after `stop`.
    pub fn set_options(&mut self, options: InputOptions) -> Result<(), ServiceError> {
        InputCoordinatorFactory::validate_options(&options, &self.utility_shortcuts)?;
        Ok(self
            .runtime
            .send(InputCommand::SetOptions(Box::new(options)))?)
    }

    /// Updates the utility shortcuts the toggle chord must not collide with.
    pub fn set_utility_shortcuts(&mut self, shortcuts: Vec<Shortcut>) {
        self.utility_shortcuts = shortcuts;
    }

    /// Mode chosen from the tray icon.
    ///
    /// # Errors
    ///
    /// [`ServiceError::Stopped`] after `stop`.
    pub fn set_mode(&mut self, mode: InputMode) -> Result<(), ServiceError> {
        Ok(self.runtime.send(InputCommand::SetMode(mode))?)
    }

    /// New macro table snapshot.
    ///
    /// # Errors
    ///
    /// [`ServiceError::Stopped`] after `stop`.
    pub fn replace_macros(&mut self, table: Arc<MacroTable>) -> Result<(), ServiceError> {
        Ok(self.runtime.send(InputCommand::ReplaceMacros(table))?)
    }

    /// New user profile exceptions; returns those that were refused (to show the user).
    ///
    /// # Errors
    ///
    /// [`ServiceError::Stopped`] after `stop`; [`ServiceError::Catalog`] on a product defect.
    pub fn set_user_profiles(
        &mut self,
        profiles: Vec<CompatProfile>,
    ) -> Result<Vec<RejectedProfile>, ServiceError> {
        let (catalog, rejected) = CompatProfileCatalogFactory::build(&self.builtin, profiles)?;
        self.runtime
            .send(InputCommand::SetCatalog(Arc::new(catalog)))?;
        Ok(rejected)
    }

    /// New per-application memory (after the user removed entries).
    ///
    /// # Errors
    ///
    /// [`ServiceError::Stopped`] after `stop`.
    pub fn replace_mode_memory(
        &mut self,
        snapshot: Vec<(AppId, InputMode)>,
    ) -> Result<(), ServiceError> {
        Ok(self
            .runtime
            .send(InputCommand::ReplaceModeMemory(snapshot))?)
    }

    /// The user pressed "Try again" after `ChannelFailed`.
    ///
    /// # Errors
    ///
    /// [`ServiceError::Stopped`] after `stop`.
    pub fn retry_channel(&mut self) -> Result<(), ServiceError> {
        Ok(self.runtime.send(InputCommand::RetryChannel)?)
    }

    /// Something about the foreground window may have changed without a focus change: it went
    /// full screen or left it. The context is computed again; nothing the caller says about
    /// the window is trusted.
    ///
    /// # Errors
    ///
    /// [`ServiceError::Stopped`] after `stop`.
    pub fn recheck_context(&mut self) -> Result<(), ServiceError> {
        Ok(self.runtime.send(InputCommand::RecheckContext)?)
    }

    /// Next queued event, without waiting.
    pub fn try_next_event(&self) -> Option<InputEvent> {
        self.events.try_recv().ok()
    }

    /// Next event, waiting at most `timeout` (blocks without waking the CPU in between). For a
    /// host without its own message loop; desktop-shell uses the `Waker` instead.
    pub fn wait_event(&self, timeout: Duration) -> Option<InputEvent> {
        self.events.recv_timeout(timeout).ok()
    }

    /// Stops the integration: hooks removed, threads joined, buffers wiped.
    pub fn stop(mut self) {
        self.runtime.shutdown();
    }
}

impl Drop for InputService {
    fn drop(&mut self) {
        self.runtime.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::mpsc;

    use super::*;
    use crate::domain::profile::DeliveryStrategy;
    use crate::infrastructure::product_profiles::builtin_profiles;

    #[derive(Default)]
    struct Log {
        sent: Vec<String>,
        shutdowns: usize,
        stopped: bool,
    }

    struct FakeRuntime(Rc<RefCell<Log>>);

    impl InputRuntime for FakeRuntime {
        fn send(&mut self, command: InputCommand) -> Result<(), ServiceStopped> {
            let mut log = self.0.borrow_mut();
            if log.stopped {
                return Err(ServiceStopped);
            }
            log.sent.push(
                format!("{command:?}")
                    .split('(')
                    .next()
                    .unwrap_or("")
                    .to_owned(),
            );
            Ok(())
        }
        fn shutdown(&mut self) {
            let mut log = self.0.borrow_mut();
            log.stopped = true;
            log.shutdowns += 1;
        }
    }

    fn service() -> (InputService, Rc<RefCell<Log>>, mpsc::Sender<InputEvent>) {
        let log = Rc::new(RefCell::new(Log::default()));
        let (tx, rx) = mpsc::channel();
        (
            InputService::new(
                Box::new(FakeRuntime(log.clone())),
                rx,
                builtin_profiles(),
                vec![],
            ),
            log,
            tx,
        )
    }

    #[test]
    fn every_call_becomes_one_command_and_events_are_received() {
        let (mut s, log, tx) = service();
        s.set_mode(InputMode::English).unwrap();
        s.replace_macros(Arc::new(MacroTable::empty())).unwrap();
        let app = AppId::from_image_path("x.exe").unwrap();
        let rejected = s
            .set_user_profiles(vec![
                CompatProfile::user("ok", vec![app.clone()], DeliveryStrategy::PassOnly),
                CompatProfile::user("bad", vec![app.clone()], DeliveryStrategy::Clipboard),
            ])
            .unwrap();
        assert_eq!(rejected.len(), 1);
        s.replace_mode_memory(vec![(app, InputMode::English)])
            .unwrap();
        s.retry_channel().unwrap();
        s.recheck_context().unwrap();
        s.set_utility_shortcuts(vec![]);
        s.set_options(InputOptions::default()).unwrap();
        assert_eq!(
            log.borrow().sent,
            [
                "SetMode",
                "ReplaceMacros",
                "SetCatalog",
                "ReplaceModeMemory",
                "RetryChannel",
                "RecheckContext",
                "SetOptions"
            ]
        );
        assert_eq!(s.try_next_event(), None);
        tx.send(InputEvent::TargetSupported).unwrap();
        assert_eq!(s.try_next_event(), Some(InputEvent::TargetSupported));
        assert_eq!(
            s.wait_event(std::time::Duration::from_millis(1)),
            None,
            "times out"
        );
        tx.send(InputEvent::ChannelDropped).unwrap();
        assert_eq!(
            s.wait_event(std::time::Duration::from_secs(1)),
            Some(InputEvent::ChannelDropped)
        );
        s.stop();
        assert_eq!(
            log.borrow().shutdowns,
            2,
            "stop, then drop (idempotent in the runtime)"
        );
    }

    #[test]
    fn calls_after_stop_report_stopped_and_drop_shuts_down() {
        let (mut s, log, _tx) = service();
        log.borrow_mut().stopped = true;
        assert_eq!(
            s.set_mode(InputMode::English),
            Err(ServiceError::Stopped(ServiceStopped))
        );
        assert!(matches!(s.retry_channel(), Err(ServiceError::Stopped(_))));
        assert!(!ServiceError::Stopped(ServiceStopped).to_string().is_empty());
        drop(s);
        assert_eq!(log.borrow().shutdowns, 1);
    }

    #[test]
    fn a_product_defect_in_builtin_profiles_is_reported() {
        let log = Rc::new(RefCell::new(Log::default()));
        let (_tx, rx) = mpsc::channel();
        let mut s = InputService::new(Box::new(FakeRuntime(log)), rx, vec![], vec![]);
        assert!(matches!(
            s.set_user_profiles(vec![]),
            Err(ServiceError::Catalog(_))
        ));
    }
}
