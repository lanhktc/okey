//! Per-key processing time of the coordination core, measured like its acceptance: 10,000 keys with 5,000 macros. Tracking, not a
//! gate. Covers translation → coordinator → typing-engine → delivery plan; `SendInput` itself
//! is replaced by a no-op backend (it is measured end-to-end by hand).
//!
//! Run: `cargo bench -p windows-input-integration --bench keystroke_latency`
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::disallowed_types,
    clippy::disallowed_methods,
    clippy::disallowed_macros,
    clippy::indexing_slicing,
    reason = "benchmark: reads a real clock and prints its summary"
)]

use std::hint::black_box;
use std::sync::Arc;
use std::time::Instant;

use typing_engine::{KeyInput, MacroTableFactory, RawMacroEntry, TableVersion, TypingOptions};
use windows_input_integration::application::{
    Clock, EventSink, InputBackend, InputCoordinatorFactory, InputPipeline, StartConfig,
};
use windows_input_integration::domain::budget::Micros;
use windows_input_integration::domain::context::{
    FocusHint, FocusSnapshot, FocusTarget, ProcessKey, Surface,
};
use windows_input_integration::domain::delivery::{DeliveryOutcome, DeliveryPlan};
use windows_input_integration::domain::events::InputEvent;
use windows_input_integration::domain::keystroke::{KeyKind, KeyStroke};
use windows_input_integration::domain::options::InputOptions;
use windows_input_integration::infrastructure::product_profiles::builtin_profiles;

struct NoopBackend;
impl InputBackend for NoopBackend {
    fn deliver(&mut self, plan: &DeliveryPlan) -> DeliveryOutcome {
        black_box(plan.delete());
        DeliveryOutcome::Delivered
    }
    fn mask_modifier(&mut self) {}
}

struct RealClock(Instant);
impl Clock for RealClock {
    fn now(&self) -> Micros {
        Micros(u64::try_from(self.0.elapsed().as_micros()).unwrap_or(u64::MAX))
    }
}

struct DropSink;
impl EventSink for DropSink {
    fn emit(&mut self, event: InputEvent) {
        black_box(event);
    }
}

fn kind(c: char) -> KeyKind {
    match c {
        ' ' => KeyKind::Boundary(' '),
        _ => KeyKind::Char(KeyInput::new(c).expect("printable")),
    }
}

fn main() {
    let entries: Vec<RawMacroEntry> = (0..5_000)
        .map(|i| RawMacroEntry::new(format!("k{i}"), format!("nội dung gõ tắt {i}")))
        .collect();
    let (table, _) = MacroTableFactory::build(&entries, TableVersion(0));
    let options = InputOptions {
        typing: TypingOptions {
            macros: true,
            ..TypingOptions::default()
        },
        ..InputOptions::default()
    };
    let config = StartConfig {
        options,
        macros: Arc::new(table),
        ..StartConfig::default()
    };
    let (coordinator, _) = InputCoordinatorFactory::create(config, &builtin_profiles()).unwrap();
    let mut pipeline = InputPipeline::new(
        coordinator,
        NoopBackend,
        RealClock(Instant::now()),
        DropSink,
    );
    let focus = FocusSnapshot {
        target: FocusTarget(1),
        process: ProcessKey(1),
        hint: FocusHint::Win32Edit { password: false },
        surface: Surface::Application,
    };

    let text = "tieengs vieejt laf ngoon nguwx cuar nguwowfi vieejt nam k4999 tuwf bao ddowfi nay vaanx ddepj nhuw thowf k123 ";
    let keys: Vec<char> = text.chars().cycle().take(10_000).collect();
    // Warm-up (caches, allocator).
    for c in keys.iter().take(1_000) {
        black_box(pipeline.handle_key(KeyStroke::down(kind(*c)), Some(focus)));
    }
    let mut samples: Vec<u128> = Vec::with_capacity(keys.len());
    for c in &keys {
        let start = Instant::now();
        black_box(pipeline.handle_key(KeyStroke::down(kind(*c)), Some(focus)));
        black_box(pipeline.handle_key(KeyStroke::up(kind(*c)), Some(focus)));
        samples.push(start.elapsed().as_nanos());
    }
    samples.sort_unstable();
    let pick = |q: f64| samples[((samples.len() as f64 - 1.0) * q).round() as usize];
    println!(
        "{{\"keys\":{},\"macros\":5000,\"p50_us\":{:.2},\"p99_us\":{:.2},\"p999_us\":{:.2},\"max_us\":{:.2}}}",
        samples.len(),
        pick(0.5) as f64 / 1000.0,
        pick(0.99) as f64 / 1000.0,
        pick(0.999) as f64 / 1000.0,
        *samples.last().unwrap() as f64 / 1000.0
    );
}
