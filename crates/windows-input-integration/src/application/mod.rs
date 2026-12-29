//! Application layer: ports, the per-key pipeline, commands, the factory and the service API
//! for desktop-shell. Pure logic, testable with fake adapters on every OS.

pub mod commands;
pub mod errors;
pub mod factory;
pub mod pipeline;
pub mod ports;
pub mod service;

pub use commands::InputCommand;
pub use errors::{OptionsRejected, ServiceError, ServiceStopped, StartError};
pub use factory::{InputCoordinatorFactory, StartConfig};
pub use pipeline::{Flow, HookVerdict, InputPipeline};
pub use ports::{ChannelSink, Clock, EventSink, HookControl, InputBackend, Waker};
pub use service::{InputRuntime, InputService};
