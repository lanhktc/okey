//! `ShellApp`: everything OKey decides after start — events and commands in, view models and
//! effects out (logical design §3, unidirectional state). Owned by the UI thread.

use ads_licensing::application::service::AdsLicensing;
use ads_licensing::domain::ad::{AdDecision, AdView};
use ads_licensing::domain::placement::{Language as AdLanguage, Placement};
use privacy_permissions::application::center::{Parts as PrivacyParts, PrivacyCenter};
use typing_engine::InputMode;
use windows_input_integration::application::{OptionsRejected, StartConfig};
use windows_input_integration::domain::app_id::AppId;
use windows_input_integration::domain::chord::{ChordRejection, Shortcut};
use windows_input_integration::domain::context::Fullscreen;
use windows_input_integration::domain::events::InputEvent;
use windows_input_integration::domain::memory::AppModeMemory;
use windows_input_integration::domain::mode::flip;

mod crash_part;
mod effect;
mod hide_part;
mod macro_part;
mod privacy_part;
mod removal_part;
mod timer_part;
mod update_part;
mod widget_part;

use self::crash_part::CrashPart;
pub use self::effect::{Effect, Question};
use self::hide_part::HidePart;
use self::macro_part::MacroPart;
use self::privacy_part::PrivacyPart;
use self::removal_part::Removal;
use self::update_part::UpdatePart;
pub use self::widget_part::ButtonView;
use self::widget_part::OpenWidget;
use super::countdown::Countdown;
use super::errors::SaveError;
use super::menu::{MenuCommand, MenuEntry, tray_menu};
use super::ports::{
    CrashStore, DataFolder, InputControl, InputStarter, LauncherStore, LoadNotice, MacroStore,
    ModeMemoryStore, SettingsStore,
};
use super::settings_form::{
    CHARSETS, Field, FieldId, FieldInput, FormContext, METHODS, Page, READY_CHORDS, TONE_STYLES,
    chord_keys, fields, language_at, style_at,
};
use super::settings_service::changed;
use super::stopwatch::StopwatchSet;
use super::text::{self, TextKey};
use super::updates::Updates;
use crate::domain::chord_text::chord_from_shortcut;
use crate::domain::language::UiLanguage;
use crate::domain::launcher::{LauncherBoard, ShortcutId};
use crate::domain::other_ime::detect_other_imes;
use crate::domain::settings::{SettingChange, UserSettings, app_from_text};
use crate::domain::tray::{TaskbarTheme, TrayIcon, TrayProjection, TrayStatus};
use crate::domain::ui_style::UiStyle;

/// Quiet time before the last mode and the remembered modes are written.
pub const SAVE_DELAY_MS: u32 = 2_000;

/// Adapters and facts [`ShellApp`] is built from.
pub struct ShellParts {
    /// Settings file.
    pub settings: Box<dyn SettingsStore>,
    /// Remembered modes file.
    pub modes: Box<dyn ModeMemoryStore>,
    /// Shortcut file.
    pub launcher: Box<dyn LauncherStore>,
    /// Macro file.
    pub macros: Box<dyn MacroStore>,
    /// The folder with all of them.
    pub data: Box<dyn DataFolder>,
    /// Note about a failure of an earlier run.
    pub crash: Box<dyn CrashStore>,
    /// Input integration.
    pub input: Box<dyn InputStarter>,
    /// Sponsor content.
    pub ads: AdsLicensing,
    /// Facts about this machine.
    pub system: SystemFacts,
}

/// Facts read once from the machine (the theme may change later).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemFacts {
    /// Taskbar background.
    pub theme: TaskbarTheme,
    /// Folder of the settings files, to show; `None` when unknown.
    pub data_dir: Option<String>,
    /// Folder of the program, to show; `None` when unknown.
    pub program_dir: Option<String>,
    /// Product version.
    pub version: &'static str,
    /// The user started OKey with raised (administrator) rights.
    pub elevated: bool,
}

/// Tray icon and tooltip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayView {
    /// Picture.
    pub icon: TrayIcon,
    /// Tooltip.
    pub tooltip: String,
}

