//! Fake adapters shared by the Feature-Tests: they run on every OS, touch no file and no
//! keyboard.
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test helpers: not every test file uses all of them; a broken expectation must abort"
)]

pub mod disk;
pub mod privacy;

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::Arc;

use self::privacy::Computer;
use ads_licensing::application::service::AdsLicensing;
use ads_licensing::domain::catalog::AdCatalog;
use desktop_shell::application::errors::SaveError;
use desktop_shell::application::menu::{MenuCommand, MenuEntry};
use desktop_shell::application::ports::{
    DataFolder, Deleted, InputControl, InputStarter, LauncherStore, LoadNotice, Loaded, MacroStore,
    ModeMemory, ModeMemoryStore, SettingsStore,
};
use desktop_shell::application::settings_form::{Control, Field, FieldId, FieldInput};
use desktop_shell::application::shell::{Effect, SettingsView, ShellApp, ShellParts, SystemFacts};
use desktop_shell::application::updates::Updates;
use desktop_shell::application::widget::{DroppedItem, WidgetInput, WidgetView};
use desktop_shell::domain::language::UiLanguage;
use desktop_shell::domain::launcher::{LauncherBoard, ShortcutId};
use desktop_shell::domain::macro_catalog::MacroCatalog;
use desktop_shell::domain::settings::UserSettings;
use desktop_shell::domain::tray::TaskbarTheme;
use desktop_shell::infrastructure::storage::crash_file::CrashFile;
use desktop_shell::infrastructure::storage::data_folder::FolderOnDisk;
use privacy_permissions::domain::connection::Version;
use typing_engine::{InputMode, MacroTable};
use windows_input_integration::application::{
    InputCoordinatorFactory, ServiceError, StartConfig, StartError,
};
use windows_input_integration::domain::app_id::AppId;
use windows_input_integration::domain::chord::ToggleChord;
use windows_input_integration::domain::events::InputEvent;
use windows_input_integration::domain::mode::ModeSource;
use windows_input_integration::domain::options::InputOptions;

/// A file in memory.
pub struct Disk<T> {
    pub stored: T,
    pub notice: Option<LoadNotice>,
    pub fail: Option<SaveError>,
    pub saves: usize,
    pub loads: usize,
    /// Saves that also wiped the previous version.
    pub forgotten: usize,
}

pub struct FakeStore<T>(pub Rc<RefCell<Disk<T>>>);

impl<T: Clone> FakeStore<T> {
    fn read(&self) -> Loaded<T> {
        let disk = self.0.borrow();
        Loaded {
            value: disk.stored.clone(),
            notice: disk.notice,
        }
    }

    fn write(&self, value: T) -> Result<(), SaveError> {
        let mut disk = self.0.borrow_mut();
        if let Some(e) = disk.fail {
            return Err(e);
        }
        disk.stored = value;
        disk.saves += 1;
        Ok(())
    }
}

impl SettingsStore for FakeStore<UserSettings> {
    fn load(&mut self) -> Loaded<UserSettings> {
        self.read()
    }
    fn save(&mut self, settings: &UserSettings) -> Result<(), SaveError> {
        self.write(settings.clone())
    }
}

impl LauncherStore for FakeStore<LauncherBoard> {
    fn load(&mut self) -> Loaded<LauncherBoard> {
        self.read()
    }
    fn save(&mut self, board: &LauncherBoard) -> Result<(), SaveError> {
        self.write(board.clone())
    }
    fn forget(&mut self, board: &LauncherBoard) -> Result<(), SaveError> {
        self.write(board.clone())?;
        self.0.borrow_mut().forgotten += 1;
        Ok(())
    }
}

impl MacroStore for FakeStore<MacroCatalog> {
    fn load(&mut self) -> Loaded<MacroCatalog> {
        self.0.borrow_mut().loads += 1;
        self.read()
    }
    fn save(&mut self, catalog: &MacroCatalog) -> Result<(), SaveError> {
        self.write(catalog.clone())
    }
    fn forget(&mut self, catalog: &MacroCatalog) -> Result<(), SaveError> {
        self.write(catalog.clone())?;
        self.0.borrow_mut().forgotten += 1;
        Ok(())
    }
}

