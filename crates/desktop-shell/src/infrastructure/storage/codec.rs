//! TOML ↔ domain values. A file is input that cannot be trusted: every entry is read on its
//! own, and an entry OKey does not understand falls back to its default without affecting the
//! others.

use toml::{Table, Value};
use typing_engine::{InputMethod, InputMode, OutputCharset, ToneStyle};
use windows_input_integration::domain::app_id::AppId;

use crate::application::launching::{kind_from_word, kind_word};
use crate::application::ports::ModeMemory;
use crate::application::settings_service::restored;
use crate::domain::chord_text::{chord_from_text, chord_to_text};
use crate::domain::floating::{ButtonPosition, SCALE};
use crate::domain::language::UiLanguage;
use crate::domain::launcher::{AppShortcut, BOARD_CAPACITY, LauncherBoard};
use crate::domain::macro_catalog::MacroCatalog;
use crate::domain::settings::{MAX_GAME_EXCEPTIONS, SettingChange, UserSettings, app_from_text};
use crate::domain::shortcut::{IconSource, ShortcutLabel, ShortcutTarget};
use crate::domain::ui_style::UiStyle;

/// Version of the file layout. A file with a higher number is never overwritten.
pub(super) const SCHEMA: i64 = 1;

/// Content of a file that was understood.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decoded<T> {
    /// Value.
    pub value: T,
    /// Whether some entries were not understood and use their defaults.
    pub some_reset: bool,
}

/// Why a file as a whole was not understood.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum DecodeError {
    /// Not a TOML text.
    #[error("the file is damaged")]
    Damaged,
    /// Written by a newer OKey.
    #[error("the file comes from a newer version")]
    Newer,
}

/// A table being read; remembers whether something in it was not understood.
struct Reader<'a> {
    table: &'a Table,
    some_reset: bool,
}

impl<'a> Reader<'a> {
    fn new(table: &'a Table) -> Self {
        Self {
            table,
            some_reset: false,
        }
    }

    /// The entry `key` converted by `f`. Absent → `None` silently (default); present but not
    /// understood → `None`, remembered.
    fn get<T>(&mut self, key: &str, f: impl FnOnce(&'a Value) -> Option<T>) -> Option<T> {
        let value = f(self.table.get(key)?);
        self.some_reset |= value.is_none();
        value
    }

    fn word<T>(&mut self, key: &str, f: impl FnOnce(&str) -> Option<T>) -> Option<T> {
        self.get(key, |v| f(v.as_str()?))
    }

    fn flag(&mut self, key: &str) -> Option<bool> {
        self.get(key, Value::as_bool)
    }
}

/// Deepest nesting of brackets accepted; OKey itself writes one level.
const MAX_BRACKET_DEPTH: usize = 4;

/// Most values and brackets accepted outside of texts: 10,000 macros need 30,000.
const MAX_SIGNS: usize = 100_000;

/// Whether the text nests deeper than any settings file needs, or uses multi-line strings.
///
/// WHY: the TOML reader is recursive. A few kilobytes of nested inline tables with long dotted
/// keys overflow the stack, and OKey would then never start again. A file of millions of tiny
/// values would take seconds and hundreds of megabytes at every start.
fn is_suspicious(text: &str) -> bool {
    let mut depth = 0_usize;
    let mut signs = 0_usize;
    text.lines().any(|line| {
        let mut quote = None;
        let mut escaped = false;
        for (at, c) in line.char_indices() {
            match quote {
                Some(q) => {
                    if !escaped && c == q {
                        quote = None;
                    }
                    escaped = q == '"' && c == '\\' && !escaped;
                }
                None => match c {
                    ',' => signs += 1,
                    '#' => break,
                    '"' | '\'' => {
                        let rest = line.get(at..).unwrap_or("");
                        if rest.starts_with("\"\"\"") || rest.starts_with("'''") {
                            return true;
                        }
                        quote = Some(c);
                    }
                    '[' | '{' => {
                        depth += 1;
                        signs += 1;
                    }
                    ']' | '}' => depth = depth.saturating_sub(1),
                    _ => {}
                },
            }
            if depth > MAX_BRACKET_DEPTH || signs > MAX_SIGNS {
                return true;
            }
        }
        false
    })
}

pub(super) fn parse(bytes: &[u8]) -> Result<Table, DecodeError> {
    // WHY: Notepad may save a byte order mark, which TOML does not allow.
    let text = std::str::from_utf8(bytes).map_err(|_| DecodeError::Damaged)?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    if is_suspicious(text) {
        return Err(DecodeError::Damaged);
    }
    let table: Table = text.parse().map_err(|_| DecodeError::Damaged)?;
    match table.get("schema").and_then(Value::as_integer) {
        Some(n) if n > SCHEMA => Err(DecodeError::Newer),
        _ => Ok(table),
    }
}

fn mode_word(mode: InputMode) -> &'static str {
    match mode {
        InputMode::Vietnamese => "vi",
        InputMode::English => "en",
    }
}

