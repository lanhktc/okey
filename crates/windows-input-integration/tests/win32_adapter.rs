//! Non-interactive integration tests of the Win32 adapters (Windows only, not tied to a
//! story). They never install a hook and never send input: interactive checks belong to the
//! release check (tier 3).
#![cfg(windows)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test helpers: a broken expectation must abort the test"
)]

use std::sync::Arc;

use typing_engine::{
    Decision, FieldContext, InputSignal, KeyInput, MacroTable, TypingOptions, TypingSessionFactory,
};
use windows_input_integration::domain::chord::{LayoutHotkey, ToggleChord};
use windows_input_integration::domain::context::{FocusHint, Privilege, Surface};
use windows_input_integration::domain::delivery::DeliveryPlan;
use windows_input_integration::domain::keystroke::{
    KeyDirection, KeyKind, ModifierKey, Modifiers, NavKey,
};
use windows_input_integration::domain::profile::DeliveryStrategy;
use windows_input_integration::infrastructure::win32::focus::{classify, surface_of};
use windows_input_integration::infrastructure::win32::fullscreen::{
    borderless_full_screen, covers,
};
use windows_input_integration::infrastructure::win32::keymap::{KeyboardState, translate};
use windows_input_integration::infrastructure::win32::layout_toggle::{
    layout_toggle_conflict, parse_hotkey,
};
use windows_input_integration::infrastructure::win32::process::{
    app_id_of, compare_integrity, own_integrity, privilege_of,
};
use windows_input_integration::infrastructure::win32::send::{
    KeyboardFields, OWN_MARKER, build_batch, keyboard_fields, utf16_units,
};

const KEYUP: u32 = 0x0002;
const UNICODE: u32 = 0x0004;

fn state(shift: bool, caps: bool) -> KeyboardState {
    KeyboardState {
        modifiers: Modifiers {
            shift,
            ..Modifiers::NONE
        },
        caps_lock: caps,
    }
}

fn ch(kind: KeyKind) -> Option<char> {
    match kind {
        KeyKind::Char(k) => Some(k.char()),
        KeyKind::Boundary(c) => Some(c),
        _ => None,
    }
}

#[test]
fn dich_ma_phim_sang_ky_tu_theo_shift_va_caps_lock() {
    assert_eq!(
        ch(translate(0x41, true, false, state(false, false)).kind),
        Some('a')
    );
    assert_eq!(
        ch(translate(0x41, true, false, state(true, false)).kind),
        Some('A')
    );
    assert_eq!(
        ch(translate(0x41, true, false, state(false, true)).kind),
        Some('A')
    );
    assert_eq!(
        ch(translate(0x41, true, false, state(true, true)).kind),
        Some('a')
    );
    assert_eq!(
        ch(translate(0x36, true, false, state(false, false)).kind),
        Some('6')
    );
    assert_eq!(
        ch(translate(0x36, true, false, state(true, false)).kind),
        Some('^')
    );
    assert_eq!(
        ch(translate(0x30, true, false, state(true, false)).kind),
        Some(')')
    );
    assert_eq!(
        ch(translate(0x63, true, false, state(false, false)).kind),
        Some('3'),
        "numpad 3"
    );
    assert_eq!(
        ch(translate(0xDB, true, false, state(false, false)).kind),
        Some('[')
    );
    assert_eq!(
        ch(translate(0xDE, true, false, state(true, false)).kind),
        Some('"')
    );
    assert_eq!(
        ch(translate(0x6A, true, false, state(false, false)).kind),
        Some('*')
    );
    assert_eq!(
        ch(translate(0x20, true, false, state(false, false)).kind),
        Some(' ')
    );
    assert_eq!(
        ch(translate(0x0D, true, false, state(false, false)).kind),
        Some('\n')
    );
    assert_eq!(
        ch(translate(0x09, true, false, state(false, false)).kind),
        Some('\t')
    );
}