/// The settings window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsView {
    /// Window title.
    pub title: &'static str,
    /// Name of the page list (screen readers).
    pub pages_label: &'static str,
    /// Page names.
    pub pages: Vec<&'static str>,
    /// Index of the current page.
    pub page: usize,
    /// Fields of the current page.
    pub fields: Vec<Field>,
    /// Label of the close button.
    pub close: &'static str,
    /// Name and version of the product.
    pub version: String,
    /// Sponsor item; `None` takes no room.
    pub sponsor: Option<AdView>,
}

/// State of the open settings window.
#[derive(Debug, Default)]
struct OpenSettings {
    page: Page,
    chord_draft: Option<Shortcut>,
    chord_error: Option<ChordRejection>,
    name_error: bool,
    sponsor: Option<AdView>,
}

/// State of one settings file.
#[derive(Debug, Default)]
struct FileState {
    /// Something is not on the disk yet.
    pending: bool,
    /// Result of the last attempt.
    error: Option<SaveError>,
    /// The user deleted something: until a save succeeds, no version of the file may keep it.
    forget: bool,
}

impl FileState {
    /// Records a save; `true` when a problem has just started. What could not be written is
    /// tried again with the next save, at the latest on exit.
    fn attempted(&mut self, result: Result<(), SaveError>) -> bool {
        let before = std::mem::replace(&mut self.error, result.err());
        self.pending = self.error == Some(SaveError::Io);
        self.forget &= self.error.is_some();
        before.is_none() && self.error.is_some()
    }
}

/// The running shell.
pub struct ShellApp {
    parts: ShellParts,
    input: Option<Box<dyn InputControl>>,
    settings: UserSettings,
    memory: AppModeMemory,
    tray: TrayProjection,
    window: Option<OpenSettings>,
    other_imes: Vec<&'static str>,
    ime_warning_told: bool,
    settings_file: FileState,
    modes_file: FileState,
    launcher_file: FileState,
    board: LauncherBoard,
    widget: Option<OpenWidget>,
    hide: HidePart,
    countdown: Option<Countdown>,
    stopwatches: StopwatchSet,
    /// Shortcuts being opened right now.
    opening: Vec<ShortcutId>,
    /// So is the page of OKey.
    opening_home_page: bool,
    /// The dialog to choose shortcuts is open.
    picking: bool,
    /// The foreground window is full screen.
    full_screen_window: bool,
    /// The taskbar says something is full screen.
    full_screen_taskbar: bool,
    privacy: PrivacyPart,
    macros: MacroPart,
    updates: UpdatePart,
    /// The data folder can be written; `None`: nobody looked yet.
    writable: Option<bool>,
    removal: Option<Removal>,
    crash: CrashPart,
    /// OKey was removed from this computer and is about to leave.
    removed: bool,
    effects: Vec<Effect>,
}

impl ShellApp {
    /// Loads the settings and starts receiving keys. A failure never prevents the shell from
    /// running: the tray then shows it and offers "Try again".
    pub fn start(mut parts: ShellParts, privacy: PrivacyParts, updates: Updates) -> Self {
        let (updates, opening) = UpdatePart::new(updates);
        let settings = parts.settings.load();
        let modes = parts.modes.load();
        let launcher = parts.launcher.load();
        let mode = settings.value.input.initial_mode;
        let mut app = Self {
            parts,
            input: None,
            settings: settings.value,
            memory: AppModeMemory::from_snapshot(modes.value),
            tray: TrayProjection::new(mode, true),
            window: None,
            other_imes: Vec::new(),
            ime_warning_told: false,
            settings_file: FileState::default(),
            modes_file: FileState::default(),
            launcher_file: FileState::default(),
            board: launcher.value,
            widget: None,
            hide: HidePart::default(),
            countdown: None,
            stopwatches: StopwatchSet::default(),
            opening: Vec::new(),
            opening_home_page: false,
            picking: false,
            full_screen_window: false,
            full_screen_taskbar: false,
            privacy: PrivacyPart::new(PrivacyCenter::start(privacy)),
            macros: MacroPart::default(),
            updates,
            writable: None,
            removal: None,
            crash: CrashPart::default(),
            removed: false,
            effects: Vec::new(),
        };
        app.tell_load_notices([settings.notice, modes.notice, launcher.notice]);
        app.start_input();
        app.greet();
        app.open_updates(opening);
        app
    }