fn mode_from_word(word: &str) -> Option<InputMode> {
    match word {
        "vi" => Some(InputMode::Vietnamese),
        "en" => Some(InputMode::English),
        _ => None,
    }
}

/// Reads `settings.toml`. Every option goes through the same validation as a change made in
/// the settings window.
///
/// # Errors
///
/// [`DecodeError`].
pub fn decode_settings(bytes: &[u8]) -> Result<Decoded<UserSettings>, DecodeError> {
    let table = parse(bytes)?;
    let empty = Table::new();
    let mut top = Reader::new(&table);
    let mut changes = Vec::new();
    changes.extend(top.word("language", |w| match w {
        "vi" => Some(SettingChange::Language(UiLanguage::Vietnamese)),
        "en" => Some(SettingChange::Language(UiLanguage::English)),
        _ => None,
    }));
    changes.extend(top.word("look", |w| match w {
        "default" => Some(SettingChange::Style(UiStyle::Standard)),
        "pencil" => Some(SettingChange::Style(UiStyle::Pencil)),
        _ => None,
    }));
    let last_mode = top.word("last_mode", mode_from_word);
    let typing = top.get("typing", Value::as_table).unwrap_or(&empty);
    let mode = top.get("mode", Value::as_table).unwrap_or(&empty);
    let floating = top.get("floating", Value::as_table).unwrap_or(&empty);
    let widget = top.get("widget", Value::as_table).unwrap_or(&empty);

    let mut typing = Reader::new(typing);
    changes.extend(typing.word("input_method", |w| match w {
        "telex" => Some(SettingChange::InputMethod(InputMethod::Telex)),
        "vni" => Some(SettingChange::InputMethod(InputMethod::Vni)),
        _ => None,
    }));
    changes.extend(typing.word("charset", |w| match w {
        "unicode" => Some(SettingChange::OutputCharset(
            OutputCharset::UnicodePrecomposed,
        )),
        "tcvn3" => Some(SettingChange::OutputCharset(OutputCharset::Tcvn3)),
        "vni-windows" => Some(SettingChange::OutputCharset(OutputCharset::VniWindows)),
        _ => None,
    }));
    changes.extend(typing.word("tone_style", |w| match w {
        "old" => Some(SettingChange::ToneStyle(ToneStyle::Old)),
        "new" => Some(SettingChange::ToneStyle(ToneStyle::New)),
        _ => None,
    }));
    changes.extend(typing.flag("spell_check").map(SettingChange::SpellCheck));
    changes.extend(typing.flag("auto_restore").map(SettingChange::AutoRestore));
    changes.extend(
        typing
            .flag("auto_capitalize")
            .map(SettingChange::AutoCapitalize),
    );
    changes.extend(typing.flag("macros").map(SettingChange::Macros));
    changes.extend(
        typing
            .flag("macros_in_english")
            .map(SettingChange::MacrosInEnglish),
    );
    let mut some_reset = false;
    let without_capitals = typing.get("no_capitalize", Value::as_array);
    let has_own_list = without_capitals.is_some();
    let names = apps(without_capitals, &mut some_reset);
    changes.extend(names.into_iter().map(SettingChange::AddNoCapitalize));

    let mut mode = Reader::new(mode);
    changes.extend(
        mode.word("toggle_chord", chord_from_text)
            .map(SettingChange::ToggleChord),
    );
    changes.extend(
        mode.flag("remember_per_app")
            .map(SettingChange::RememberPerApp),
    );
    changes.extend(
        mode.flag("auto_english_fullscreen")
            .map(SettingChange::AutoEnglishForGames),
    );
    let games = apps(
        mode.get("game_exceptions", Value::as_array),
        &mut some_reset,
    );
    changes.extend(games.into_iter().map(SettingChange::AddGameException));
    let mut floating = Reader::new(floating);
    changes.extend(floating.flag("enabled").map(SettingChange::FloatingButton));
    changes.extend(
        floating
            .get("position", position)
            .map(|p| SettingChange::ButtonPosition(Some(p))),
    );
    changes.extend(floating.flag("hide_hotkey").map(SettingChange::HideHotkey));
    let mut widget = Reader::new(widget);
    changes.extend(widget.flag("clock").map(SettingChange::WidgetClock));
    changes.extend(widget.flag("timer").map(SettingChange::WidgetTimer));
    some_reset |= [top, typing, mode, floating, widget]
        .iter()
        .any(|part| part.some_reset);

    let mut settings = UserSettings::default();
    if has_own_list {
        settings.input.no_capitalize.clear();
    }
    for change in changes {
        match restored(&settings, change) {
            Ok(next) => settings = next,
            Err(_) => some_reset = true,
        }
    }
    if let Some(mode) = last_mode {
        settings = settings.with_last_mode(mode);
    }
    Ok(Decoded {
        value: settings,
        some_reset,
    })
}

