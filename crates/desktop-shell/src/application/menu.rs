//! Tray menu as data: entries, marks and commands. Parts that do not exist yet have
//! no entry at all.

use typing_engine::{InputMethod, InputMode, OutputCharset, ToneStyle};

use super::settings_form::CHARSETS;
use super::text::{TextKey, text};
use crate::domain::language::UiLanguage;
use crate::domain::settings::UserSettings;

/// What choosing an entry does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MenuCommand {
    /// Use this mode in the application being typed in.
    SetMode(InputMode),
    /// Telex or VNI.
    SetInputMethod(InputMethod),
    /// Character set of the text typed.
    SetCharset(OutputCharset),
    /// Old or new tone placement.
    SetToneStyle(ToneStyle),
    /// Turn spell check on or off.
    SetSpellCheck(bool),
    /// Open the widget.
    OpenWidget,
    /// Show or hide the floating button.
    ShowFloatingButton(bool),
    /// Try to receive keys again.
    Retry,
    /// Open the window that converts text.
    OpenTextTools,
    /// Open the settings window.
    OpenSettings,
    /// Open the settings window on the page about permissions.
    OpenPrivacy,
    /// Look for a new version now.
    CheckForUpdates,
    /// Leave OKey.
    Exit,
}

/// Mark in front of an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mark {
    /// Not an option.
    None,
    /// On/off option.
    Check(bool),
    /// One of several values.
    Radio(bool),
}

/// One entry of a menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuEntry {
    /// A command.
    Item {
        /// Label with its access key.
        label: &'static str,
        /// Mark.
        mark: Mark,
        /// Command.
        command: MenuCommand,
    },
    /// A submenu.
    Submenu {
        /// Label with its access key.
        label: &'static str,
        /// Entries.
        entries: Vec<MenuEntry>,
    },
    /// A line.
    Separator,
}

/// The tray menu for the current state; `button`: the user has the floating button on the screen.
pub fn tray_menu(
    settings: &UserSettings,
    button: bool,
    mode: InputMode,
    can_retry: bool,
    language: UiLanguage,
) -> Vec<MenuEntry> {
    let item = |key, mark, command| MenuEntry::Item {
        label: text(key, language),
        mark,
        command,
    };
    let typing = &settings.input.typing;
    let radio_mode =
        |key, value| item(key, Mark::Radio(mode == value), MenuCommand::SetMode(value));
    let radio_method = |key, value| {
        item(
            key,
            Mark::Radio(typing.input_method == value),
            MenuCommand::SetInputMethod(value),
        )
    };
    let radio_charset = |(value, key): &(OutputCharset, TextKey)| {
        item(
            *key,
            Mark::Radio(typing.output_charset == *value),
            MenuCommand::SetCharset(*value),
        )
    };
    let radio_tone = |key, value| {
        item(
            key,
            Mark::Radio(typing.tone_style == value),
            MenuCommand::SetToneStyle(value),
        )
    };
    let mut entries = Vec::new();
    if can_retry {
        entries.push(item(TextKey::MenuRetry, Mark::None, MenuCommand::Retry));
        entries.push(MenuEntry::Separator);
    }
    entries.extend([
        item(TextKey::MenuWidget, Mark::None, MenuCommand::OpenWidget),
        item(
            TextKey::MenuFloatingButton,
            Mark::Check(button),
            MenuCommand::ShowFloatingButton(!button),
        ),
        MenuEntry::Separator,
        radio_mode(TextKey::MenuVietnamese, InputMode::Vietnamese),
        radio_mode(TextKey::MenuEnglish, InputMode::English),
        MenuEntry::Separator,
        MenuEntry::Submenu {
            label: text(TextKey::MenuInputMethod, language),
            entries: vec![
                radio_method(TextKey::MethodTelex, InputMethod::Telex),
                radio_method(TextKey::MethodVni, InputMethod::Vni),
            ],
        },
        MenuEntry::Submenu {
            label: text(TextKey::MenuCharset, language),
            entries: CHARSETS.iter().map(radio_charset).collect(),
        },
        MenuEntry::Submenu {
            label: text(TextKey::MenuToneStyle, language),
            entries: vec![
                radio_tone(TextKey::ToneOld, ToneStyle::Old),
                radio_tone(TextKey::ToneNew, ToneStyle::New),
            ],
        },
        item(
            TextKey::MenuSpellCheck,
            Mark::Check(typing.spell_check),
            MenuCommand::SetSpellCheck(!typing.spell_check),
        ),
        MenuEntry::Separator,
        item(
            TextKey::MenuTextTools,
            Mark::None,
            MenuCommand::OpenTextTools,
        ),
        item(TextKey::MenuSettings, Mark::None, MenuCommand::OpenSettings),
        item(TextKey::MenuPrivacy, Mark::None, MenuCommand::OpenPrivacy),
        item(
            TextKey::MenuUpdate,
            Mark::None,
            MenuCommand::CheckForUpdates,
        ),
        item(TextKey::MenuExit, Mark::None, MenuCommand::Exit),
    ]);
    entries
}
