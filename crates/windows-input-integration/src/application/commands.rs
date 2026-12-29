//! Commands applied by the input thread between two keys.

use std::sync::Arc;

use typing_engine::{InputMode, MacroTable};

use crate::domain::app_id::AppId;
use crate::domain::catalog::CompatProfileCatalog;
use crate::domain::context::ForegroundContext;
use crate::domain::options::InputOptions;

/// A message to the input thread. Every payload is immutable.
#[derive(Debug, Clone)]
pub enum InputCommand {
    /// New options (validated by `InputService`).
    SetOptions(Box<InputOptions>),
    /// Mode chosen from the tray icon.
    SetMode(InputMode),
    /// New macro table snapshot.
    ReplaceMacros(Arc<MacroTable>),
    /// New profile catalog (user exceptions changed).
    SetCatalog(Arc<CompatProfileCatalog>),
    /// New per-application memory from desktop-shell.
    ReplaceModeMemory(Vec<(AppId, InputMode)>),
    /// The user asked to re-attach the key channel.
    RetryChannel,
    /// Look at the foreground window again (served by the context thread; carries nothing).
    RecheckContext,
    /// Context computed by the context thread.
    Context(Box<ForegroundContext>),
    /// The watchdog suspects the hooks were dropped.
    ChannelSuspected,
    /// Stop the input thread.
    Stop,
}