#[test]
fn dich_phim_dieu_khien_bo_tro_va_phim_chuc_nang() {
    let k = |vk| translate(vk, true, false, KeyboardState::default()).kind;
    assert_eq!(k(0x08), KeyKind::Backspace);
    assert_eq!(k(0x25), KeyKind::Navigation(NavKey::Left));
    assert_eq!(k(0x23), KeyKind::Navigation(NavKey::End));
    assert_eq!(k(0x2E), KeyKind::Navigation(NavKey::Delete));
    assert_eq!(k(0xA2), KeyKind::Modifier(ModifierKey::Ctrl));
    assert_eq!(k(0xA1), KeyKind::Modifier(ModifierKey::Shift));
    assert_eq!(k(0xA5), KeyKind::Modifier(ModifierKey::Alt));
    assert_eq!(k(0x5B), KeyKind::Modifier(ModifierKey::Win));
    assert_eq!(k(0x70), KeyKind::Function(1));
    assert_eq!(k(0x87), KeyKind::Function(24));
    assert_eq!(k(0x2D), KeyKind::Other, "Insert");
    assert_eq!(k(0x1_0000), KeyKind::Other, "out of range");
    let up = translate(0x41, false, true, KeyboardState::default());
    assert_eq!(up.direction, KeyDirection::Up);
    assert!(up.injected_by_okey);
}

fn plan(word: &str, strategy: DeliveryStrategy) -> DeliveryPlan {
    let mut s =
        TypingSessionFactory::create(TypingOptions::default(), Arc::new(MacroTable::empty()))
            .unwrap();
    let mut last = None;
    for c in word.chars() {
        if let Decision::Replace { delete, insert } = s.process(
            InputSignal::Char(KeyInput::new(c).unwrap()),
            FieldContext::Normal,
        ) {
            last = Some(DeliveryPlan::new(strategy, delete, insert));
        }
    }
    last.unwrap()
}

#[test]
fn lo_sendinput_dung_cho_tung_chien_luoc_va_mang_dau_cua_okey() {
    let fields = |p: &DeliveryPlan| -> Vec<KeyboardFields> {
        build_batch(p)
            .unwrap()
            .iter()
            .map(|i| keyboard_fields(i).unwrap())
            .collect()
    };
    // "aa" → delete 1, insert "â".
    let keys: Vec<(u16, u16, u32)> = fields(&plan("aa", DeliveryStrategy::BackspaceThenInsert))
        .iter()
        .map(|f| (f.vk, f.scan, f.flags))
        .collect();
    assert_eq!(
        keys,
        vec![
            (0x08, 0, 0),
            (0x08, 0, KEYUP),
            (0, 0x00E2, UNICODE),
            (0, 0x00E2, UNICODE | KEYUP)
        ]
    );
    let clear = fields(&plan("aa", DeliveryStrategy::ClearSuggestionThenReplace));
    assert_eq!(clear.len(), 6);
    assert_eq!((clear[0].vk, clear[0].flags), (0x2E, 0), "Delete first");
    assert!(clear.iter().all(|f| f.extra_info == OWN_MARKER));
}

#[test]
fn ky_tu_ngoai_bmp_duoc_gui_bang_cap_surrogate() {
    assert_eq!(utf16_units("𝔸a"), vec![0xD835, 0xDD38, 0x61]);
    assert_eq!(utf16_units("â"), vec![0x00E2]);
}

#[test]
fn phan_loai_cua_so_tieu_diem() {
    assert_eq!(
        classify("Edit", 0x20),
        FocusHint::Win32Edit { password: true }
    );
    assert_eq!(
        classify("RichEdit20W", 0),
        FocusHint::Win32Edit { password: false }
    );
    assert_eq!(
        classify("RICHEDIT50W", 0),
        FocusHint::Win32Edit { password: false }
    );
    assert_eq!(classify("Chrome_WidgetWin_1", 0), FocusHint::ChromiumUi);
    assert_eq!(
        classify("Chrome_RenderWidgetHostHWND", 0),
        FocusHint::ChromiumContent
    );
    assert_eq!(classify("MozillaWindowClass", 0), FocusHint::Gecko);
    for class in [
        "Windows.UI.Core.CoreWindow",
        "Windows.UI.Input.InputSite.WindowClass",
    ] {
        assert_eq!(classify(class, 0), FocusHint::Xaml, "{class}");
    }
    assert_eq!(classify("Notepad", 0), FocusHint::Other);
    assert_eq!(
        classify("WindowsForms10.EDIT.app.0.141b42a_r6_ad1", 0x20),
        FocusHint::Win32Edit { password: true }
    );
    assert_eq!(
        classify("TEdit", 0x20),
        FocusHint::Win32Edit { password: true }
    );
}

