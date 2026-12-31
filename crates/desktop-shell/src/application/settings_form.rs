//! The settings window as data: pages, fields and what the user did with them. The Win32 layer
//! only draws this and reports input back, so the behaviour is tested without Windows.

use std::fmt;

use privacy_permissions::domain::permission::PermissionKind;
use typing_engine::{InputMethod, InputMode, OutputCharset, ToneStyle};
use windows_input_integration::domain::app_id::AppId;
use windows_input_integration::domain::chord::{ChordKey, ChordRejection, Shortcut, ToggleChord};

use super::macro_form::{MacroForm, macro_fields};
use super::privacy_form::{PrivacyForm, privacy_fields};
use super::text::{TextKey, chord_rejection, hotkey_trouble, other_imes, remembered_app, text};
use super::update_text::{self, UpdateStatus};
use crate::domain::chord_text::chord_label;
use crate::domain::language::UiLanguage;
use crate::domain::settings::UserSettings;
use crate::domain::ui_style::UiStyle;

/// Function keys offered for a custom chord.
const OFFERED_FUNCTION_KEYS: u8 = 12;

/// A page of the settings window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Page {
    /// How Vietnamese is typed.
    #[default]
    Typing,
    /// Switching between Vietnamese and English.
    Mode,
    /// Macros.
    Macros,
    /// Language, storage, about.
    General,
    /// Floating button and widget.
    Floating,
    /// Permissions, activity log, privacy policy.
    Privacy,
}

impl Page {
    /// Every page, in display order.
    pub const ALL: [Self; 6] = [
        Self::Typing,
        Self::Mode,
        Self::Macros,
        Self::General,
        Self::Floating,
        Self::Privacy,
    ];

    /// Key of the page name.
    pub fn title(self) -> TextKey {
        match self {
            Self::Typing => TextKey::PageTyping,
            Self::Mode => TextKey::PageMode,
            Self::Macros => TextKey::PageMacros,
            Self::General => TextKey::PageGeneral,
            Self::Floating => TextKey::PageFloating,
            Self::Privacy => TextKey::PagePrivacy,
        }
    }
}

/// Identity of a field.
#[allow(missing_docs, reason = "the names match the string keys of the fields")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FieldId {
    StorageNote,
    InputMethod,
    ToneStyle,
    OutputCharset,
    CharsetNote,
    TypingOptions,
    SpellCheck,
    AutoRestore,
    AutoCapitalize,
    NoCapitalizeApps,
    NoCapitalizeName,
    NoCapitalizeAdd,
    NoCapitalizeRemove,
    ToggleChord,
    ChordCtrl,
    ChordAlt,
    ChordShift,
    ChordKey,
    ChordApply,
    ChordNote,
    RememberPerApp,
    RememberedApps,
    ForgetApp,
    ForgetAllApps,
    AutoEnglish,
    GameExceptions,
    GameExceptionRemove,
    GameExceptionName,
    GameExceptionAdd,
    GameExceptionNote,
    Language,
    UiStyle,
    DataFolder,
    OtherImeNote,
    About,
    UpdateNote,
    UpdateCheck,
    UpdateDaily,
    ResetDefaults,
    FloatingEnabled,
    FloatingReset,
    HideHotkey,
    HideHotkeyNote,
    WidgetClock,
    WidgetTimer,
    FloatingNote,
    MacroNote,
    MacrosOn,
    MacrosInEnglish,
    MacroSearch,
    MacroList,
    MacroKey,
    MacroContent,
    MacroSave,
    MacroDelete,
    MacroImport,
    MacroExport,
    PrivacyNote,
    PermissionState(PermissionKind),
    PermissionAction(PermissionKind),
    PermissionReview,
    PolicyOpen,
    AbsentNote,
    LogGroup,
    ActivityLog,
    LogExport,
    LogClear,
    RemoveOpen,
}

