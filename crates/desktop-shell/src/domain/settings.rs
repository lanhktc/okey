//! `UserSettings` aggregate and `DefaultSettingsFactory`.
//!
//! The shape and rules of the typing and input options belong to `typing-engine` and
//! `windows-input-integration`; this module only holds, changes and resets them. No setting grants a permission or changes the system.

use typing_engine::{InputMethod, InputMode, OutputCharset, ToneStyle};
use windows_input_integration::domain::app_id::AppId;
use windows_input_integration::domain::chord::ToggleChord;
use windows_input_integration::domain::options::InputOptions;

use super::floating::{ButtonPosition, FloatingButtonOptions};
use super::language::UiLanguage;
use super::ui_style::UiStyle;

/// Everything the user can set.
///
/// `UserSettings::default()` is the DefaultSettingsFactory: options that exist in UniKey 4.6
/// take its default values, new features are off (BR-defaults, domain model §8.1).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UserSettings {
    /// Interface language; `None` follows Windows.
    pub language: Option<UiLanguage>,
    /// Look of the button and the windows.
    pub style: UiStyle,
    /// Input and typing options. `initial_mode` is the user's last own mode.
    pub input: InputOptions,
    /// Floating button.
    pub floating: FloatingButtonOptions,
    /// What the widget offers besides typing and shortcuts.
    pub utilities: UtilityOptions,
}

/// Utilities in the widget; each can be switched off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UtilityOptions {
    /// Time, date and lunar date in the first line.
    pub clock: bool,
    /// A countdown, set by clicking the time.
    pub timer: bool,
}

impl Default for UtilityOptions {
    fn default() -> Self {
        Self {
            clock: true,
            timer: true,
        }
    }
}

/// Longest list of applications: games that keep their mode, programs without automatic
/// capitals.
pub const MAX_GAME_EXCEPTIONS: usize = 256;

/// Control characters and invisible or direction-changing characters: they would hide or
/// disguise a name on the screen.
pub fn is_disguising(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{00AD}'
                | '\u{034F}'
                | '\u{061C}'
                | '\u{115F}'..='\u{1160}'
                | '\u{180E}'
                | '\u{200B}'..='\u{200F}'
                | '\u{2028}'..='\u{202E}'
                | '\u{2060}'..='\u{206F}'
                | '\u{2800}'
                | '\u{3164}'
                | '\u{FE00}'..='\u{FE0F}'
                | '\u{E0000}'..='\u{E01EF}'
                | '\u{FEFF}'
                | '\u{FFA0}'
        )
}

/// An application named by the user or by a settings file: a plain file name. Characters that
/// would hide or disguise the name on the screen are refused.
pub fn app_from_text(text: &str) -> Option<AppId> {
    if text.contains(is_disguising) {
        return None;
    }
    AppId::from_image_path(text)
}

/// One change made by the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingChange {
    /// Telex or VNI.
    InputMethod(InputMethod),
    /// Character set of the text typed, in every application.
    OutputCharset(OutputCharset),
    /// Old or new tone placement.
    ToneStyle(ToneStyle),
    /// Only transform into valid syllables.
    SpellCheck(bool),
    /// Restore the raw keys of a wrong word.
    AutoRestore(bool),
    /// Capitalize the first letter of a sentence.
    AutoCapitalize(bool),
    /// An application without automatic capitals.
    AddNoCapitalize(AppId),
    /// Undo [`SettingChange::AddNoCapitalize`].
    RemoveNoCapitalize(AppId),
    /// Expand macros.
    Macros(bool),
    /// Expand them in English mode too.
    MacrosInEnglish(bool),
    /// Vietnamese/English toggle chord.
    ToggleChord(ToggleChord),
    /// Remember the mode per application.
    RememberPerApp(bool),
    /// Switch to English in full-screen games.
    AutoEnglishForGames(bool),
    /// A game that keeps its mode.
    AddGameException(AppId),
    /// Undo [`SettingChange::AddGameException`].
    RemoveGameException(AppId),
    /// Interface language.
    Language(UiLanguage),
    /// Look of the button and the windows.
    Style(UiStyle),
    /// Show the floating button.
    FloatingButton(bool),
    /// Place of the floating button; `None`: the default one.
    ButtonPosition(Option<ButtonPosition>),
    /// Let `HIDE_HOTKEY` put the floating button and the widget away.
    HideHotkey(bool),
    /// Show the time and the dates in the widget.
    WidgetClock(bool),
    /// Offer the countdown.
    WidgetTimer(bool),
}

