//! Benchmarks for the resource budget of the logical design §9 (tracking, not a gate).
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test support: a broken expectation must abort the test"
)]

use std::hint::black_box;
use std::sync::Arc;

use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use typing_engine::{
    FieldContext, InputSignal, KeyInput, MacroTable, MacroTableFactory, RawMacroEntry,
    TableVersion, TypingOptions, TypingSessionFactory,
};

fn signals(text: &str) -> Vec<InputSignal> {
    text.chars()
        .filter_map(|c| KeyInput::new(c).map(InputSignal::Char))
        .collect()
}

/// Per-key processing time of a Telex sentence (budget: median ≤ 20 µs, p99 ≤ 100 µs).
fn keystroke(c: &mut Criterion) {
    let keys = signals("nguwowif vieetj nam tieengs vieetj khoong dduowcj quaa ");
    let mut group = c.benchmark_group("keystroke");
    // WHY: report time per key so it compares with the per-key budget.
    group.throughput(Throughput::Elements(
        u64::try_from(keys.len()).unwrap_or(u64::MAX),
    ));
    group.bench_function("telex_sentence", |b| {
        let mut session =
            TypingSessionFactory::create(TypingOptions::default(), Arc::new(MacroTable::empty()))
                .expect("default options are valid");
        b.iter(|| {
            for signal in &keys {
                black_box(session.process(*signal, FieldContext::Normal));
            }
        });
    });
    group.finish();
}

/// Word boundary with a 5,000-entry macro table (budget: p99 ≤ 200 µs).
fn macro_boundary(c: &mut Criterion) {
    let entries: Vec<RawMacroEntry> = (0..5_000)
        .map(|i| RawMacroEntry::new(format!("k{i}"), format!("nội dung {i}")))
        .collect();
    let (table, _) = MacroTableFactory::build(&entries, TableVersion(0));
    let options = TypingOptions {
        macros: true,
        ..TypingOptions::default()
    };
    let keys = signals("k4999 ");
    c.bench_function("macro_boundary_5000", |b| {
        let mut session =
            TypingSessionFactory::create(options, Arc::new(table.clone())).expect("valid options");
        b.iter(|| {
            for signal in &keys {
                black_box(session.process(*signal, FieldContext::Normal));
            }
        });
    });
}

criterion_group!(benches, keystroke, macro_boundary);
criterion_main!(benches);
