//! Anti-corruption layer for keys: Windows virtual-key codes + modifier state → `KeyStroke`.
//! US layout for printable characters (same as the spike); other layouts are a known limit.

use typing_engine::KeyInput;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, VIRTUAL_KEY, VK_ADD, VK_BACK, VK_CAPITAL, VK_CONTROL,
    VK_DECIMAL, VK_DELETE, VK_DIVIDE, VK_DOWN, VK_END, VK_ESCAPE, VK_F1, VK_F24, VK_HOME,
    VK_LCONTROL, VK_LEFT, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU, VK_MULTIPLY, VK_NEXT, VK_NUMPAD0,
    VK_NUMPAD9, VK_OEM_1, VK_OEM_2, VK_OEM_3, VK_OEM_4, VK_OEM_5, VK_OEM_6, VK_OEM_7, VK_OEM_COMMA,
    VK_OEM_MINUS, VK_OEM_PERIOD, VK_OEM_PLUS, VK_PRIOR, VK_RCONTROL, VK_RETURN, VK_RIGHT, VK_RMENU,
    VK_RSHIFT, VK_RWIN, VK_SHIFT, VK_SPACE, VK_SUBTRACT, VK_TAB, VK_UP,
};

use crate::domain::keystroke::{KeyDirection, KeyKind, KeyStroke, ModifierKey, Modifiers, NavKey};

/// Modifier and lock state when the key event happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KeyboardState {
    /// Modifiers held.
    pub modifiers: Modifiers,
    /// Caps Lock on.
    pub caps_lock: bool,
}

/// Reads the global modifier state (microseconds; allowed in the hook callback).
pub(crate) fn read_modifiers() -> Modifiers {
    let held = |vk: VIRTUAL_KEY| {
        // SAFETY: reads the global async key state; no pointers involved.
        unsafe { GetAsyncKeyState(i32::from(vk)) < 0 }
    };
    Modifiers {
        ctrl: held(VK_CONTROL),
        shift: held(VK_SHIFT),
        alt: held(VK_MENU),
        win: held(VK_LWIN) || held(VK_RWIN),
    }
}

/// Caps Lock toggle state when the input thread starts (then tracked from key events).
pub(crate) fn initial_caps_lock() -> bool {
    // SAFETY: reads the toggle state of Caps Lock; no pointers involved.
    unsafe { GetKeyState(i32::from(VK_CAPITAL)) & 1 == 1 }
}

/// Translates one low-level key event.
pub fn translate(
    vk_code: u32,
    down: bool,
    injected_by_okey: bool,
    state: KeyboardState,
) -> KeyStroke {
    let kind = u16::try_from(vk_code).map_or(KeyKind::Other, |vk| kind_of(vk, state));
    KeyStroke {
        kind,
        modifiers: state.modifiers,
        direction: if down {
            KeyDirection::Down
        } else {
            KeyDirection::Up
        },
        injected_by_okey,
    }
}

fn kind_of(vk: VIRTUAL_KEY, state: KeyboardState) -> KeyKind {
    let shift = state.modifiers.shift;
    let printable = |c: char| KeyInput::new(c).map_or(KeyKind::Other, KeyKind::Char);
    match vk {
        0x41..=0x5A => {
            let upper = char::from(u8::try_from(vk).unwrap_or(b'A'));
            printable(if shift ^ state.caps_lock {
                upper
            } else {
                upper.to_ascii_lowercase()
            })
        }
        0x30..=0x39 => {
            let digit = char::from(u8::try_from(vk).unwrap_or(b'0'));
            printable(if shift { shifted_digit(digit) } else { digit })
        }
        VK_NUMPAD0..=VK_NUMPAD9 => {
            let offset = u8::try_from(vk - VK_NUMPAD0).unwrap_or(0);
            printable(char::from(b'0'.saturating_add(offset)))
        }
        VK_MULTIPLY => printable('*'),
        VK_ADD => printable('+'),
        VK_SUBTRACT => printable('-'),
        VK_DECIMAL => printable('.'),
        VK_DIVIDE => printable('/'),
        VK_SPACE => KeyKind::Boundary(' '),
        VK_RETURN => KeyKind::Boundary('\n'),
        VK_TAB => KeyKind::Boundary('\t'),
        VK_BACK => KeyKind::Backspace,
        _ => oem_or_other(vk, shift),
    }
}

