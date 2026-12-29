//! Feature-Test (engine part): typed content never outlives the word and never shows in
//! events or `Debug` output (canary).
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test support: a broken expectation must abort the test"
)]

mod common;
use std::sync::{Arc, Mutex};

use common::{Field, signals, telex};
use typing_engine::{TypingEvent, TypingObserver, TypingOptions};

const CANARY: &str = "qzxkwj";

struct Recorder(Arc<Mutex<Vec<TypingEvent>>>);

impl TypingObserver for Recorder {
    fn on_event(&mut self, event: TypingEvent) {
        self.0.lock().expect("recorder lock").push(event);
    }
}

#[test]
fn chuỗi_gõ_canary_không_xuất_hiện_trong_sự_kiện_và_kết_quả_debug() {
    let events = Arc::new(Mutex::new(Vec::new()));
    let options = TypingOptions {
        macros: true,
        auto_capitalize: true,
        ..telex()
    };
    let mut field = Field::with_macros(options, &[(CANARY, CANARY)]);
    field
        .session
        .set_observer(Box::new(Recorder(events.clone())));
    let mut printed = String::new();
    for signal in signals(&format!("{CANARY} {CANARY}s. tieengs {CANARY}<BS>")) {
        printed.push_str(&format!("{signal:?}"));
        let decision = field.send(signal);
        printed.push_str(&format!("{decision:?} {:?}", field.session));
    }
    printed.push_str(&format!("{:?}", events.lock().expect("recorder lock")));
    assert!(!events.lock().expect("recorder lock").is_empty());
    for needle in [CANARY, "qzx", "tiếng", "tieengs"] {
        assert!(
            !printed.contains(needle),
            "debug/event output leaks `{needle}`"
        );
    }
}

#[test]
fn kết_thúc_từ_hoặc_đặt_lại_thì_phiên_không_còn_giữ_phím_của_từ_trước() {
    let mut field = Field::new(telex());
    field.type_keys("tieengs");
    assert_eq!(field.session.composing_len(), 5);
    field.type_keys(" ");
    assert_eq!(field.session.composing_len(), 0);
    field.type_keys("vieetj<RESET>");
    assert_eq!(field.session.composing_len(), 0);
}
