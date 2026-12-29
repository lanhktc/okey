//! Domain layer: value objects, entities, aggregates and domain services of the input
//! integration. Pure logic: no OS call, no clock, no I/O.

pub mod app_id;
pub mod budget;
pub mod catalog;
pub mod channel;
pub mod chord;
pub mod context;
pub mod coordinator;
pub mod delivery;
pub mod events;
pub mod keystroke;
pub mod memory;
pub mod mode;
pub mod options;
pub mod profile;
pub mod support;