impl ModeMemoryStore for FakeStore<ModeMemory> {
    fn load(&mut self) -> Loaded<ModeMemory> {
        self.read()
    }
    fn save(&mut self, memory: &[(AppId, InputMode)]) -> Result<(), SaveError> {
        self.write(memory.to_vec())
    }
    fn forget(&mut self, memory: &[(AppId, InputMode)]) -> Result<(), SaveError> {
        self.write(memory.to_vec())
    }
}

/// What the input integration was asked to do.
#[derive(Default)]
pub struct InputLog {
    pub cannot_start: bool,
    pub starts: usize,
    pub started_with: Option<StartConfig>,
    pub options: Vec<InputOptions>,
    pub modes: Vec<InputMode>,
    pub memories: Vec<ModeMemory>,
    /// Tables received.
    pub macros: Vec<Arc<MacroTable>>,
    pub retries: usize,
    pub rechecks: usize,
    pub stops: usize,
    pub events: VecDeque<InputEvent>,
    pub layout_conflict: bool,
}

struct FakeInput(Rc<RefCell<InputLog>>);

impl InputControl for FakeInput {
    fn set_options(&mut self, options: InputOptions) -> Result<(), ServiceError> {
        InputCoordinatorFactory::validate_options(&options, &[])?;
        self.0.borrow_mut().options.push(options);
        Ok(())
    }
    fn set_mode(&mut self, mode: InputMode) -> Result<(), ServiceError> {
        let mut log = self.0.borrow_mut();
        log.modes.push(mode);
        // As the real one: the change comes back as an event.
        log.events.push_back(InputEvent::ModeChanged {
            mode,
            source: ModeSource::Tray,
        });
        Ok(())
    }
    fn replace_mode_memory(&mut self, memory: ModeMemory) -> Result<(), ServiceError> {
        self.0.borrow_mut().memories.push(memory);
        Ok(())
    }
    fn replace_macros(&mut self, table: Arc<MacroTable>) -> Result<(), ServiceError> {
        self.0.borrow_mut().macros.push(table);
        Ok(())
    }
    fn retry_channel(&mut self) -> Result<(), ServiceError> {
        self.0.borrow_mut().retries += 1;
        Ok(())
    }
    fn recheck_context(&mut self) -> Result<(), ServiceError> {
        self.0.borrow_mut().rechecks += 1;
        Ok(())
    }
    fn next_event(&mut self) -> Option<InputEvent> {
        self.0.borrow_mut().events.pop_front()
    }
    fn stop(self: Box<Self>) {
        self.0.borrow_mut().stops += 1;
    }
}

struct FakeStarter(Rc<RefCell<InputLog>>);

impl InputStarter for FakeStarter {
    fn start(&mut self, config: StartConfig) -> Result<Box<dyn InputControl>, StartError> {
        let mut log = self.0.borrow_mut();
        log.starts += 1;
        if log.cannot_start {
            return Err(StartError::HookUnavailable);
        }
        log.started_with = Some(config);
        Ok(Box::new(FakeInput(self.0.clone())))
    }
    fn collides_with_layout_switch(&self, _chord: ToggleChord) -> bool {
        self.0.borrow().layout_conflict
    }
}

/// The data folder: the files of the privacy centre are really there, see [`Computer::disk`].
pub struct FakeFolder {
    folder: FolderOnDisk<disk::Disk>,
    pub locked: Rc<Cell<bool>>,
}

impl DataFolder for FakeFolder {
    fn is_writable(&mut self) -> bool {
        !self.locked.get() && self.folder.is_writable()
    }
    fn delete_files(&mut self) -> Deleted {
        self.folder.delete_files()
    }
}

/// A shell on fake adapters.
pub struct World {
    pub app: ShellApp,
    pub input: Rc<RefCell<InputLog>>,
    pub settings: Rc<RefCell<Disk<UserSettings>>>,
    pub modes: Rc<RefCell<Disk<ModeMemory>>>,
    pub launcher: Rc<RefCell<Disk<LauncherBoard>>>,
    pub macros: Rc<RefCell<Disk<MacroCatalog>>>,
    pub computer: Computer,
}

