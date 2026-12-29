//! Options supplied by desktop-shell.

use typing_engine::{InputMode, TypingOptions};

use super::app_id::AppId;
use super::chord::ToggleChord;

/// Options of the input integration (validated by `InputCoordinatorFactory`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputOptions {
    /// Vietnamese/English toggle chord.
    pub toggle_chord: ToggleChord,
    /// Remember the mode per application.
    pub remember_per_app: bool,
    /// Switch to English for full-screen games.
    /// Off by default: UniKey has no such option (BR-defaults).
    pub auto_english_fullscreen: bool,
    /// Mode at start: the user's last own choice, persisted by desktop-shell. Vietnamese on first run.
    pub initial_mode: InputMode,
    /// Full-screen applications that keep their mode (not treated as games).
    pub game_exceptions: Vec<AppId>,
    /// Applications without automatic capitals.
    pub no_capitalize: Vec<AppId>,
    /// Options of the typing engine. Its `mode` field is ignored: the coordinator owns the mode.
    pub typing: TypingOptions,
}

/// Editors for code and command lines: a capital after a dot or a new line is wrong there.
const WITHOUT_CAPITALS: [&str; 22] = [
    "code.exe",
    "cursor.exe",
    "devenv.exe",
    "idea64.exe",
    "pycharm64.exe",
    "webstorm64.exe",
    "phpstorm64.exe",
    "rider64.exe",
    "clion64.exe",
    "goland64.exe",
    "rubymine64.exe",
    "rustrover64.exe",
    "datagrip64.exe",
    "dataspell64.exe",
    "studio64.exe",
    "notepad++.exe",
    "sublime_text.exe",
    "windowsterminal.exe",
    "powershell.exe",
    "pwsh.exe",
    "cmd.exe",
    "conhost.exe",
];

/// The list a new user starts with.
pub fn default_without_capitals() -> Vec<AppId> {
    let names = WITHOUT_CAPITALS.into_iter();
    names.filter_map(AppId::from_image_path).collect()
}

impl Default for InputOptions {
    fn default() -> Self {
        Self {
            toggle_chord: ToggleChord::CtrlShift,
            remember_per_app: false,
            auto_english_fullscreen: false,
            initial_mode: InputMode::Vietnamese,
            game_exceptions: Vec::new(),
            no_capitalize: default_without_capitals(),
            typing: TypingOptions::default(),
        }
    }
}

impl InputOptions {
    /// Whether `app` is in the game exception list.
    pub fn is_game_exception(&self, app: &AppId) -> bool {
        self.game_exceptions.contains(app)
    }

    /// Whether no automatic capitals are wanted in `app`.
    pub fn is_without_capitals(&self, app: &AppId) -> bool {
        self.no_capitalize.contains(app)
    }

    /// Engine options with the given mode.
    pub fn typing_with_mode(&self, mode: InputMode) -> TypingOptions {
        TypingOptions {
            mode,
            ..self.typing
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_helpers() {
        let mut o = InputOptions::default();
        assert_eq!(o.initial_mode, InputMode::Vietnamese);
        assert!(
            !o.auto_english_fullscreen,
            "new features are off by default (BR-defaults)"
        );
        assert!(!o.remember_per_app);
        let game = AppId::from_image_path("game.exe").unwrap();
        assert!(!o.is_game_exception(&game));
        o.game_exceptions.push(game.clone());
        assert!(o.is_game_exception(&game));
        assert_eq!(
            o.typing_with_mode(InputMode::English).mode,
            InputMode::English
        );
    }
}