impl UserSettings {
    /// A copy with one change applied (not validated yet).
    pub fn with(&self, change: SettingChange) -> Self {
        let mut next = self.clone();
        let input = &mut next.input;
        match change {
            SettingChange::InputMethod(v) => input.typing.input_method = v,
            SettingChange::OutputCharset(v) => input.typing.output_charset = v,
            SettingChange::ToneStyle(v) => input.typing.tone_style = v,
            SettingChange::SpellCheck(v) => input.typing.spell_check = v,
            SettingChange::AutoRestore(v) => input.typing.auto_restore = v,
            SettingChange::AutoCapitalize(v) => input.typing.auto_capitalize = v,
            SettingChange::AddNoCapitalize(app) => {
                if !input.is_without_capitals(&app)
                    && input.no_capitalize.len() < MAX_GAME_EXCEPTIONS
                {
                    input.no_capitalize.push(app);
                }
            }
            SettingChange::RemoveNoCapitalize(app) => {
                input.no_capitalize.retain(|a| a != &app);
            }
            SettingChange::Macros(v) => {
                input.typing.macros = v;
                // The engine refuses the second option without the first.
                input.typing.macros_in_english &= v;
            }
            SettingChange::MacrosInEnglish(v) => input.typing.macros_in_english = v,
            SettingChange::ToggleChord(v) => input.toggle_chord = v,
            SettingChange::RememberPerApp(v) => input.remember_per_app = v,
            SettingChange::AutoEnglishForGames(v) => input.auto_english_fullscreen = v,
            SettingChange::AddGameException(app) => {
                if !input.is_game_exception(&app)
                    && input.game_exceptions.len() < MAX_GAME_EXCEPTIONS
                {
                    input.game_exceptions.push(app);
                }
            }
            SettingChange::RemoveGameException(app) => {
                input.game_exceptions.retain(|a| a != &app);
            }
            SettingChange::Language(v) => next.language = Some(v),
            SettingChange::Style(v) => next.style = v,
            SettingChange::FloatingButton(v) => next.floating.enabled = v,
            SettingChange::ButtonPosition(v) => next.floating.position = v,
            SettingChange::HideHotkey(v) => next.floating.hide_hotkey = v,
            SettingChange::WidgetClock(v) => next.utilities.clock = v,
            SettingChange::WidgetTimer(v) => next.utilities.timer = v,
        }
        next
    }

    /// A copy starting in `mode` next time.
    pub fn with_last_mode(&self, mode: InputMode) -> Self {
        let mut next = self.clone();
        next.input.initial_mode = mode;
        next
    }

    /// Default settings, keeping the current mode: it is what the user is doing, not an
    /// option they set.
    pub fn reset(&self) -> Self {
        Self::default().with_last_mode(self.input.initial_mode)
    }

    /// Interface language in effect: the chosen one, or the default.
    pub fn effective_language(&self) -> UiLanguage {
        self.language.unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str) -> AppId {
        AppId::from_image_path(name).unwrap()
    }

    #[test]
    fn every_change_touches_only_its_own_option() {
        let s = UserSettings::default();
        assert_eq!(
            s.with(SettingChange::InputMethod(InputMethod::Vni))
                .input
                .typing
                .input_method,
            InputMethod::Vni
        );
        let changes = [
            SettingChange::InputMethod(InputMethod::Vni),
            SettingChange::ToneStyle(ToneStyle::New),
            SettingChange::SpellCheck(false),
            SettingChange::AutoRestore(false),
            SettingChange::AutoCapitalize(true),
            SettingChange::AddNoCapitalize(app("a.exe")),
            SettingChange::RemoveNoCapitalize(app("code.exe")),
            SettingChange::Macros(true),
            SettingChange::ToggleChord(ToggleChord::AltZ),
            SettingChange::RememberPerApp(true),
            SettingChange::AutoEnglishForGames(true),
            SettingChange::AddGameException(app("a.exe")),
            SettingChange::Language(UiLanguage::English),
            SettingChange::Style(UiStyle::Pencil),
            SettingChange::FloatingButton(false),
            SettingChange::ButtonPosition(Some(ButtonPosition {
                screen: 1,
                x: 2,
                y: 3,
            })),
            SettingChange::HideHotkey(false),
            SettingChange::WidgetClock(false),
            SettingChange::WidgetTimer(false),
        ];
        let mut seen = vec![s.clone()];
        for change in changes {
            let next = s.with(change);
            assert!(!seen.contains(&next));
            seen.push(next);
        }
    }

    #[test]
    fn game_exceptions_are_unique_and_removable() {
        let add = || SettingChange::AddGameException(app("a.exe"));
        let s = UserSettings::default().with(add()).with(add());
        assert_eq!(s.input.game_exceptions, [app("a.exe")]);
        let s = s.with(SettingChange::RemoveGameException(app("a.exe")));
        assert_eq!(s, UserSettings::default());
    }

    #[test]
    fn names_that_hide_something_are_refused() {
        assert_eq!(
            app_from_text(r"C:\Games\Đua xe.exe"),
            Some(app("đua xe.exe"))
        );
        for bad in ["a\0.exe", "a\n.exe", "txt.\u{202E}exe", "a\u{200B}.exe", ""] {
            assert_eq!(app_from_text(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn the_list_of_games_has_a_limit() {
        let full = (0..MAX_GAME_EXCEPTIONS + 5).fold(UserSettings::default(), |s, i| {
            s.with(SettingChange::AddGameException(app(&format!("{i}.exe"))))
        });
        assert_eq!(full.input.game_exceptions.len(), MAX_GAME_EXCEPTIONS);
    }

    #[test]
    fn reset_keeps_only_the_current_mode() {
        let s = UserSettings::default()
            .with(SettingChange::Language(UiLanguage::English))
            .with(SettingChange::RememberPerApp(true))
            .with_last_mode(InputMode::English)
            .reset();
        assert_eq!(
            s,
            UserSettings::default().with_last_mode(InputMode::English)
        );
        assert_eq!(s.effective_language(), UiLanguage::Vietnamese);
    }
}
