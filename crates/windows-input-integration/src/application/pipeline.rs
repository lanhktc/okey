//! InputPipeline: the per-key path run inside the hook callback, and the handling of
//! commands and channel recovery on the input thread.

use super::commands::InputCommand;
use super::ports::{Clock, EventSink, HookControl, InputBackend};
use crate::domain::budget::{Micros, ProcessingBudget};
use crate::domain::channel::{ChannelState, InputChannel};
use crate::domain::context::FocusSnapshot;
use crate::domain::coordinator::{InputCoordinator, KeyOutcome};
use crate::domain::delivery::DeliveryOutcome;
use crate::domain::events::InputEvent;
use crate::domain::keystroke::KeyStroke;

/// What the hook callback returns to Windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HookVerdict {
    /// Call the next hook: the application receives the key.
    Pass,
    /// Swallow the original key.
    Swallow,
}

/// Whether the input thread keeps running after a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Flow {
    /// Keep running.
    Continue,
    /// Stop the input thread.
    Stop,
}

/// Everything the input thread owns.
pub struct InputPipeline<B, C, S> {
    coordinator: InputCoordinator,
    backend: B,
    clock: C,
    sink: S,
    budget: ProcessingBudget,
    channel: InputChannel,
}

impl<B: InputBackend, C: Clock, S: EventSink> InputPipeline<B, C, S> {
    /// A pipeline whose hooks were just attached.
    pub fn new(coordinator: InputCoordinator, backend: B, clock: C, sink: S) -> Self {
        let mut channel = InputChannel::default();
        channel.attached(clock.now());
        let mut pipeline = Self {
            coordinator,
            backend,
            clock,
            sink,
            budget: ProcessingBudget::PRODUCT,
            channel,
        };
        pipeline.coordinator.set_channel_state(ChannelState::Active);
        pipeline.flush();
        pipeline
    }

    /// The coordinator (read-only).
    pub fn coordinator(&self) -> &InputCoordinator {
        &self.coordinator
    }

    /// State of the key channel.
    pub fn channel_state(&self) -> ChannelState {
        self.channel.state()
    }

    /// When the next re-attach attempt is due, if recovering.
    pub fn next_channel_attempt(&self) -> Option<Micros> {
        self.channel.next_attempt_at()
    }

    /// One key event, with what the input thread read about the focus. Every branch that is
    /// not a successful delivery ends in `Pass`.
    pub fn handle_key(&mut self, key: KeyStroke, focus: Option<FocusSnapshot>) -> HookVerdict {
        if key.injected_by_okey || self.channel.state() != ChannelState::Active {
            return HookVerdict::Pass;
        }
        let start = self.clock.now();
        if let Some(focus) = focus {
            self.coordinator.on_focus(focus, start);
        }
        let verdict = match self.coordinator.on_key(key, start) {
            KeyOutcome::PassThrough => HookVerdict::Pass,
            KeyOutcome::Consumed => HookVerdict::Swallow,
            KeyOutcome::ConsumedWithMask => {
                self.backend.mask_modifier();
                HookVerdict::Swallow
            }
            KeyOutcome::Deliver(plan) => {
                if self.budget.exceeded(start, self.clock.now()) {
                    self.coordinator.on_budget_exceeded();
                    HookVerdict::Pass
                } else {
                    match self.backend.deliver(&plan) {
                        DeliveryOutcome::Delivered => HookVerdict::Swallow,
                        DeliveryOutcome::NotSent => {
                            self.coordinator.on_delivery_failed(plan.strategy());
                            HookVerdict::Pass
                        }
                        DeliveryOutcome::Partial => {
                            self.coordinator.on_delivery_failed(plan.strategy());
                            HookVerdict::Swallow
                        }
                    }
                }
            }
        };
        self.flush();
        verdict
    }

    /// A mouse button was pressed.
    pub fn handle_mouse_click(&mut self) {
        if self.channel.state() == ChannelState::Active {
            let now = self.clock.now();
            self.coordinator.on_mouse_click(now);
            self.flush();
        }
    }

    /// Applies one command between two keys. `focus` is what the input thread reads now; it
    /// lets a context computed for an earlier window be recognised as stale.
    pub fn apply(
        &mut self,
        command: InputCommand,
        hooks: &mut dyn HookControl,
        focus: Option<FocusSnapshot>,
    ) -> Flow {
        let now = self.clock.now();
        let flow = match command {
            InputCommand::SetOptions(options) => {
                self.coordinator.set_options(*options);
                Flow::Continue
            }
            InputCommand::SetMode(mode) => {
                self.coordinator.set_mode_from_tray(mode);
                Flow::Continue
            }
            InputCommand::ReplaceMacros(table) => {
                self.coordinator.replace_macros(table);
                Flow::Continue
            }
            InputCommand::SetCatalog(catalog) => {
                self.coordinator.set_catalog(catalog);
                Flow::Continue
            }
            InputCommand::ReplaceModeMemory(snapshot) => {
                self.coordinator.replace_mode_memory(snapshot);
                Flow::Continue
            }
            InputCommand::Context(context) => {
                self.coordinator.on_context(*context, now, focus);
                Flow::Continue
            }
            // Served by the context thread, which answers with a `Context`.
            InputCommand::RecheckContext => Flow::Continue,
            InputCommand::ChannelSuspected => {
                let events = self.channel.suspected_dropped(now);
                self.emit_all(events);
                self.run_due_attempts(hooks);
                Flow::Continue
            }
            InputCommand::RetryChannel => {
                self.channel.retry_requested(now);
                self.run_due_attempts(hooks);
                Flow::Continue
            }
            InputCommand::Stop => {
                self.channel.detached();
                Flow::Stop
            }
        };
        self.coordinator.set_channel_state(self.channel.state());
        self.flush();
        flow
    }

    /// Runs a re-attach attempt if one is due (called from the recovery timer).
    pub fn channel_tick(&mut self, hooks: &mut dyn HookControl) {
        self.run_due_attempts(hooks);
        self.flush();
    }

    fn run_due_attempts(&mut self, hooks: &mut dyn HookControl) {
        while self.channel.attempt_due(self.clock.now()) {
            let ok = hooks.reattach();
            let events = self.channel.attempt_finished(ok, self.clock.now());
            self.emit_all(events);
            self.coordinator.set_channel_state(self.channel.state());
        }
    }

    fn emit_all(&mut self, events: Vec<InputEvent>) {
        for e in events {
            self.sink.emit(e);
        }
    }

    fn flush(&mut self) {
        let events = self.coordinator.take_events();
        self.emit_all(events);
    }
}