impl FieldId {
    /// The field whose content a button acts on.
    pub fn acts_on(self) -> Option<Self> {
        match self {
            Self::ForgetApp => Some(Self::RememberedApps),
            Self::GameExceptionRemove => Some(Self::GameExceptions),
            Self::GameExceptionAdd => Some(Self::GameExceptionName),
            Self::NoCapitalizeRemove => Some(Self::NoCapitalizeApps),
            Self::NoCapitalizeAdd => Some(Self::NoCapitalizeName),
            _ => None,
        }
    }

    /// Whether every change of the text, or of the selected entry, counts at once.
    pub fn is_live(self) -> bool {
        matches!(
            self,
            Self::MacroSearch | Self::MacroKey | Self::MacroContent | Self::MacroList
        )
    }
}

/// What a field looks like. Labels carry their access key (`&`). `Debug` hides texts and
/// lists: they hold macros of the user.
#[derive(Clone, PartialEq, Eq)]
pub enum Control {
    /// One of several values.
    Choice {
        /// Label.
        label: &'static str,
        /// Values.
        options: Vec<String>,
        /// Index of the current value.
        selected: usize,
    },
    /// On/off.
    Check {
        /// Label.
        label: &'static str,
        /// State.
        on: bool,
    },
    /// A list the user picks an entry of.
    List {
        /// Label.
        label: &'static str,
        /// Entries.
        items: Vec<String>,
    },
    /// A button.
    Button {
        /// Label.
        label: &'static str,
    },
    /// A box to type a short text in.
    Edit {
        /// Label.
        label: &'static str,
        /// Text put into the box when it changes; what the user types is not repeated here.
        put: Put,
    },
    /// Text the user can select and copy, not change.
    ReadOnly {
        /// Label.
        label: &'static str,
        /// Text.
        text: String,
    },
    /// Plain text.
    Note {
        /// Text.
        text: String,
    },
}

impl fmt::Debug for Control {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (kind, label) = match self {
            Self::Choice { label, .. } => ("Choice", *label),
            Self::Check { label, .. } => ("Check", *label),
            Self::List { label, .. } => ("List", *label),
            Self::Button { label } => ("Button", *label),
            Self::Edit { label, .. } => ("Edit", *label),
            Self::ReadOnly { label, .. } => ("ReadOnly", *label),
            Self::Note { .. } => ("Note", ""),
        };
        f.debug_tuple(kind).field(&label).finish()
    }
}

/// A text put into a box, with the number of the time it was: the same text can be put twice.
/// `Debug` hides the text.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct Put {
    /// Number of the time.
    pub time: u32,
    /// Text.
    pub text: String,
}

impl fmt::Debug for Put {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Put")
            .field("time", &self.time)
            .field("bytes", &self.text.len())
            .finish()
    }
}

/// A field of a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    /// Identity.
    pub id: FieldId,
    /// Look.
    pub control: Control,
    /// Placed to the right of the previous field instead of below it.
    pub inline: bool,
    /// Whether it can be used now.
    pub enabled: bool,
}

/// What the user did with a field. `Debug` hides what was typed.
#[derive(Clone, PartialEq, Eq)]
pub enum FieldInput {
    /// Picked a value of a [`Control::Choice`], or an entry of a list that is live.
    Selected(usize),
    /// Switched a [`Control::Check`].
    Toggled(bool),
    /// Changed the text of a box that is live ([`FieldId::is_live`]).
    Typed(String),
    /// Pressed a [`Control::Button`]; content of the field it acts on ([`FieldId::acts_on`]).
    Pressed {
        /// Selected entry of the list.
        list_index: Option<usize>,
        /// Text of the box.
        text: String,
    },
}

impl fmt::Debug for FieldInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Selected(index) => f.debug_tuple("Selected").field(index).finish(),
            Self::Toggled(on) => f.debug_tuple("Toggled").field(on).finish(),
            Self::Typed(text) => f.debug_tuple("Typed").field(&text.len()).finish(),
            Self::Pressed { list_index, .. } => f.debug_tuple("Pressed").field(list_index).finish(),
        }
    }
}

/// Why the keys that hide the floating button and the widget do nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HotkeyTrouble {
    /// Another program has them.
    Taken,
    /// They switch between Vietnamese and English.
    IsToggle,
}