fn oem_or_other(vk: VIRTUAL_KEY, shift: bool) -> KeyKind {
    let pair = match vk {
        VK_OEM_1 => Some((';', ':')),
        VK_OEM_PLUS => Some(('=', '+')),
        VK_OEM_COMMA => Some((',', '<')),
        VK_OEM_MINUS => Some(('-', '_')),
        VK_OEM_PERIOD => Some(('.', '>')),
        VK_OEM_2 => Some(('/', '?')),
        VK_OEM_3 => Some(('`', '~')),
        VK_OEM_4 => Some(('[', '{')),
        VK_OEM_5 => Some(('\\', '|')),
        VK_OEM_6 => Some((']', '}')),
        VK_OEM_7 => Some(('\'', '"')),
        _ => None,
    };
    if let Some((plain, shifted)) = pair {
        return KeyInput::new(if shift { shifted } else { plain })
            .map_or(KeyKind::Other, KeyKind::Char);
    }
    match vk {
        VK_LEFT => KeyKind::Navigation(NavKey::Left),
        VK_RIGHT => KeyKind::Navigation(NavKey::Right),
        VK_UP => KeyKind::Navigation(NavKey::Up),
        VK_DOWN => KeyKind::Navigation(NavKey::Down),
        VK_HOME => KeyKind::Navigation(NavKey::Home),
        VK_END => KeyKind::Navigation(NavKey::End),
        VK_PRIOR => KeyKind::Navigation(NavKey::PageUp),
        VK_NEXT => KeyKind::Navigation(NavKey::PageDown),
        VK_DELETE => KeyKind::Navigation(NavKey::Delete),
        VK_ESCAPE => KeyKind::Navigation(NavKey::Escape),
        VK_SHIFT | VK_LSHIFT | VK_RSHIFT => KeyKind::Modifier(ModifierKey::Shift),
        VK_CONTROL | VK_LCONTROL | VK_RCONTROL => KeyKind::Modifier(ModifierKey::Ctrl),
        VK_MENU | VK_LMENU | VK_RMENU => KeyKind::Modifier(ModifierKey::Alt),
        VK_LWIN | VK_RWIN => KeyKind::Modifier(ModifierKey::Win),
        VK_F1..=VK_F24 => KeyKind::Function(u8::try_from(vk - VK_F1 + 1).unwrap_or(0)),
        _ => KeyKind::Other,
    }
}

fn shifted_digit(d: char) -> char {
    match d {
        '1' => '!',
        '2' => '@',
        '3' => '#',
        '4' => '$',
        '5' => '%',
        '6' => '^',
        '7' => '&',
        '8' => '*',
        '9' => '(',
        _ => ')',
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_modifier_state_and_maps_every_key_group() {
        let _now = (read_modifiers(), initial_caps_lock());
        let plain = KeyboardState::default();
        let shifted = KeyboardState {
            modifiers: Modifiers {
                shift: true,
                ..Modifiers::NONE
            },
            caps_lock: false,
        };
        for vk in 0_u32..=0xFF {
            let a = translate(vk, true, false, plain);
            let b = translate(vk, false, false, shifted);
            assert_eq!(a.direction, KeyDirection::Down);
            assert_eq!(b.direction, KeyDirection::Up);
        }
        let ch = |vk: u32, s: KeyboardState| match translate(vk, true, false, s).kind {
            KeyKind::Char(k) => Some(k.char()),
            _ => None,
        };
        let pairs = [
            (0xBA, ';', ':'),
            (0xBB, '=', '+'),
            (0xBC, ',', '<'),
            (0xBD, '-', '_'),
            (0xBE, '.', '>'),
            (0xBF, '/', '?'),
            (0xC0, '`', '~'),
            (0xDC, '\\', '|'),
            (0xDD, ']', '}'),
        ];
        for (vk, plain_c, shifted_c) in pairs {
            assert_eq!(ch(vk, plain), Some(plain_c));
            assert_eq!(ch(vk, shifted), Some(shifted_c));
        }
        let digits: String = (0x31..=0x39)
            .chain([0x30])
            .filter_map(|vk| ch(vk, shifted))
            .collect();
        assert_eq!(digits, "!@#$%^&*()");
        assert_eq!(ch(0x6B, plain), Some('+'));
        assert_eq!(ch(0x6D, plain), Some('-'));
        assert_eq!(ch(0x6E, plain), Some('.'));
        assert_eq!(ch(0x6F, plain), Some('/'));
        for (vk, nav) in [
            (0x27, NavKey::Right),
            (0x26, NavKey::Up),
            (0x28, NavKey::Down),
            (0x24, NavKey::Home),
            (0x21, NavKey::PageUp),
            (0x22, NavKey::PageDown),
            (0x1B, NavKey::Escape),
        ] {
            assert_eq!(
                translate(vk, true, false, plain).kind,
                KeyKind::Navigation(nav)
            );
        }
        for vk in [0x10, 0x11, 0x12, 0xA0, 0xA3, 0xA4, 0x5C] {
            assert!(matches!(
                translate(vk, true, false, plain).kind,
                KeyKind::Modifier(_)
            ));
        }
    }
}
