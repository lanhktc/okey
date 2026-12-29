//! `SendInput` adapter: one batch per delivery plan.

use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE, SendInput, VIRTUAL_KEY, VK_BACK, VK_DELETE, VK_RETURN, VK_SPACE, VK_TAB,
};

use crate::application::InputBackend;
use crate::domain::delivery::{BoundaryKey, DeliveryOutcome, DeliveryPlan};
use crate::domain::profile::DeliveryStrategy;

/// Marker in `dwExtraInfo` of every event OKey sends; the hook skips such events. Test harness keys carry other markers and are processed.
pub const OWN_MARKER: usize = 0x564B_4559; // "OKEY"

/// Upper bound on events in one batch (defensive: engine words and macros are far shorter).
const MAX_EVENTS: usize = 16_384;

fn key(vk: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: OWN_MARKER,
            },
        },
    }
}

fn tap(out: &mut Vec<INPUT>, vk: VIRTUAL_KEY) {
    out.push(key(vk, 0, 0));
    out.push(key(vk, 0, KEYEVENTF_KEYUP));
}

/// The events applying `plan`, in order; `None` when the plan is absurdly large.
pub fn build_batch(plan: &DeliveryPlan) -> Option<Vec<INPUT>> {
    let insert_units = plan.text_chars().map(char::len_utf16).sum::<usize>();
    // +2: the Delete of the address-bar strategy and the trailing boundary key.
    let total = plan
        .delete()
        .checked_add(insert_units)?
        .checked_add(2)?
        .checked_mul(2)?;
    if total > MAX_EVENTS {
        return None;
    }
    let mut out = Vec::with_capacity(total);
    if plan.strategy() == DeliveryStrategy::ClearSuggestionThenReplace {
        tap(&mut out, VK_DELETE);
    }
    (0..plan.delete()).for_each(|_| tap(&mut out, VK_BACK));
    for_each_utf16_unit(plan.text_chars(), |unit| {
        out.push(key(0, unit, KEYEVENTF_UNICODE));
        out.push(key(0, unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
    });
    // WHY: Enter/Tab/Space are pressed as real keys so applications act on them (send a
    // message, submit a form, move the focus) instead of receiving a typed character.
    match plan.trailing_key() {
        Some(BoundaryKey::Space) => tap(&mut out, VK_SPACE),
        Some(BoundaryKey::Enter) => tap(&mut out, VK_RETURN),
        Some(BoundaryKey::Tab) => tap(&mut out, VK_TAB),
        None => {}
    }
    Some(out)
}

/// Unassigned virtual key used as a neutral "mask" press (same as Windows' own menu mask).
const VK_MASK: VIRTUAL_KEY = 0xE8;

/// Calls `f` with every UTF-16 unit of `chars` (surrogate pairs for characters outside the BMP).
fn for_each_utf16_unit(chars: impl Iterator<Item = char>, mut f: impl FnMut(u16)) {
    let mut units = [0_u16; 2];
    for c in chars {
        c.encode_utf16(&mut units).iter().for_each(|u| f(*u));
    }
    for u in &mut units {
        // SAFETY: `u` is a valid, exclusive reference; volatile so the wipe is not elided.
        unsafe { std::ptr::write_volatile(u, 0) };
    }
}

/// The UTF-16 units `build_batch` sends for `text` (inspection by tests).
#[doc(hidden)]
pub fn utf16_units(text: &str) -> Vec<u16> {
    let mut out = Vec::new();
    for_each_utf16_unit(text.chars(), |u| out.push(u));
    out
}

/// Keyboard fields of an `INPUT` (inspection by tests). No `Debug`: `scan` may hold a typed
/// character.
#[doc(hidden)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct KeyboardFields {
    /// Virtual key.
    pub vk: u16,
    /// Scan code / UTF-16 unit.
    pub scan: u16,
    /// `KEYEVENTF_*` flags.
    pub flags: u32,
    /// `dwExtraInfo` marker.
    pub extra_info: usize,
}

/// Reads the keyboard member of a keyboard `INPUT`; `None` for other input types.
#[doc(hidden)]
pub fn keyboard_fields(input: &INPUT) -> Option<KeyboardFields> {
    if input.r#type != INPUT_KEYBOARD {
        return None;
    }
    // SAFETY: the type tag says the active union member is `ki`.
    let ki = unsafe { input.Anonymous.ki };
    Some(KeyboardFields {
        vk: ki.wVk,
        scan: ki.wScan,
        flags: ki.dwFlags,
        extra_info: ki.dwExtraInfo,
    })
}