/// What is there before OKey starts.
pub struct Before {
    pub settings: UserSettings,
    pub settings_notice: Option<LoadNotice>,
    pub modes: ModeMemory,
    pub modes_notice: Option<LoadNotice>,
    /// Interface language the user chose earlier.
    pub language: Option<UiLanguage>,
    pub launcher: LauncherBoard,
    pub macros: MacroCatalog,
    pub macros_notice: Option<LoadNotice>,
    pub cannot_start: bool,
    pub elevated: bool,
    pub ads: AdsLicensing,
    pub computer: Computer,
    /// The data folder cannot be written.
    pub locked: bool,
    /// `None`: a copy without a place to update from.
    pub updates: Option<Updates>,
}

impl Default for Before {
    fn default() -> Self {
        Self {
            settings: UserSettings::default(),
            settings_notice: None,
            modes: Vec::new(),
            modes_notice: None,
            language: None,
            launcher: LauncherBoard::default(),
            macros: MacroCatalog::default(),
            macros_notice: None,
            cannot_start: false,
            elevated: false,
            ads: AdsLicensing::new(AdCatalog::empty(), 0),
            computer: Computer::answered(),
            locked: false,
            updates: None,
        }
    }
}

fn disk<T>(stored: T, notice: Option<LoadNotice>) -> Rc<RefCell<Disk<T>>> {
    Rc::new(RefCell::new(Disk {
        stored,
        notice,
        fail: None,
        saves: 0,
        loads: 0,
        forgotten: 0,
    }))
}

impl World {
    pub fn new() -> Self {
        Self::after(Before::default())
    }

    pub fn after(before: Before) -> Self {
        let input = Rc::new(RefCell::new(InputLog {
            cannot_start: before.cannot_start,
            ..InputLog::default()
        }));
        let stored = UserSettings {
            language: before.language.or(before.settings.language),
            ..before.settings
        };
        let settings = disk(stored, before.settings_notice);
        let modes = disk(before.modes, before.modes_notice);
        let launcher = disk(before.launcher, None);
        let macros = disk(before.macros, before.macros_notice);
        let parts = ShellParts {
            settings: Box::new(FakeStore(settings.clone())),
            modes: Box::new(FakeStore(modes.clone())),
            launcher: Box::new(FakeStore(launcher.clone())),
            macros: Box::new(FakeStore(macros.clone())),
            data: Box::new(FakeFolder {
                folder: FolderOnDisk::new(before.computer.disk.clone(), Some(disk::dir())),
                locked: Rc::new(Cell::new(before.locked)),
            }),
            crash: Box::new(CrashFile::new(
                before.computer.disk.clone(),
                Some(disk::dir()),
                || Some(26_300),
            )),
            input: Box::new(FakeStarter(input.clone())),
            ads: before.ads,
            system: SystemFacts {
                theme: TaskbarTheme::Dark,
                data_dir: Some(String::from("PROGRAM-FOLDER/data")),
                program_dir: Some(String::from("PROGRAM-FOLDER")),
                version: "0.1.0",
                elevated: before.elevated,
            },
        };
        let updates = before
            .updates
            .unwrap_or_else(|| Updates::impossible(Version::parse("0.1.0").unwrap()));
        let app = ShellApp::start(parts, before.computer.parts(), updates);
        Self {
            app,
            input,
            settings,
            modes,
            launcher,
            macros,
            computer: before.computer,
        }
    }

    /// Events arrive from the input integration.
    pub fn events(&mut self, events: impl IntoIterator<Item = InputEvent>) {
        self.input.borrow_mut().events.extend(events);
        self.app.input_events_arrived();
    }

    /// The mode changes for `source`.
    pub fn mode(&mut self, mode: InputMode, source: ModeSource) {
        self.events([InputEvent::ModeChanged { mode, source }]);
    }

    /// The widget; fails when it is closed.
    pub fn widget(&self) -> WidgetView {
        self.app.widget_view().expect("widget open")
    }

    pub fn widget_is_open(&self) -> bool {
        self.app.widget_view().is_some()
    }

    /// Opens the widget the way the floating button does.
    pub fn open_widget(&mut self) {
        self.app.button_clicked();
        self.app.take_effects();
    }

