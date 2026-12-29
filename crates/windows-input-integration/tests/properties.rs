//! Property tests of the coordinator (not tied to a story): every key has exactly one
//! outcome, OKey's own keys never reach the engine, arbitrary sequences never panic.

mod common;

use common::*;
use proptest::prelude::*;
use typing_engine::InputMode;
use windows_input_integration::application::{HookVerdict, InputCommand};
use windows_input_integration::domain::keystroke::{
    KeyKind, KeyStroke, ModifierKey, Modifiers, NavKey,
};

#[derive(Debug, Clone)]
enum Op {
    Key(char, bool),
    Own(char),
    Nav(u8),
    Mod(u8, bool),
    Ctrl(char),
    Click,
    Focus(u8),
    Wait(u32),
    Tray(bool),
    Fail(u8),
}

fn op() -> impl Strategy<Value = Op> {
    let printable = prop::sample::select(
        "abcdefghijklmnopqrstuvwxyz0123456789 .,AEOUWDS[]"
            .chars()
            .collect::<Vec<_>>(),
    );
    prop_oneof![
        6 => (printable.clone(), any::<bool>()).prop_map(|(c, d)| Op::Key(c, d)),
        1 => printable.clone().prop_map(Op::Own),
        1 => (0u8..6).prop_map(Op::Nav),
        1 => (0u8..3, any::<bool>()).prop_map(|(m, d)| Op::Mod(m, d)),
        1 => printable.prop_map(Op::Ctrl),
        1 => Just(Op::Click),
        1 => (0u8..6).prop_map(Op::Focus),
        1 => (0u32..400_000).prop_map(Op::Wait),
        1 => any::<bool>().prop_map(Op::Tray),
        1 => (0u8..3).prop_map(Op::Fail),
    ]
}

fn field_for(i: u8) -> Field {
    match i {
        0 => notepad(),
        1 => chrome_address_bar(),
        2 => chrome_page(),
        3 => game(),
        4 => elevated_app(),
        _ => zalo(),
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn moi_phim_co_dung_mot_ket_cuc_va_phim_cua_okey_khong_vao_bo_go(ops in prop::collection::vec(op(), 1..120)) {
        let mut h = Harness::new();
        h.enter(&notepad());
        for o in ops {
            let plans_before = h.plans.borrow().len();
            match o {
                Op::Key(c, down) => {
                    let stroke = if down { KeyStroke::down(kind_of(c)) } else { KeyStroke::up(kind_of(c)) };
                    let verdict = h.key(stroke);
                    let delivered = h.plans.borrow().len() - plans_before;
                    prop_assert!(delivered <= 1, "at most one delivery per key");
                    if verdict == HookVerdict::Pass {
                        // Passed keys are never also replaced, unless the delivery sent nothing.
                        prop_assert!(delivered == 0 || h.backend_mode.get() == BackendMode::SendsNothing);
                    } else {
                        prop_assert!(down, "key-up events are only swallowed for a key chord");
                        prop_assert_eq!(delivered, 1, "a swallowed key was replaced by exactly one plan");
                    }
                }
                Op::Own(c) => {
                    let before = h.pipeline.coordinator().composing_len();
                    let verdict = h.key(KeyStroke::down(kind_of(c)).injected());
                    prop_assert_eq!(verdict, HookVerdict::Pass);
                    prop_assert_eq!(h.plans.borrow().len(), plans_before);
                    prop_assert_eq!(h.pipeline.coordinator().composing_len(), before);
                }
                Op::Nav(n) => {
                    let key = [NavKey::Left, NavKey::Right, NavKey::Home, NavKey::End, NavKey::Delete, NavKey::Up][usize::from(n)];
                    prop_assert_eq!(h.nav(key), HookVerdict::Pass);
                }
                Op::Mod(m, down) => {
                    let key = [ModifierKey::Ctrl, ModifierKey::Shift, ModifierKey::Alt][usize::from(m)];
                    let stroke = KeyStroke { kind: KeyKind::Modifier(key), ..if down { KeyStroke::down(KeyKind::Other) } else { KeyStroke::up(KeyKind::Other) } };
                    prop_assert_eq!(h.key(stroke), HookVerdict::Pass);
                }
                Op::Ctrl(c) => {
                    prop_assert_eq!(h.key(chord_key(c, Modifiers { ctrl: true, ..Modifiers::NONE })), HookVerdict::Pass);
                }
                Op::Click => h.click(),
                Op::Focus(i) => {
                    let f = field_for(i);
                    if i % 2 == 0 { h.enter(&f) } else { h.enter_without_context(&f) }
                }
                Op::Wait(us) => h.wait(u64::from(us)),
                Op::Tray(v) => h.command(InputCommand::SetMode(if v { InputMode::Vietnamese } else { InputMode::English })),
                Op::Fail(m) => h.backend_mode.set([BackendMode::Works, BackendMode::SendsNothing, BackendMode::SendsPart][usize::from(m)]),
            }
        }
    }
}