    /// Tells each kind of problem once, whatever the number of files it concerns.
    fn tell_load_notices(&mut self, notices: [Option<LoadNotice>; 3]) {
        let read_only = notices.map(|notice| {
            matches!(
                notice,
                Some(LoadNotice::NewerVersion | LoadNotice::Unreadable)
            )
            .then_some(SaveError::ReadOnly)
        });
        [
            self.settings_file.error,
            self.modes_file.error,
            self.launcher_file.error,
        ] = read_only;
        let mut told = Vec::new();
        for notice in notices.into_iter().flatten() {
            if !told.contains(&notice) {
                told.push(notice);
                let message = text::load_notice(notice, self.language()).to_owned();
                self.effects.push(Effect::Notify(message));
            }
        }
    }

    fn start_input(&mut self) {
        let config = StartConfig {
            options: self.settings.input.clone(),
            mode_memory: self.memory.snapshot(),
            ..StartConfig::default()
        };
        self.input = self.parts.input.start(config).ok();
        self.send_macros();
        self.tray = TrayProjection::new(self.settings.input.initial_mode, self.input.is_none());
        if self.input.is_none() {
            self.notify(TextKey::InputNotRunning);
        }
    }

    /// Interface language in effect.
    pub fn language(&self) -> UiLanguage {
        self.settings.effective_language()
    }

    /// Look the user chose.
    pub fn style(&self) -> UiStyle {
        self.settings.style
    }

    /// Settings in effect.
    pub fn settings(&self) -> &UserSettings {
        &self.settings
    }

