//! Toggle chord: definition, validation and "press and release cleanly" detection.

use super::keystroke::{KeyDirection, KeyKind, KeyStroke, Modifiers};

/// Non-modifier key of a chord (layout-independent: letters and function keys only).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChordKey {
    /// Letter `A`–`Z` (stored upper case).
    Letter(char),
    /// Function key F1–F24.
    Function(u8),
}

impl ChordKey {
    /// A letter key; `None` when `c` is not an ASCII letter.
    pub fn letter(c: char) -> Option<Self> {
        c.is_ascii_alphabetic()
            .then(|| Self::Letter(c.to_ascii_uppercase()))
    }

    /// Whether the key event is this key.
    pub fn matches(self, kind: &KeyKind) -> bool {
        match (self, kind) {
            (ChordKey::Letter(l), KeyKind::Char(k)) => k.char().to_ascii_uppercase() == l,
            (ChordKey::Function(n), KeyKind::Function(m)) => n == *m,
            _ => false,
        }
    }
}

/// A key combination: modifiers plus an optional key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Shortcut {
    /// Modifiers that must be held.
    pub modifiers: Modifiers,
    /// Key pressed while holding them; `None` for a modifier-only chord.
    pub key: Option<ChordKey>,
}

impl Shortcut {
    /// Ctrl + a letter.
    pub fn ctrl(letter: char) -> Option<Self> {
        Some(Self {
            modifiers: Modifiers {
                ctrl: true,
                ..Modifiers::NONE
            },
            key: Some(ChordKey::letter(letter)?),
        })
    }
}

/// The Vietnamese/English toggle chord.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ToggleChord {
    /// Press and release Ctrl+Shift with nothing else (UniKey default).
    #[default]
    CtrlShift,
    /// Alt+Z.
    AltZ,
    /// A user-defined chord.
    Custom(Shortcut),
}

impl ToggleChord {
    /// The chord as a shortcut.
    pub fn shortcut(self) -> Shortcut {
        match self {
            ToggleChord::CtrlShift => Shortcut {
                modifiers: Modifiers {
                    ctrl: true,
                    shift: true,
                    ..Modifiers::NONE
                },
                key: None,
            },
            ToggleChord::AltZ => Shortcut {
                modifiers: Modifiers {
                    alt: true,
                    ..Modifiers::NONE
                },
                key: Some(ChordKey::Letter('Z')),
            },
            ToggleChord::Custom(s) => s,
        }
    }
}

/// Why a toggle chord was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChordRejection {
    /// No modifier at all.
    NoModifier,
    /// A modifier-only chord needs at least two modifiers (a lone Shift would fire constantly).
    ModifierOnlyNeedsTwo,
    /// Chords with the Windows key are reserved by the system.
    WindowsKeyReserved,
    /// Same as a well-known system or editing shortcut.
    SystemShortcut,
    /// Same as a shortcut of a OKey utility (desktop-shell).
    UtilityShortcut,
}

/// Well-known shortcuts a toggle chord must not take over.
fn known_system_shortcuts() -> impl Iterator<Item = Shortcut> {
    let ctrl_letters = "ACVXZYSFPNOWT".chars().filter_map(Shortcut::ctrl);
    let ctrl_shift_letters = "TN".chars().filter_map(|c| {
        Some(Shortcut {
            modifiers: Modifiers {
                ctrl: true,
                shift: true,
                ..Modifiers::NONE
            },
            key: Some(ChordKey::letter(c)?),
        })
    });
    let fkeys = [
        Shortcut {
            modifiers: Modifiers {
                alt: true,
                ..Modifiers::NONE
            },
            key: Some(ChordKey::Function(4)),
        },
        Shortcut {
            modifiers: Modifiers {
                ctrl: true,
                ..Modifiers::NONE
            },
            key: Some(ChordKey::Function(4)),
        },
    ];
    ctrl_letters.chain(ctrl_shift_letters).chain(fkeys)
}