    pub fn used(&mut self, input: WidgetInput) {
        self.app.widget_used(input);
    }

    /// Drops files (`true`: a folder) on the widget.
    pub fn drop_paths(&mut self, items: &[(&str, bool)]) {
        let items = items
            .iter()
            .map(|(path, is_folder)| DroppedItem::Path {
                path: (*path).to_owned(),
                is_folder: *is_folder,
                icon: None,
            })
            .collect();
        self.app.items_dropped(items);
    }

    pub fn names(&self) -> Vec<String> {
        let view = self.widget();
        view.shortcuts.iter().map(|s| s.label.clone()).collect()
    }

    pub fn id(&self, index: usize) -> ShortcutId {
        self.widget().shortcuts.get(index).expect("shortcut").id
    }

    pub fn view(&self) -> SettingsView {
        self.app.settings_view().expect("settings window open")
    }

    /// Opens the settings window on the page at `index`.
    pub fn open_page(&mut self, index: usize) {
        self.app.open_settings();
        self.app.page_selected(index);
        self.app.take_effects();
    }

    pub fn field(&self, id: FieldId) -> Option<Field> {
        self.view().fields.into_iter().find(|f| f.id == id)
    }

    pub fn note(&self, id: FieldId) -> Option<String> {
        match self.field(id)?.control {
            Control::Note { text } => Some(text),
            other => panic!("{id:?} is not a note: {other:?}"),
        }
    }

    pub fn list(&self, id: FieldId) -> Vec<String> {
        match self.field(id).expect("list shown").control {
            Control::List { items, .. } => items,
            other => panic!("{id:?} is not a list: {other:?}"),
        }
    }

    pub fn selected(&self, id: FieldId) -> usize {
        match self.field(id).expect("choice shown").control {
            Control::Choice { selected, .. } => selected,
            other => panic!("{id:?} is not a choice: {other:?}"),
        }
    }

    pub fn is_on(&self, id: FieldId) -> bool {
        match self.field(id).expect("check shown").control {
            Control::Check { on, .. } => on,
            other => panic!("{id:?} is not a check: {other:?}"),
        }
    }

    pub fn select(&mut self, id: FieldId, index: usize) {
        self.app.field_used(id, FieldInput::Selected(index));
    }

    pub fn toggle(&mut self, id: FieldId, on: bool) {
        self.app.field_used(id, FieldInput::Toggled(on));
    }

    pub fn press(&mut self, id: FieldId) {
        self.press_with(id, None, "");
    }

    pub fn press_with(&mut self, id: FieldId, list_index: Option<usize>, text: &str) {
        self.app.field_used(
            id,
            FieldInput::Pressed {
                list_index,
                text: text.to_owned(),
            },
        );
    }

    pub fn notifications(&mut self) -> Vec<String> {
        self.app
            .take_effects()
            .into_iter()
            .filter_map(|e| match e {
                Effect::Notify(m) => Some(m),
                _ => None,
            })
            .collect()
    }

    /// Chooses the menu entry with `command`; fails when the menu does not offer it.
    pub fn choose(&mut self, command: MenuCommand) {
        assert!(
            items(&self.app.menu()).iter().any(|(_, c)| *c == command),
            "{command:?} is not in the menu"
        );
        self.app.menu_command(command);
    }
}

pub fn app(name: &str) -> AppId {
    AppId::from_image_path(name).unwrap()
}

/// Every command of a menu with its label, submenus included.
pub fn items(entries: &[MenuEntry]) -> Vec<(&'static str, MenuCommand)> {
    entries
        .iter()
        .flat_map(|e| match e {
            MenuEntry::Item { label, command, .. } => vec![(*label, *command)],
            MenuEntry::Submenu { entries, .. } => items(entries),
            MenuEntry::Separator => vec![],
        })
        .collect()
}

/// The access key of a label.
pub fn access_key(label: &str) -> Option<char> {
    let label = label.replace("&&", "");
    let mut chars = label.chars();
    chars.by_ref().find(|c| *c == '&')?;
    let key = chars.next()?;
    assert!(
        key.is_ascii_alphanumeric(),
        "Alt + {key} cannot be typed: {label}"
    );
    Some(key.to_ascii_lowercase())
}