    /// Takes what the host must do since the last call.
    pub fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }

    fn notify(&mut self, key: TextKey) {
        let message = text::text(key, self.language()).to_owned();
        self.effects.push(Effect::Notify(message));
    }

    // ---- Tray --------------------------------------------------------------------------

    /// Icon and tooltip for the current state.
    pub fn tray_view(&self) -> TrayView {
        let status = self.tray.status();
        let language = self.language();
        TrayView {
            icon: TrayIcon {
                glyph: status.glyph(),
                theme: self.parts.system.theme,
            },
            tooltip: match status {
                TrayStatus::Mode(mode) => {
                    text::tooltip_mode(mode, &self.settings.input.typing, language)
                }
                TrayStatus::Unsupported(reason) => text::tooltip_unsupported(reason, language),
                TrayStatus::ChannelFailed => text::tooltip_failed(language),
            },
        }
    }

    /// The tray menu for the current state.
    pub fn menu(&self) -> Vec<MenuEntry> {
        tray_menu(
            &self.settings,
            self.settings.floating.enabled && !self.is_away(),
            self.tray.mode(),
            self.tray.channel_failed(),
            self.language(),
        )
    }

    /// The tray icon was clicked: the other mode.
    pub fn tray_clicked(&mut self) {
        self.set_mode(flip(self.tray.mode()));
    }

    /// The taskbar background changed.
    pub fn theme_changed(&mut self, theme: TaskbarTheme) {
        self.parts.system.theme = theme;
    }

    fn set_mode(&mut self, mode: InputMode) {
        // WHY: the icon follows the event the input thread answers with, so it never shows a
        // mode that is not in effect.
        if let Some(input) = &mut self.input {
            let _stopped = input.set_mode(mode);
        }
    }

    /// A menu entry was chosen.
    pub fn menu_command(&mut self, command: MenuCommand) {
        if self.removed && command != MenuCommand::Exit {
            return;
        }
        match command {
            MenuCommand::SetMode(mode) => self.set_mode(mode),
            MenuCommand::SetInputMethod(v) => self.change(SettingChange::InputMethod(v)),
            MenuCommand::SetCharset(v) => self.change(SettingChange::OutputCharset(v)),
            MenuCommand::SetToneStyle(v) => self.change(SettingChange::ToneStyle(v)),
            MenuCommand::SetSpellCheck(v) => self.change(SettingChange::SpellCheck(v)),
            MenuCommand::OpenWidget => self.open_widget(),
            MenuCommand::ShowFloatingButton(v) => self.show_button(v),
            MenuCommand::Retry => self.retry(),
            MenuCommand::OpenTextTools => self.effects.push(Effect::OpenTextTools),
            MenuCommand::OpenSettings => self.open_settings(),
            MenuCommand::OpenPrivacy => self.open_privacy_page(),
            MenuCommand::CheckForUpdates => self.check_for_updates(),
            MenuCommand::Exit => self.leave(),
        }
    }

    fn retry(&mut self) {
        match &mut self.input {
            Some(input) => {
                let _stopped = input.retry_channel();
            }
            None => self.start_input(),
        }
    }

    // ---- Input events ------------------------------------------------------------------

    /// Applies every queued input event (the input thread woke the host).
    pub fn input_events_arrived(&mut self) {
        while let Some(event) = self.input.as_mut().and_then(|i| i.next_event()) {
            self.tray.apply(&event);
            match event {
                InputEvent::ModeChanged { mode, source }
                    if source.is_user_choice() && self.settings.input.initial_mode != mode =>
                {
                    self.settings = self.settings.with_last_mode(mode);
                    self.settings_file.pending = true;
                    self.effects.push(Effect::StartSaveTimer);
                }
                InputEvent::AppModeRemembered { app, mode } => {
                    self.memory.remember(app, mode);
                    self.modes_file.pending = true;
                    self.effects.push(Effect::StartSaveTimer);
                }
                InputEvent::ForegroundChanged { fullscreen, .. } => {
                    self.full_screen_window = fullscreen == Fullscreen::Yes;
                }
                InputEvent::ChannelFailed { .. } => self.notify(TextKey::InputNotRunning),
                _ => {}
            }
        }
        self.tell_offer();
    }

    // ---- Saving ------------------------------------------------------------------------

    /// The save timer fired: writes what is pending.
    pub fn save_pending(&mut self) {
        if self.settings_file.pending {
            self.save_settings();
        }
        if self.modes_file.pending {
            self.save_modes();
        }
        if self.launcher_file.pending {
            self.save_board();
        }
        self.save_pending_macros();
    }

    fn save_board(&mut self) {
        if self.removed {
            return;
        }
        let result = if self.launcher_file.forget {
            self.parts.launcher.forget(&self.board)
        } else {
            self.parts.launcher.save(&self.board)
        };
        let news = self.launcher_file.attempted(result);
        self.tell_save_problem(news);
    }

    fn save_settings(&mut self) {
        if self.removed {
            return;
        }
        let result = self.parts.settings.save(&self.settings);
        let news = self.settings_file.attempted(result);
        self.tell_save_problem(news);
    }

    fn save_modes(&mut self) {
        if self.removed {
            return;
        }
        let modes = self.memory.snapshot();
        let result = if self.modes_file.forget {
            self.parts.modes.forget(&modes)
        } else {
            self.parts.modes.save(&modes)
        };
        let news = self.modes_file.attempted(result);
        self.tell_save_problem(news);
    }

    /// An open window shows a problem itself; otherwise it is told once, when it
    /// starts.
    fn tell_save_problem(&mut self, is_news: bool) {
        if is_news
            && self.window.is_none()
            && self.widget.is_none()
            && let Some(note) = self.storage_note()
        {
            self.effects.push(Effect::Notify(note.to_owned()));
        }
    }

    fn storage_note(&self) -> Option<&'static str> {
        let error = self
            .settings_file
            .error
            .or(self.modes_file.error)
            .or(self.launcher_file.error)
            .or(self.macros.file.error)?;
        Some(self.save_note(error))
    }

    fn save_note(&self, error: SaveError) -> &'static str {
        let key = match error {
            SaveError::ReadOnly => TextKey::ReadOnlySettings,
            SaveError::Io => TextKey::SaveFailed,
        };
        text::text(key, self.language())
    }

    // ---- Settings window ---------------------------------------------------------------

    /// Another copy of OKey was started and left: starting OKey is a user
    /// action, so the widget opens.
    pub fn second_instance_started(&mut self) {
        self.open_widget();
    }

    /// Opens the settings window, or brings it to the front.
    pub fn open_settings(&mut self) {
        if self.removed {
            return;
        }
        if self.window.is_none() {
            let language = match self.language() {
                UiLanguage::Vietnamese => AdLanguage::Vietnamese,
                UiLanguage::English => AdLanguage::English,
            };
            let sponsor = match self.parts.ads.decide(Placement::SettingsWindow, language) {
                AdDecision::Show(view) => Some(view),
                AdDecision::NoAd => None,
            };
            self.window = Some(OpenSettings {
                sponsor,
                ..OpenSettings::default()
            });
        }
        self.ask_again_for_hotkey();
        self.effects.push(Effect::RaiseSettings);
    }

    /// The settings window was closed: its state is dropped.
    pub fn settings_closed(&mut self) {
        self.window = None;
        self.privacy_page_shown();
        self.macro_page_shown();
    }

    /// The settings window to show, `None` when closed.
    pub fn settings_view(&self) -> Option<SettingsView> {
        let window = self.window.as_ref()?;
        let language = self.language();
        let remembered = self.memory.snapshot();
        let privacy = self.privacy_form(window.page);
        let macros = self.macro_form(window.page);
        let about = text::about(self.parts.system.version, language);
        let context = FormContext {
            settings: &self.settings,
            language,
            chord_draft: window.chord_draft,
            chord_error: window.chord_error,
            chord_conflict: self
                .parts
                .input
                .collides_with_layout_switch(self.settings.input.toggle_chord),
            hotkey_trouble: self.hotkey_trouble(),
            name_error: window.name_error,
            remembered: &remembered,
            other_imes: &self.other_imes,
            data_dir: self.parts.system.data_dir.as_deref(),
            storage_note: self.storage_note(),
            about: &about,
            privacy: &privacy,
            macros: &macros,
            updates: self.update_status(),
        };
        Some(SettingsView {
            title: text::text(TextKey::SettingsTitle, language),
            pages_label: text::text(TextKey::SettingsPages, language),
            pages: Page::ALL
                .iter()
                .map(|p| text::text(p.title(), language))
                .collect(),
            page: Page::ALL
                .iter()
                .position(|p| *p == window.page)
                .unwrap_or_default(),
            fields: fields(window.page, &context),
            close: text::text(TextKey::Close, language),
            version: text::name_and_version(self.parts.system.version),
            sponsor: window.sponsor,
        })
    }

    /// Another page was chosen.
    pub fn page_selected(&mut self, index: usize) {
        if let (Some(window), Some(page)) = (&mut self.window, Page::ALL.get(index)) {
            window.page = *page;
            window.name_error = false;
            self.privacy_page_shown();
            self.macro_page_shown();
        }
    }

    /// Validates, saves and applies one change; a refused change leaves everything as it was.
    fn change(&mut self, change: SettingChange) {
        let is_chord = matches!(change, SettingChange::ToggleChord(_));
        let result = changed(&self.settings, change);
        if is_chord && let Some(window) = &mut self.window {
            window.chord_error = match &result {
                Err(OptionsRejected::Chord(reason)) => Some(*reason),
                _ => None,
            };
            if result.is_ok() {
                window.chord_draft = None;
            }
        }
        if let Ok(next) = result {
            self.adopt(next);
        }
    }

    fn adopt(&mut self, next: UserSettings) {
        if next == self.settings {
            return;
        }
        let input_changed = next.input != self.settings.input;
        self.settings = next;
        self.timer_settings_changed();
        self.arrange_hotkey();
        self.save_settings();
        if input_changed && let Some(input) = &mut self.input {
            let _stopped = input.set_options(self.settings.input.clone());
        }
    }

    /// The user used a field of the settings window.
    pub fn field_used(&mut self, id: FieldId, input: FieldInput) {
        match (id, input) {
            (FieldId::InputMethod, FieldInput::Selected(i)) => {
                if let Some((v, _)) = METHODS.get(i) {
                    self.change(SettingChange::InputMethod(*v));
                }
            }
            (FieldId::OutputCharset, FieldInput::Selected(i)) => {
                if let Some((v, _)) = CHARSETS.get(i) {
                    self.change(SettingChange::OutputCharset(*v));
                }
            }
            (FieldId::ToneStyle, FieldInput::Selected(i)) => {
                if let Some((v, _)) = TONE_STYLES.get(i) {
                    self.change(SettingChange::ToneStyle(*v));
                }
            }
            (FieldId::SpellCheck, FieldInput::Toggled(on)) => {
                self.change(SettingChange::SpellCheck(on));
            }
            (FieldId::AutoRestore, FieldInput::Toggled(on)) => {
                self.change(SettingChange::AutoRestore(on));
            }
            (FieldId::RememberPerApp, FieldInput::Toggled(on)) => {
                self.change(SettingChange::RememberPerApp(on));
            }
            (FieldId::AutoEnglish, FieldInput::Toggled(on)) => {
                self.change(SettingChange::AutoEnglishForGames(on));
            }
            (FieldId::Language, FieldInput::Selected(i)) => {
                if let Some(language) = language_at(i) {
                    self.change(SettingChange::Language(language));
                }
            }
            (FieldId::UiStyle, FieldInput::Selected(i)) => {
                if let Some(style) = style_at(i) {
                    self.change(SettingChange::Style(style));
                }
            }
            (FieldId::ForgetApp, FieldInput::Pressed { list_index, .. }) => {
                self.forget_app(list_index);
            }
            (FieldId::ForgetAllApps, FieldInput::Pressed { .. }) => {
                let question = text::text(TextKey::ForgetAllQuestion, self.language());
                self.ask(Question::ForgetAllApps, question.to_owned());
            }
            (FieldId::ResetDefaults, FieldInput::Pressed { .. }) => {
                let question = text::text(TextKey::ResetQuestion, self.language());
                self.ask(Question::ResetDefaults, question.to_owned());
            }
            (FieldId::GameExceptionRemove, FieldInput::Pressed { list_index, .. }) => {
                let app = list_index.and_then(|i| self.settings.input.game_exceptions.get(i));
                if let Some(app) = app.cloned() {
                    self.change(SettingChange::RemoveGameException(app));
                }
            }
            (FieldId::FloatingEnabled, FieldInput::Toggled(on)) => {
                self.show_button(on);
            }
            (FieldId::HideHotkey, FieldInput::Toggled(on)) => {
                self.change(SettingChange::HideHotkey(on));
            }
            (FieldId::FloatingReset, FieldInput::Pressed { .. }) => {
                self.change(SettingChange::ButtonPosition(None));
            }
            (FieldId::WidgetClock, FieldInput::Toggled(on)) => {
                self.change(SettingChange::WidgetClock(on));
                if !on {
                    // Its button is gone.
                    self.close_page();
                }
            }
            (FieldId::WidgetTimer, FieldInput::Toggled(on)) => {
                self.change(SettingChange::WidgetTimer(on));
            }
            (FieldId::UpdateCheck, FieldInput::Pressed { .. }) => self.check_for_updates(),
            (FieldId::UpdateDaily, FieldInput::Pressed { .. }) => self.ask_for_daily_check(),
            (FieldId::GameExceptionAdd, FieldInput::Pressed { text, .. }) => {
                self.add_game_exception(&text);
            }
            (id, input)
                if self.privacy_field_used(id, &input) || self.macro_field_used(id, &input) => {}
            (id, input) => self.chord_field_used(id, &input),
        }
    }

    fn ask(&mut self, question: Question, message: String) {
        self.effects.push(Effect::Ask(question, message));
    }

    fn add_game_exception(&mut self, name: &str) {
        let app = app_from_text(name);
        self.name_checked(app.is_some());
        if let Some(app) = app {
            self.change(SettingChange::AddGameException(app));
        }
    }

    /// Whether the last file name typed was one.
    fn name_checked(&mut self, good: bool) {
        if let Some(window) = &mut self.window {
            window.name_error = !good;
        }
    }

    fn chord_field_used(&mut self, id: FieldId, input: &FieldInput) {
        let current = self.settings.input.toggle_chord;
        let Some(window) = &mut self.window else {
            return;
        };
        let mut draft = window.chord_draft.unwrap_or(current.shortcut());
        match (id, input) {
            (FieldId::ToggleChord, FieldInput::Selected(i)) => {
                if let Some(chord) = READY_CHORDS.get(*i) {
                    window.chord_draft = None;
                    self.change(SettingChange::ToggleChord(*chord));
                    return;
                }
            }
            (FieldId::ChordCtrl, FieldInput::Toggled(on)) => draft.modifiers.ctrl = *on,
            (FieldId::ChordAlt, FieldInput::Toggled(on)) => draft.modifiers.alt = *on,
            (FieldId::ChordShift, FieldInput::Toggled(on)) => draft.modifiers.shift = *on,
            (FieldId::ChordKey, FieldInput::Selected(i)) => {
                if let Some(key) = chord_keys(draft.key).get(*i) {
                    draft.key = *key;
                }
            }
            (FieldId::ChordApply, FieldInput::Pressed { .. }) => {
                self.change(SettingChange::ToggleChord(chord_from_shortcut(draft)));
                return;
            }
            _ => return,
        }
        window.chord_error = None;
        window.chord_draft = Some(draft);
    }

    /// The user answered a question.
    pub fn answered(&mut self, question: Question, yes: bool) {
        if yes {
            self.confirmed(question);
        }
    }

    fn confirmed(&mut self, question: Question) {
        match question {
            Question::ResetDefaults => {
                if let Some(window) = &mut self.window {
                    window.chord_draft = None;
                    window.chord_error = None;
                    window.name_error = false;
                }
                self.adopt(self.settings.reset());
            }
            Question::ForgetAllApps => self.replace_memory(Vec::new()),
            Question::DeleteShortcut(id) => self.delete_shortcut(id),
            Question::ClearLog => self.clear_log(),
            Question::ReplaceMacro | Question::DeleteMacro => self.macro_confirmed(question),
            Question::LeaveTimer => self.effects.push(Effect::Quit),
        }
    }

    fn forget_app(&mut self, index: Option<usize>) {
        let mut entries = self.memory.snapshot();
        if let Some(i) = index.filter(|i| *i < entries.len()) {
            entries.remove(i);
            self.replace_memory(entries);
        }
    }

    fn replace_memory(&mut self, entries: Vec<(AppId, InputMode)>) {
        self.memory = AppModeMemory::from_snapshot(entries);
        self.modes_file.forget = true;
        self.save_modes();
        if let Some(input) = &mut self.input {
            let _stopped = input.replace_mode_memory(self.memory.snapshot());
        }
    }

    // ---- Life cycle --------------------------------------------------------------------

    /// Names of the running processes, read shortly after start and when the settings window
    /// opens: warns about other Vietnamese input methods, with a notification the first time
    /// only. OKey never stops them.
    pub fn processes_listed<S: AsRef<str>>(&mut self, names: impl IntoIterator<Item = S>) {
        self.other_imes = detect_other_imes(names);
        if !self.other_imes.is_empty() && !std::mem::replace(&mut self.ime_warning_told, true) {
            let message = text::other_imes(&self.other_imes, self.language());
            self.effects.push(Effect::Notify(message));
        }
    }

    /// Windows asks whether it may close: takes in the events still queued (the wake-up may not
    /// have arrived yet) and writes what is pending.
    pub fn save_everything(&mut self) {
        self.input_events_arrived();
        self.save_pending();
    }

    /// OKey or Windows is closing: writes what is pending and stops receiving keys. Calling it
    /// again does nothing.
    pub fn shut_down(&mut self) {
        self.save_everything();
        if let Some(input) = self.input.take() {
            input.stop();
        }
    }
}