#[test]
fn ten_ung_dung_va_quyen_cua_chinh_tien_trinh_test() {
    let me = std::process::id();
    let app = app_id_of(me).expect("own image name is readable");
    assert!(app.as_str().ends_with(".exe"));
    assert!(!app.as_str().contains('\\') && app.as_str() == app.as_str().to_lowercase());
    assert!(own_integrity().is_some());
    assert_eq!(privilege_of(me, own_integrity()), Privilege::Same);
    assert_eq!(
        privilege_of(0, own_integrity()),
        Privilege::Unknown,
        "the idle process cannot be opened"
    );
    assert_eq!(
        compare_integrity(Some(0x3000), Some(0x2000)),
        Privilege::Higher
    );
    assert_eq!(
        compare_integrity(Some(0x2000), Some(0x2000)),
        Privilege::Same
    );
    assert_eq!(compare_integrity(None, Some(0x2000)), Privilege::Unknown);
}

#[test]
fn toan_man_hinh_khi_cua_so_phu_kin_man_hinh() {
    assert!(covers((0, 0, 1920, 1080), (0, 0, 1920, 1080)));
    assert!(covers((-8, -8, 1928, 1088), (0, 0, 1920, 1080)));
    assert!(!covers((0, 0, 1920, 1040), (0, 0, 1920, 1080)));
    let monitor = (0, 0, 1920, 1080);
    assert!(
        borderless_full_screen(0x1000_0000, monitor, monitor),
        "WS_VISIBLE | WS_POPUP-like"
    );
    assert!(
        !borderless_full_screen(0x00C0_0000 | 0x0100_0000, monitor, monitor),
        "maximized captioned window"
    );
}

#[test]
fn doc_phim_doi_bo_cuc_chi_doc_khong_loi() {
    assert_eq!(parse_hotkey("1"), LayoutHotkey::AltShift);
    assert_eq!(parse_hotkey("2"), LayoutHotkey::CtrlShift);
    assert_eq!(parse_hotkey("3"), LayoutHotkey::None);
    assert_eq!(parse_hotkey("4"), LayoutHotkey::Other);
    // Reads the real registry key (read-only); the answer depends on the machine.
    let _depends_on_machine = layout_toggle_conflict(ToggleChord::CtrlShift);
    assert!(!layout_toggle_conflict(ToggleChord::AltZ));
}

#[test]
fn phim_ket_thuc_tu_duoc_gui_bang_phim_ao_sau_chuoi_chen() {
    let mut s =
        TypingSessionFactory::create(TypingOptions::default(), Arc::new(MacroTable::empty()))
            .unwrap();
    let mut plan = None;
    for c in "windows".chars() {
        s.process(
            InputSignal::Char(KeyInput::new(c).unwrap()),
            FieldContext::Normal,
        );
    }
    if let Decision::Replace { delete, insert } =
        s.process(InputSignal::WordBoundary('\n'), FieldContext::Normal)
    {
        plan = Some(DeliveryPlan::ending_with_key(
            DeliveryStrategy::BackspaceThenInsert,
            delete,
            insert,
            '\n',
        ));
    }
    let plan = plan.expect("the invalid word is restored at Enter");
    let fields: Vec<KeyboardFields> = build_batch(&plan)
        .unwrap()
        .iter()
        .map(|i| keyboard_fields(i).unwrap())
        .collect();
    let last_two: Vec<(u16, u32)> = fields
        .iter()
        .rev()
        .take(2)
        .map(|f| (f.vk, f.flags))
        .collect();
    assert_eq!(
        last_two,
        vec![(0x0D, KEYUP), (0x0D, 0)],
        "Enter pressed as VK_RETURN"
    );
    assert!(
        fields.iter().all(|f| f.scan != u16::from(b'\n')),
        "no typed line feed"
    );
}

#[test]
fn the_taskbar_and_okey_windows_never_own_a_mode_but_file_explorer_does() {
    for class in [
        "Shell_TrayWnd",
        "Shell_SecondaryTrayWnd",
        "TopLevelWindowForOverflowXamlIsland",
        "NotifyIconOverflowWindow",
    ] {
        assert_eq!(surface_of(class, false), Surface::TaskbarOrSelf, "{class}");
    }
    assert_eq!(surface_of("CabinetWClass", false), Surface::Application);
    assert_eq!(surface_of("Notepad", false), Surface::Application);
    assert_eq!(surface_of("Notepad", true), Surface::TaskbarOrSelf);
}