/// Checks whether a chord can be used to switch the mode.
///
/// # Errors
///
/// Returns the first [`ChordRejection`] that applies.
pub fn validate_chord(
    chord: ToggleChord,
    utility_shortcuts: &[Shortcut],
) -> Result<(), ChordRejection> {
    let s = chord.shortcut();
    if s.modifiers.is_empty() {
        return Err(ChordRejection::NoModifier);
    }
    if s.modifiers.win {
        return Err(ChordRejection::WindowsKeyReserved);
    }
    if s.key.is_none() && s.modifiers.count() < 2 {
        return Err(ChordRejection::ModifierOnlyNeedsTwo);
    }
    if known_system_shortcuts().any(|k| k == s) {
        return Err(ChordRejection::SystemShortcut);
    }
    if utility_shortcuts.contains(&s) {
        return Err(ChordRejection::UtilityShortcut);
    }
    Ok(())
}

/// Windows keyboard-layout switching hotkey (registry `Keyboard Layout\Toggle`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LayoutHotkey {
    /// Left Alt+Shift.
    AltShift,
    /// Ctrl+Shift.
    CtrlShift,
    /// Grave accent / other key.
    Other,
    /// Not assigned.
    None,
}

/// Whether the toggle chord collides with a Windows layout-switching hotkey on a machine
/// with more than one keyboard layout.
pub fn conflicts_with_layout_hotkeys(
    chord: ToggleChord,
    hotkeys: &[LayoutHotkey],
    layout_count: usize,
) -> bool {
    if layout_count < 2 {
        return false;
    }
    let s = chord.shortcut();
    if s.key.is_some() {
        return false;
    }
    hotkeys.iter().any(|h| match h {
        LayoutHotkey::AltShift => {
            s.modifiers
                == Modifiers {
                    alt: true,
                    shift: true,
                    ..Modifiers::NONE
                }
        }
        LayoutHotkey::CtrlShift => {
            s.modifiers
                == Modifiers {
                    ctrl: true,
                    shift: true,
                    ..Modifiers::NONE
                }
        }
        LayoutHotkey::Other | LayoutHotkey::None => false,
    })
}

/// What the detector concluded for one key event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChordAction {
    /// Not a chord event: process normally.
    None,
    /// Toggle the mode; the event itself still reaches the application (modifier release).
    Toggle,
    /// Toggle the mode and swallow the event (the key of a key chord).
    ToggleAndConsume,
    /// Swallow the event without toggling (release / auto-repeat of a chord key).
    Consume,
}

/// Recognizes the toggle chord pressed and released with nothing in between.
#[derive(Debug, Clone)]
pub struct ToggleChordDetector {
    chord: Shortcut,
    held: Modifiers,
    armed: bool,
    tainted: bool,
    key_down: bool,
}

impl ToggleChordDetector {
    /// A detector for `chord`, with nothing held.
    pub fn new(chord: ToggleChord) -> Self {
        Self {
            chord: chord.shortcut(),
            held: Modifiers::NONE,
            armed: false,
            tainted: false,
            key_down: false,
        }
    }

    /// Observes one key event. `key.modifiers` is the OS modifier state before the event.
    pub fn observe(&mut self, key: &KeyStroke) -> ChordAction {
        match key.kind {
            KeyKind::Modifier(m) => self.on_modifier(m, key.direction, key.modifiers),
            _ => self.on_key(key),
        }
    }

    /// A mouse click while the chord is held spoils it (Ctrl+Shift+click is a selection).
    pub fn taint(&mut self) {
        if self.armed {
            self.tainted = true;
        }
    }