/// Everything the pages show.
#[derive(Debug, Clone, Copy)]
pub struct FormContext<'a> {
    /// Settings in effect.
    pub settings: &'a UserSettings,
    /// Interface language.
    pub language: UiLanguage,
    /// Custom chord being put together (not applied yet).
    pub chord_draft: Option<Shortcut>,
    /// Why the last chord was refused.
    pub chord_error: Option<ChordRejection>,
    /// The chord in effect also switches Windows keyboard layouts.
    pub chord_conflict: bool,
    /// Why the keys that hide everything do nothing although they are switched on.
    pub hotkey_trouble: Option<HotkeyTrouble>,
    /// The last file name typed was refused.
    pub name_error: bool,
    /// Remembered modes.
    pub remembered: &'a [(AppId, InputMode)],
    /// Other input methods running.
    pub other_imes: &'a [&'static str],
    /// Where settings are stored.
    pub data_dir: Option<&'a str>,
    /// Problem with storing settings.
    pub storage_note: Option<&'a str>,
    /// Version and license line.
    pub about: &'a str,
    /// Permissions and log; only filled for their page.
    pub privacy: &'a PrivacyForm,
    /// Macros; only filled for their page.
    pub macros: &'a MacroForm,
    /// What is said about updates.
    pub updates: UpdateStatus,
}

/// Removes access-key marks (for lists, which have none).
pub fn plain(label: &str) -> String {
    label.replace('&', "")
}

/// Typing methods, in display order.
pub const METHODS: [(InputMethod, TextKey); 2] = [
    (InputMethod::Telex, TextKey::MethodTelex),
    (InputMethod::Vni, TextKey::MethodVni),
];
/// Character sets, in display order.
pub const CHARSETS: [(OutputCharset, TextKey); 3] = [
    (OutputCharset::UnicodePrecomposed, TextKey::CharsetUnicode),
    (OutputCharset::Tcvn3, TextKey::CharsetTcvn3),
    (OutputCharset::VniWindows, TextKey::CharsetVni),
];
/// Tone placement styles, in display order.
pub const TONE_STYLES: [(ToneStyle, TextKey); 2] = [
    (ToneStyle::Old, TextKey::ToneOld),
    (ToneStyle::New, TextKey::ToneNew),
];
const LANGUAGES: [(UiLanguage, TextKey); 2] = [
    (UiLanguage::Vietnamese, TextKey::LanguageVietnamese),
    (UiLanguage::English, TextKey::LanguageEnglish),
];
const STYLES: [(UiStyle, TextKey); 2] = [
    (UiStyle::Standard, TextKey::UiStyleStandard),
    (UiStyle::Pencil, TextKey::UiStylePencil),
];
/// Ready-made chords, before "Custom".
pub const READY_CHORDS: [ToggleChord; 2] = [ToggleChord::CtrlShift, ToggleChord::AltZ];

/// Keys offered for a custom chord: none, A–Z, F1–F12, and `current` when it is another one.
pub fn chord_keys(current: Option<ChordKey>) -> Vec<Option<ChordKey>> {
    let mut keys: Vec<_> = std::iter::once(None)
        .chain(('A'..='Z').map(|c| Some(ChordKey::Letter(c))))
        .chain((1..=OFFERED_FUNCTION_KEYS).map(|n| Some(ChordKey::Function(n))))
        .collect();
    if !keys.contains(&current) {
        keys.push(current);
    }
    keys
}

pub(super) fn field(id: FieldId, control: Control) -> Field {
    Field {
        id,
        control,
        inline: false,
        enabled: true,
    }
}

impl Field {
    pub(super) fn beside_previous(self) -> Self {
        Self {
            inline: true,
            ..self
        }
    }

    /// Whether the values of a [`Control::Choice`] are all visible at once instead of in a list
    /// to open.
    pub fn shows_all_options(&self) -> bool {
        matches!(
            self.id,
            FieldId::InputMethod | FieldId::ToneStyle | FieldId::UiStyle
        )
    }

    pub(super) fn enabled_if(self, enabled: bool) -> Self {
        Self { enabled, ..self }
    }
}