/// A list of applications; names that are none are left out.
fn apps(names: Option<&Vec<Value>>, some_reset: &mut bool) -> Vec<AppId> {
    let names = names.map_or(&[][..], Vec::as_slice);
    *some_reset |= names.len() > MAX_GAME_EXCEPTIONS;
    let mut out = Vec::new();
    for name in names.iter().take(MAX_GAME_EXCEPTIONS) {
        match name.as_str().and_then(app_from_text) {
            Some(app) => out.push(app),
            None => *some_reset = true,
        }
    }
    out
}

/// `[screen, x, y]`.
fn position(value: &Value) -> Option<ButtonPosition> {
    let number = |v: &Value| u16::try_from(v.as_integer()?).ok();
    match value.as_array()?.as_slice() {
        [screen, x, y] => Some(ButtonPosition {
            screen: number(screen)?,
            x: number(x).filter(|x| *x <= SCALE)?,
            y: number(y).filter(|y| *y <= SCALE)?,
        }),
        _ => None,
    }
}

/// A one-line TOML string: the only form [`is_suspicious`] lets through.
fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Text of `settings.toml`: a fixed order and a short explanation, because people read it.
pub fn encode_settings(settings: &UserSettings) -> String {
    let input = &settings.input;
    let typing = &input.typing;
    let method = match typing.input_method {
        InputMethod::Telex => "telex",
        InputMethod::Vni => "vni",
    };
    let charset = match typing.output_charset {
        OutputCharset::UnicodePrecomposed => "unicode",
        OutputCharset::Tcvn3 => "tcvn3",
        OutputCharset::VniWindows => "vni-windows",
    };
    let tone = match typing.tone_style {
        ToneStyle::Old => "old",
        ToneStyle::New => "new",
    };
    let language = match settings.language {
        Some(UiLanguage::Vietnamese) => "language = \"vi\"\n",
        Some(UiLanguage::English) => "language = \"en\"\n",
        None => "# language = \"vi\" | \"en\"  (absent: follows Windows)\n",
    };
    let look = match settings.style {
        UiStyle::Standard => "default",
        UiStyle::Pencil => "pencil",
    };
    // Screen number, then the place on it from 0 to 10000.
    let place = settings.floating.position.map_or(String::new(), |p| {
        format!("position = [{}, {}, {}]\n", p.screen, p.x, p.y)
    });
    let names = |apps: &[AppId]| {
        let names: Vec<_> = apps.iter().map(|a| quoted(a.as_str())).collect();
        names.join(", ")
    };
    format!(
        "# OKey settings. OKey rewrites this file; edit it only while OKey is closed.\n\
         schema = {SCHEMA}\n\
         {language}\
         look = \"{look}\"\n\
         last_mode = \"{last_mode}\"\n\
         \n\
         [typing]\n\
         input_method = \"{method}\"\n\
         charset = \"{charset}\"\n\
         tone_style = \"{tone}\"\n\
         spell_check = {spell}\n\
         auto_restore = {restore}\n\
         auto_capitalize = {capitals}\n\
         no_capitalize = [{no_capitals}]\n\
         macros = {macros}\n\
         macros_in_english = {macros_in_english}\n\
         \n\
         [mode]\n\
         toggle_chord = {chord}\n\
         remember_per_app = {remember}\n\
         auto_english_fullscreen = {auto_english}\n\
         game_exceptions = [{games}]\n\
         \n\
         [floating]\n\
         enabled = {button}\n\
         {place}\
         hide_hotkey = {hide}\n\
         \n\
         [widget]\n\
         clock = {clock}\n\
         timer = {timer}\n",
        clock = settings.utilities.clock,
        timer = settings.utilities.timer,
        button = settings.floating.enabled,
        hide = settings.floating.hide_hotkey,
        last_mode = mode_word(input.initial_mode),
        spell = typing.spell_check,
        restore = typing.auto_restore,
        capitals = typing.auto_capitalize,
        no_capitals = names(&input.no_capitalize),
        macros = typing.macros,
        macros_in_english = typing.macros_in_english,
        games = names(&input.game_exceptions),
        chord = quoted(&chord_to_text(input.toggle_chord)),
        remember = input.remember_per_app,
        auto_english = input.auto_english_fullscreen,
    )
}