    fn on_modifier(
        &mut self,
        m: super::keystroke::ModifierKey,
        direction: KeyDirection,
        before: Modifiers,
    ) -> ChordAction {
        // WHY: the OS state is authoritative; a release missed while another (e.g. elevated)
        // window had focus must not keep a modifier "held" forever.
        match direction {
            KeyDirection::Down => {
                self.held = before.with(m, true);
                if self.chord.key.is_some() {
                    return ChordAction::None;
                }
                if self.held == self.chord.modifiers {
                    if !self.armed {
                        self.armed = true;
                        self.tainted = false;
                    }
                } else if self.armed {
                    self.tainted = true;
                }
                ChordAction::None
            }
            KeyDirection::Up => {
                self.held = before.with(m, false);
                if self.armed && self.held.is_empty() {
                    self.armed = false;
                    if !self.tainted {
                        return ChordAction::Toggle;
                    }
                }
                ChordAction::None
            }
        }
    }

    fn on_key(&mut self, key: &KeyStroke) -> ChordAction {
        if let Some(chord_key) = self.chord.key
            && chord_key.matches(&key.kind)
        {
            return match key.direction {
                KeyDirection::Down if key.modifiers == self.chord.modifiers => {
                    if self.key_down {
                        ChordAction::Consume
                    } else {
                        self.key_down = true;
                        ChordAction::ToggleAndConsume
                    }
                }
                KeyDirection::Down => {
                    // WHY: the release of the chord key was missed (e.g. it happened in an
                    // elevated window); a plain press of that key must reach the application.
                    self.key_down = false;
                    ChordAction::None
                }
                KeyDirection::Up if self.key_down => {
                    self.key_down = false;
                    ChordAction::Consume
                }
                KeyDirection::Up => ChordAction::None,
            };
        }
        if key.is_down() {
            // WHY: the OS modifier state is authoritative; a release missed while another
            // (e.g. elevated) window had focus must not keep the chord armed forever.
            self.held = key.modifiers;
            if self.armed {
                self.tainted = true;
            }
        }
        ChordAction::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::keystroke::{ModifierKey, NavKey};
    use typing_engine::KeyInput;

    fn md(m: ModifierKey) -> KeyStroke {
        KeyStroke::down(KeyKind::Modifier(m))
    }
    fn mu(m: ModifierKey) -> KeyStroke {
        KeyStroke::up(KeyKind::Modifier(m))
    }
    fn ch(c: char, mods: Modifiers) -> KeyStroke {
        KeyStroke::down(KeyKind::Char(KeyInput::new(c).unwrap())).with_modifiers(mods)
    }
    const CS: Modifiers = Modifiers {
        ctrl: true,
        shift: true,
        alt: false,
        win: false,
    };
    const ALT: Modifiers = Modifiers {
        ctrl: false,
        shift: false,
        alt: true,
        win: false,
    };

    /// Feeds keys with the realistic OS modifier state (state before each event).
    fn run(d: &mut ToggleChordDetector, keys: &[KeyStroke]) -> Vec<ChordAction> {
        let mut state = Modifiers::NONE;
        keys.iter()
            .map(|k| {
                let mut k = *k;
                if let KeyKind::Modifier(m) = k.kind {
                    k.modifiers = state;
                    state = state.with(m, k.is_down());
                } else if k.modifiers.is_empty() {
                    k.modifiers = state;
                }
                d.observe(&k)
            })
            .collect()
    }

    #[test]
    fn ctrl_shift_released_in_any_order_toggles_once() {
        use ModifierKey::*;
        for seq in [
            vec![md(Ctrl), md(Shift), mu(Shift), mu(Ctrl)],
            vec![md(Shift), md(Ctrl), mu(Shift), mu(Ctrl)],
            vec![
                md(Ctrl),
                md(Ctrl),
                md(Shift),
                md(Shift),
                mu(Ctrl),
                mu(Shift),
            ],
        ] {
            let mut d = ToggleChordDetector::new(ToggleChord::CtrlShift);
            let acts = run(&mut d, &seq);
            assert_eq!(
                acts.iter().filter(|a| **a == ChordAction::Toggle).count(),
                1,
                "{acts:?}"
            );
            assert_eq!(acts.last(), Some(&ChordAction::Toggle));
        }
    }

    #[test]
    fn another_key_or_click_in_between_spoils_the_chord() {
        use ModifierKey::*;
        let mut d = ToggleChordDetector::new(ToggleChord::CtrlShift);
        let acts = run(
            &mut d,
            &[md(Ctrl), md(Shift), ch('t', CS), mu(Shift), mu(Ctrl)],
        );
        assert!(!acts.contains(&ChordAction::Toggle));
        let acts = run(
            &mut d,
            &[md(Ctrl), md(Shift), md(Alt), mu(Alt), mu(Shift), mu(Ctrl)],
        );
        assert!(!acts.contains(&ChordAction::Toggle));
        run(&mut d, &[md(Ctrl), md(Shift)]);
        d.taint();
        assert!(!run(&mut d, &[mu(Shift), mu(Ctrl)]).contains(&ChordAction::Toggle));
        // Clean again afterwards.
        assert!(
            run(&mut d, &[md(Ctrl), md(Shift), mu(Ctrl), mu(Shift)]).contains(&ChordAction::Toggle)
        );
        // Ctrl alone does nothing.
        assert!(!run(&mut d, &[md(Ctrl), mu(Ctrl)]).contains(&ChordAction::Toggle));
        // A nav key between also spoils.
        let nav = KeyStroke::down(KeyKind::Navigation(NavKey::Left)).with_modifiers(CS);
        assert!(
            !run(&mut d, &[md(Ctrl), md(Shift), nav, mu(Ctrl), mu(Shift)])
                .contains(&ChordAction::Toggle)
        );
    }

    #[test]
    fn alt_z_toggles_on_z_and_swallows_its_repeat_and_release() {
        use ModifierKey::*;
        let mut d = ToggleChordDetector::new(ToggleChord::AltZ);
        assert_eq!(d.observe(&md(Alt)), ChordAction::None);
        assert_eq!(d.observe(&ch('z', ALT)), ChordAction::ToggleAndConsume);
        assert_eq!(d.observe(&ch('z', ALT)), ChordAction::Consume);
        assert_eq!(
            d.observe(&KeyStroke::up(KeyKind::Char(KeyInput::new('z').unwrap()))),
            ChordAction::Consume
        );
        assert_eq!(d.observe(&mu(Alt)), ChordAction::None);
        // Plain z is not the chord.
        assert_eq!(d.observe(&ch('z', Modifiers::NONE)), ChordAction::None);
        assert_eq!(
            d.observe(&KeyStroke::up(KeyKind::Char(KeyInput::new('z').unwrap()))),
            ChordAction::None
        );
        // Other key with Alt is not the chord.
        assert_eq!(d.observe(&ch('x', ALT)), ChordAction::None);
    }

    #[test]
    fn custom_function_key_chord() {
        let chord = ToggleChord::Custom(Shortcut {
            modifiers: CS,
            key: Some(ChordKey::Function(9)),
        });
        let mut d = ToggleChordDetector::new(chord);
        assert_eq!(
            d.observe(&KeyStroke::down(KeyKind::Function(9)).with_modifiers(CS)),
            ChordAction::ToggleAndConsume
        );
        assert_eq!(
            d.observe(&KeyStroke::up(KeyKind::Function(9))),
            ChordAction::Consume
        );
        assert!(ChordKey::Function(9).matches(&KeyKind::Function(9)));
        assert!(!ChordKey::Function(9).matches(&KeyKind::Backspace));
    }

    #[test]
    fn a_missed_release_does_not_swallow_the_next_plain_key_nor_keep_modifiers_held() {
        use ModifierKey::*;
        let mut d = ToggleChordDetector::new(ToggleChord::AltZ);
        assert_eq!(d.observe(&ch('z', ALT)), ChordAction::ToggleAndConsume);
        // The release of z and Alt happened elsewhere; a plain z now must pass.
        assert_eq!(d.observe(&ch('z', Modifiers::NONE)), ChordAction::None);
        assert_eq!(d.observe(&ch('z', ALT)), ChordAction::ToggleAndConsume);

        let mut d = ToggleChordDetector::new(ToggleChord::CtrlShift);
        // Ctrl was released in an elevated window: the OS says only Shift is held now.
        d.observe(&KeyStroke::down(KeyKind::Modifier(Ctrl)));
        let shift_down = KeyStroke::down(KeyKind::Modifier(Shift));
        d.observe(&shift_down);
        let acts = run(
            &mut d,
            &[mu(Shift), md(Ctrl), md(Shift), mu(Shift), mu(Ctrl)],
        );
        assert!(acts.contains(&ChordAction::Toggle));
    }

    #[test]
    fn validation_rules() {
        assert_eq!(validate_chord(ToggleChord::CtrlShift, &[]), Ok(()));
        assert_eq!(validate_chord(ToggleChord::AltZ, &[]), Ok(()));
        let custom = |modifiers, key| ToggleChord::Custom(Shortcut { modifiers, key });
        assert_eq!(
            validate_chord(custom(Modifiers::NONE, ChordKey::letter('k')), &[]),
            Err(ChordRejection::NoModifier)
        );
        assert_eq!(
            validate_chord(
                custom(
                    Modifiers {
                        shift: true,
                        ..Modifiers::NONE
                    },
                    None
                ),
                &[]
            ),
            Err(ChordRejection::ModifierOnlyNeedsTwo)
        );
        assert_eq!(
            validate_chord(
                custom(
                    Modifiers {
                        win: true,
                        ctrl: true,
                        ..Modifiers::NONE
                    },
                    None
                ),
                &[]
            ),
            Err(ChordRejection::WindowsKeyReserved)
        );
        assert_eq!(
            validate_chord(
                custom(
                    Modifiers {
                        ctrl: true,
                        ..Modifiers::NONE
                    },
                    ChordKey::letter('c')
                ),
                &[]
            ),
            Err(ChordRejection::SystemShortcut)
        );
        assert_eq!(
            validate_chord(custom(CS, ChordKey::letter('t')), &[]),
            Err(ChordRejection::SystemShortcut)
        );
        assert_eq!(
            validate_chord(custom(ALT, Some(ChordKey::Function(4))), &[]),
            Err(ChordRejection::SystemShortcut)
        );
        let utility = Shortcut {
            modifiers: ALT,
            key: ChordKey::letter('z'),
        };
        assert_eq!(
            validate_chord(ToggleChord::AltZ, &[utility]),
            Err(ChordRejection::UtilityShortcut)
        );
        assert_eq!(
            validate_chord(custom(CS, ChordKey::letter('v')), &[]),
            Ok(())
        );
        assert_eq!(ChordKey::letter('1'), None);
        assert_eq!(ToggleChord::default(), ToggleChord::CtrlShift);
    }

    #[test]
    fn layout_hotkey_conflicts_only_with_several_layouts() {
        let both = [LayoutHotkey::CtrlShift, LayoutHotkey::None];
        assert!(conflicts_with_layout_hotkeys(
            ToggleChord::CtrlShift,
            &both,
            2
        ));
        assert!(!conflicts_with_layout_hotkeys(
            ToggleChord::CtrlShift,
            &both,
            1
        ));
        assert!(!conflicts_with_layout_hotkeys(ToggleChord::AltZ, &both, 3));
        assert!(!conflicts_with_layout_hotkeys(
            ToggleChord::CtrlShift,
            &[LayoutHotkey::AltShift, LayoutHotkey::Other],
            2
        ));
        let alt_shift = ToggleChord::Custom(Shortcut {
            modifiers: Modifiers {
                alt: true,
                shift: true,
                ..Modifiers::NONE
            },
            key: None,
        });
        assert!(conflicts_with_layout_hotkeys(
            alt_shift,
            &[LayoutHotkey::AltShift],
            2
        ));
    }
}