/// The fields of `page`.
pub fn fields(page: Page, c: &FormContext<'_>) -> Vec<Field> {
    let mut out: Vec<Field> = c
        .storage_note
        .map(|note| {
            field(
                FieldId::StorageNote,
                Control::Note {
                    text: note.to_owned(),
                },
            )
        })
        .into_iter()
        .collect();
    let typing = &c.settings.input.typing;
    out.extend(match page {
        Page::Typing => typing_fields(c),
        Page::Mode => mode_fields(c),
        Page::Macros => macro_fields(c.macros, typing, c.language),
        Page::General => general_fields(c),
        Page::Floating => floating_fields(c),
        Page::Privacy => privacy_fields(c.privacy, c.language),
    });
    out
}

fn choice<T: PartialEq + Copy>(
    label: TextKey,
    values: &[(T, TextKey)],
    current: T,
    language: UiLanguage,
) -> Control {
    Control::Choice {
        label: text(label, language),
        options: values
            .iter()
            .map(|(_, key)| plain(text(*key, language)))
            .collect(),
        selected: values
            .iter()
            .position(|(v, _)| *v == current)
            .unwrap_or_default(),
    }
}

fn typing_fields(c: &FormContext<'_>) -> Vec<Field> {
    let typing = &c.settings.input.typing;
    let check = |id, key, on| {
        field(
            id,
            Control::Check {
                label: text(key, c.language),
                on,
            },
        )
    };
    let t = |key| text(key, c.language);
    let button = |id, key| field(id, Control::Button { label: t(key) });
    let apps = &c.settings.input.no_capitalize;
    let mut out = vec![
        field(
            FieldId::InputMethod,
            choice(
                TextKey::InputMethod,
                &METHODS,
                typing.input_method,
                c.language,
            ),
        ),
        field(
            FieldId::ToneStyle,
            choice(
                TextKey::ToneStyle,
                &TONE_STYLES,
                typing.tone_style,
                c.language,
            ),
        ),
        field(
            FieldId::OutputCharset,
            choice(
                TextKey::OutputCharset,
                &CHARSETS,
                typing.output_charset,
                c.language,
            ),
        ),
    ];
    let fonts = match typing.output_charset {
        OutputCharset::UnicodePrecomposed => None,
        OutputCharset::Tcvn3 => Some(TextKey::CharsetNoteTcvn3),
        OutputCharset::VniWindows => Some(TextKey::CharsetNoteVni),
    };
    out.extend(fonts.map(|key| {
        let text = t(key).to_owned();
        field(FieldId::CharsetNote, Control::Note { text })
    }));
    out.extend([
        field(
            FieldId::TypingOptions,
            Control::Note {
                text: t(TextKey::TypingOptions).to_owned(),
            },
        ),
        check(FieldId::SpellCheck, TextKey::SpellCheck, typing.spell_check),
        check(
            FieldId::AutoRestore,
            TextKey::AutoRestore,
            typing.auto_restore,
        ),
        check(
            FieldId::AutoCapitalize,
            TextKey::AutoCapitalize,
            typing.auto_capitalize,
        ),
    ]);
    // Only of use together with the option.
    if typing.auto_capitalize {
        out.extend([
            field(
                FieldId::NoCapitalizeApps,
                Control::List {
                    label: t(TextKey::NoCapitalizeApps),
                    items: apps.iter().map(|a| a.as_str().to_owned()).collect(),
                },
            ),
            field(
                FieldId::NoCapitalizeName,
                Control::Edit {
                    label: t(TextKey::NoCapitalizeName),
                    put: Put::default(),
                },
            ),
            button(FieldId::NoCapitalizeAdd, TextKey::NoCapitalizeAdd).beside_previous(),
            button(FieldId::NoCapitalizeRemove, TextKey::GameExceptionRemove)
                .beside_previous()
                .enabled_if(!apps.is_empty()),
        ]);
        out.extend(name_note(c));
    }
    out
}

/// Tells that the last file name typed was refused.
fn name_note(c: &FormContext<'_>) -> Option<Field> {
    c.name_error.then(|| {
        field(
            FieldId::GameExceptionNote,
            Control::Note {
                text: text(TextKey::GameExceptionInvalid, c.language).to_owned(),
            },
        )
    })
}