/// Overwrites the batch so typed characters do not linger in freed memory.
fn wipe(batch: &mut [INPUT]) {
    let blank = key(0, 0, 0);
    for slot in batch.iter_mut() {
        // SAFETY: `slot` is a valid, aligned, exclusive reference; volatile so the write is kept.
        unsafe { std::ptr::write_volatile(slot, blank) };
    }
}

/// Sends delivery plans with `SendInput`.
#[derive(Debug, Clone, Copy, Default)]
pub struct SendInputBackend;

impl InputBackend for SendInputBackend {
    fn deliver(&mut self, plan: &DeliveryPlan) -> DeliveryOutcome {
        let Some(mut batch) = build_batch(plan) else {
            return DeliveryOutcome::NotSent;
        };
        let (Ok(count), Ok(size)) = (
            u32::try_from(batch.len()),
            i32::try_from(size_of::<INPUT>()),
        ) else {
            wipe(&mut batch);
            return DeliveryOutcome::NotSent;
        };
        // SAFETY: `batch` holds `count` initialized INPUT structs and outlives the call.
        let sent = unsafe { SendInput(count, batch.as_ptr(), size) };
        wipe(&mut batch);
        match sent {
            0 => DeliveryOutcome::NotSent,
            s if s < count => DeliveryOutcome::Partial,
            _ => DeliveryOutcome::Delivered,
        }
    }

    fn mask_modifier(&mut self) {
        let batch = [key(VK_MASK, 0, 0), key(VK_MASK, 0, KEYEVENTF_KEYUP)];
        let (Ok(count), Ok(size)) = (
            u32::try_from(batch.len()),
            i32::try_from(size_of::<INPUT>()),
        ) else {
            return;
        };
        // SAFETY: `batch` holds `count` initialized INPUT structs and outlives the call.
        unsafe { SendInput(count, batch.as_ptr(), size) };
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use typing_engine::{
        Decision, FieldContext, InputSignal, KeyInput, MacroTable, TypingOptions,
        TypingSessionFactory,
    };

    use super::*;

    #[test]
    fn an_absurdly_large_plan_is_never_sent() {
        let mut s =
            TypingSessionFactory::create(TypingOptions::default(), Arc::new(MacroTable::empty()))
                .unwrap();
        s.process(
            InputSignal::Char(KeyInput::new('a').unwrap()),
            FieldContext::Normal,
        );
        let Decision::Replace { insert, .. } = s.process(
            InputSignal::Char(KeyInput::new('a').unwrap()),
            FieldContext::Normal,
        ) else {
            panic!("aa is replaced");
        };
        let plan = DeliveryPlan::new(DeliveryStrategy::BackspaceThenInsert, MAX_EVENTS, insert);
        assert!(build_batch(&plan).is_none());
        // Returns before SendInput: nothing is injected.
        assert_eq!(SendInputBackend.deliver(&plan), DeliveryOutcome::NotSent);
        let mut batch = vec![key(VK_BACK, 0, 0)];
        wipe(&mut batch);
        assert_eq!(keyboard_fields(&batch[0]).map(|k| k.vk), Some(0));
        let mut mouse = batch[0];
        mouse.r#type = 0;
        assert!(keyboard_fields(&mouse).is_none());
    }
}