/// Reads `app-modes.toml`.
///
/// # Errors
///
/// [`DecodeError`].
pub fn decode_modes(bytes: &[u8]) -> Result<Decoded<ModeMemory>, DecodeError> {
    let table = parse(bytes)?;
    let mut top = Reader::new(&table);
    let mut value = Vec::new();
    let mut some_reset = false;
    for entry in top.get("app", Value::as_array).into_iter().flatten() {
        let read = || {
            let app = app_from_text(entry.get("name")?.as_str()?)?;
            Some((app, mode_from_word(entry.get("mode")?.as_str()?)?))
        };
        match read() {
            Some(item) => value.push(item),
            None => some_reset = true,
        }
    }
    Ok(Decoded {
        value,
        some_reset: some_reset || top.some_reset,
    })
}

/// Text of `app-modes.toml`: file names and modes, nothing else.
pub fn encode_modes(memory: &[(AppId, InputMode)]) -> String {
    let mut out = format!(
        "# Mode last used in each application, least recently used first.\nschema = {SCHEMA}\n"
    );
    for (app, mode) in memory {
        out.push_str(&format!(
            "\n[[app]]\nname = {}\nmode = \"{}\"\n",
            quoted(app.as_str()),
            mode_word(*mode)
        ));
    }
    out
}

/// Reads `macros.toml`. The engine checks every macro again: another program may have edited
/// the file.
///
/// # Errors
///
/// [`DecodeError`].
pub fn decode_macros(bytes: &[u8]) -> Result<Decoded<MacroCatalog>, DecodeError> {
    let table = parse(bytes)?;
    let mut top = Reader::new(&table);
    let entries = top.get("macros", Value::as_array);
    let entries = entries.map_or(&[][..], Vec::as_slice);
    let pairs = entries
        .iter()
        .filter_map(|e| match e.as_array()?.as_slice() {
            [key, content] => Some((key.as_str()?, content.as_str()?)),
            _ => None,
        });
    let (value, _counted_below) = MacroCatalog::from_file(pairs);
    Ok(Decoded {
        some_reset: top.some_reset || value.entries().len() < entries.len(),
        value,
    })
}

/// Text of `macros.toml`: one macro per line.
pub fn encode_macros(catalog: &MacroCatalog) -> String {
    let mut out = format!(
        "# Macros: what you type, and what replaces it. Do not keep passwords here.\n\
         schema = {SCHEMA}\nmacros = [\n"
    );
    for entry in catalog.entries() {
        let (key, content) = (quoted(entry.key()), quoted(entry.content()));
        out.push_str(&format!("  [{key}, {content}],\n"));
    }
    out.push_str("]\n");
    out
}

/// Reads `launcher.toml`. Every shortcut goes through the same classification as a dropped
/// item: another program may have edited the file.
///
/// # Errors
///
/// [`DecodeError`].
pub fn decode_launcher(bytes: &[u8]) -> Result<Decoded<LauncherBoard>, DecodeError> {
    let table = parse(bytes)?;
    let mut top = Reader::new(&table);
    let mut value = LauncherBoard::default();
    let mut some_reset = false;
    let entries = top.get("shortcut", Value::as_array);
    for (i, entry) in entries.into_iter().flatten().enumerate() {
        if i >= BOARD_CAPACITY {
            some_reset = true;
            break;
        }
        some_reset |= decode_shortcut(entry, &mut value).is_none();
    }
    Ok(Decoded {
        value,
        some_reset: some_reset || top.some_reset,
    })
}

fn decode_shortcut(entry: &Value, board: &mut LauncherBoard) -> Option<()> {
    let word = |key| entry.get(key).and_then(Value::as_str);
    let kind = kind_from_word(word("kind")?)?;
    let target = ShortcutTarget::of_kind(kind, word("target")?).ok()?;
    let label = word("name").and_then(ShortcutLabel::new);
    let index = entry.get("icon_index").and_then(Value::as_integer);
    let index = i32::try_from(index.unwrap_or(0)).unwrap_or(0);
    let icon = word("icon").and_then(|file| IconSource::new(file, index));
    board.add(target, label, icon).ok().map(|_id| ())
}

/// Text of `launcher.toml`: targets, names and where the pictures come from.
pub fn encode_launcher(board: &LauncherBoard) -> String {
    let mut out = format!("# Shortcuts of the widget, in order.\nschema = {SCHEMA}\n");
    board
        .shortcuts()
        .iter()
        .for_each(|s| encode_shortcut(s, &mut out));
    out
}

fn encode_shortcut(s: &AppShortcut, out: &mut String) {
    out.push_str(&format!(
        "\n[[shortcut]]\nkind = \"{}\"\ntarget = {}\nname = {}\n",
        kind_word(s.target.kind()),
        quoted(s.target.location()),
        quoted(s.label.as_str()),
    ));
    if let Some(icon) = &s.icon {
        out.push_str(&format!(
            "icon = {}\nicon_index = {}\n",
            quoted(icon.file()),
            icon.index()
        ));
    }
}