fn chord_fields(c: &FormContext<'_>) -> Vec<Field> {
    let t = |key| text(key, c.language);
    let current = c.settings.input.toggle_chord;
    let draft = c.chord_draft.or(match current {
        ToggleChord::Custom(s) => Some(s),
        ToggleChord::CtrlShift | ToggleChord::AltZ => None,
    });
    let selected = if draft.is_some() {
        READY_CHORDS.len()
    } else {
        READY_CHORDS
            .iter()
            .position(|r| *r == current)
            .unwrap_or_default()
    };
    let mut out = vec![field(
        FieldId::ToggleChord,
        Control::Choice {
            label: t(TextKey::ToggleChord),
            options: READY_CHORDS
                .iter()
                .map(|r| chord_label(*r))
                .chain(std::iter::once(t(TextKey::ChordCustom).to_owned()))
                .collect(),
            selected,
        },
    )];
    if let Some(shortcut) = draft {
        let check = |id, key, on| field(id, Control::Check { label: t(key), on });
        let keys = chord_keys(shortcut.key);
        out.extend([
            check(
                FieldId::ChordCtrl,
                TextKey::ChordCtrl,
                shortcut.modifiers.ctrl,
            ),
            check(FieldId::ChordAlt, TextKey::ChordAlt, shortcut.modifiers.alt).beside_previous(),
            check(
                FieldId::ChordShift,
                TextKey::ChordShift,
                shortcut.modifiers.shift,
            )
            .beside_previous(),
            field(
                FieldId::ChordKey,
                Control::Choice {
                    label: t(TextKey::ChordKey),
                    selected: keys
                        .iter()
                        .position(|k| *k == shortcut.key)
                        .unwrap_or_default(),
                    options: keys
                        .into_iter()
                        .map(|k| match k {
                            None => t(TextKey::ChordNoKey).to_owned(),
                            Some(ChordKey::Letter(l)) => l.to_string(),
                            Some(ChordKey::Function(n)) => format!("F{n}"),
                        })
                        .collect(),
                },
            )
            .beside_previous(),
            field(
                FieldId::ChordApply,
                Control::Button {
                    label: t(TextKey::ChordApply),
                },
            )
            .beside_previous()
            .enabled_if(shortcut != current.shortcut()),
        ]);
    }
    let note = match c.chord_error {
        Some(reason) => Some(chord_rejection(reason, c.language)),
        None if c.chord_conflict => Some(t(TextKey::ChordLayoutConflict)),
        None => None,
    };
    out.extend(note.map(|n| field(FieldId::ChordNote, Control::Note { text: n.to_owned() })));
    out
}

fn mode_fields(c: &FormContext<'_>) -> Vec<Field> {
    let t = |key| text(key, c.language);
    let input = &c.settings.input;
    let button = |id, key| field(id, Control::Button { label: t(key) });
    let mut out = chord_fields(c);
    out.extend([
        field(
            FieldId::RememberPerApp,
            Control::Check {
                label: t(TextKey::RememberPerApp),
                on: input.remember_per_app,
            },
        ),
        field(
            FieldId::RememberedApps,
            Control::List {
                label: t(TextKey::RememberedApps),
                items: c
                    .remembered
                    .iter()
                    .map(|(app, mode)| remembered_app(app.as_str(), *mode, c.language))
                    .collect(),
            },
        ),
        button(FieldId::ForgetApp, TextKey::ForgetApp).enabled_if(!c.remembered.is_empty()),
        button(FieldId::ForgetAllApps, TextKey::ForgetAllApps)
            .beside_previous()
            .enabled_if(!c.remembered.is_empty()),
        field(
            FieldId::AutoEnglish,
            Control::Check {
                label: t(TextKey::AutoEnglish),
                on: input.auto_english_fullscreen,
            },
        ),
        field(
            FieldId::GameExceptions,
            Control::List {
                label: t(TextKey::GameExceptions),
                items: input
                    .game_exceptions
                    .iter()
                    .map(|a| a.as_str().to_owned())
                    .collect(),
            },
        ),
        field(
            FieldId::GameExceptionName,
            Control::Edit {
                label: t(TextKey::GameExceptionName),
                put: Put::default(),
            },
        ),
        button(FieldId::GameExceptionAdd, TextKey::GameExceptionAdd).beside_previous(),
        button(FieldId::GameExceptionRemove, TextKey::GameExceptionRemove)
            .beside_previous()
            .enabled_if(!input.game_exceptions.is_empty()),
    ]);
    out.extend(name_note(c));
    out
}

fn general_fields(c: &FormContext<'_>) -> Vec<Field> {
    let t = |key| text(key, c.language);
    let mut out = vec![
        field(
            FieldId::Language,
            choice(TextKey::Language, &LANGUAGES, c.language, c.language),
        ),
        field(
            FieldId::UiStyle,
            choice(TextKey::UiStyle, &STYLES, c.settings.style, c.language),
        ),
        field(
            FieldId::DataFolder,
            match c.data_dir {
                Some(dir) => Control::ReadOnly {
                    label: t(TextKey::DataFolder),
                    text: dir.to_owned(),
                },
                None => Control::Note {
                    text: t(TextKey::DataFolderUnknown).to_owned(),
                },
            },
        ),
    ];
    if !c.other_imes.is_empty() {
        out.push(field(
            FieldId::OtherImeNote,
            Control::Note {
                text: other_imes(c.other_imes, c.language),
            },
        ));
    }
    out.extend([
        field(
            FieldId::About,
            Control::Note {
                text: c.about.to_owned(),
            },
        ),
        field(
            FieldId::UpdateNote,
            Control::Note {
                text: update_text::status(c.updates, c.language),
            },
        ),
        field(
            FieldId::UpdateCheck,
            Control::Button {
                label: t(TextKey::UpdateCheck),
            },
        ),
    ]);
    if c.updates == UpdateStatus::OnClick {
        let label = t(TextKey::UpdateDaily);
        out.push(field(FieldId::UpdateDaily, Control::Button { label }).beside_previous());
    }
    out.push(field(
        FieldId::ResetDefaults,
        Control::Button {
            label: t(TextKey::ResetDefaults),
        },
    ));
    out
}

fn floating_fields(c: &FormContext<'_>) -> Vec<Field> {
    let t = |key| text(key, c.language);
    let floating = c.settings.floating;
    let mut out = vec![
        field(
            FieldId::FloatingEnabled,
            Control::Check {
                label: t(TextKey::FloatingEnabled),
                on: floating.enabled,
            },
        ),
        field(
            FieldId::FloatingReset,
            Control::Button {
                label: t(TextKey::FloatingReset),
            },
        )
        .enabled_if(floating.position.is_some()),
        field(
            FieldId::HideHotkey,
            Control::Check {
                label: t(TextKey::HideHotkey),
                on: floating.hide_hotkey,
            },
        ),
    ];
    out.extend(c.hotkey_trouble.map(|trouble| {
        let text = hotkey_trouble(trouble, c.language).to_owned();
        field(FieldId::HideHotkeyNote, Control::Note { text })
    }));
    out.extend([
        field(
            FieldId::WidgetClock,
            Control::Check {
                label: t(TextKey::WidgetClock),
                on: c.settings.utilities.clock,
            },
        ),
        field(
            FieldId::WidgetTimer,
            Control::Check {
                label: t(TextKey::WidgetTimer),
                on: c.settings.utilities.timer,
            },
        )
        .enabled_if(c.settings.utilities.clock),
        field(
            FieldId::FloatingNote,
            Control::Note {
                text: t(TextKey::FloatingNote).to_owned(),
            },
        ),
    ]);
    out
}

/// The look at `index` of its values.
pub fn style_at(index: usize) -> Option<UiStyle> {
    STYLES.get(index).map(|(s, _)| *s)
}

/// The interface language at `index` of the language list.
pub fn language_at(index: usize) -> Option<UiLanguage> {
    LANGUAGES.get(index).map(|(l, _)| *l)
}
