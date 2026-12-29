//! Test support shared by the Feature-Tests: fake adapters for the ports and a fake screen
//! that applies delivery plans the way a real text field would — including a browser
//! address bar with an inline-autocomplete suggestion selected after the caret (the failure
//! mechanism measured in real browsers).

#![allow(dead_code, reason = "each test binary uses a different subset")]
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "test support: a broken expectation must abort the test"
)]

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::Arc;

use typing_engine::{InputMode, KeyInput, MacroTable};
use windows_input_integration::application::{
    Clock, EventSink, HookControl, HookVerdict, InputBackend, InputCommand,
    InputCoordinatorFactory, InputPipeline, StartConfig,
};
use windows_input_integration::domain::app_id::AppId;
use windows_input_integration::domain::budget::Micros;
use windows_input_integration::domain::context::{
    FieldKind, FocusHint, FocusSnapshot, FocusTarget, ForegroundContext, Fullscreen, Privilege,
    ProcessKey, Surface,
};
use windows_input_integration::domain::delivery::{BoundaryKey, DeliveryOutcome, DeliveryPlan};
use windows_input_integration::domain::events::InputEvent;
use windows_input_integration::domain::keystroke::{
    KeyKind, KeyStroke, ModifierKey, Modifiers, NavKey,
};
use windows_input_integration::domain::options::InputOptions;
use windows_input_integration::domain::profile::DeliveryStrategy;
use windows_input_integration::infrastructure::product_profiles::builtin_profiles;

/// Suggestion an address bar shows after the caret while typing.
pub const SUGGESTION: &str = "xyz.example";

/// A text field as the user sees it.
#[derive(Debug, Default, Clone)]
pub struct Screen {
    /// Characters of the field.
    pub text: Vec<char>,
    /// Caret position.
    pub caret: usize,
    /// Inline-autocomplete suggestion selected after the caret (not yet part of `text`).
    pub suggestion: Vec<char>,
    /// The field re-suggests after every typed character (browser address bar).
    pub autocomplete: bool,
    /// Boundary keys pressed as real keys by OKey (not typed as characters).
    pub pressed: Vec<BoundaryKey>,
}

impl Screen {
    /// The committed text (without the selected suggestion).
    pub fn content(&self) -> String {
        self.text.iter().collect()
    }

    fn suggest(&mut self) {
        if self.autocomplete && self.caret == self.text.len() {
            self.suggestion = SUGGESTION.chars().collect();
        }
    }

    /// Typing a character replaces the selection.
    pub fn type_char(&mut self, c: char) {
        self.suggestion.clear();
        self.text.insert(self.caret, c);
        self.caret += 1;
    }

    /// Backspace removes the selection first, otherwise the character before the caret.
    pub fn backspace(&mut self) {
        if !self.suggestion.is_empty() {
            self.suggestion.clear();
        } else if self.caret > 0 {
            self.caret -= 1;
            self.text.remove(self.caret);
        }
    }

    /// Delete removes the selection first, otherwise the character after the caret.
    pub fn delete(&mut self) {
        if !self.suggestion.is_empty() {
            self.suggestion.clear();
        } else if self.caret < self.text.len() {
            self.text.remove(self.caret);
        }
    }

    /// Caret movement collapses the selection.
    pub fn navigate(&mut self, key: NavKey) {
        self.suggestion.clear();
        match key {
            NavKey::Left => self.caret = self.caret.saturating_sub(1),
            NavKey::Right => self.caret = (self.caret + 1).min(self.text.len()),
            NavKey::Home => self.caret = 0,
            NavKey::End => self.caret = self.text.len(),
            NavKey::Delete => self.delete(),
            _ => {}
        }
    }

    /// Applies a delivery plan exactly as the injected key events would.
    pub fn apply(&mut self, plan: &DeliveryPlan) {
        match plan.strategy() {
            DeliveryStrategy::ClearSuggestionThenReplace => {
                self.delete();
                (0..plan.delete()).for_each(|_| self.backspace());
            }
            _ => (0..plan.delete()).for_each(|_| self.backspace()),
        }
        for c in plan.text_chars() {
            self.type_char(c);
        }
        self.suggest();
        if let Some(key) = plan.trailing_key() {
            self.pressed.push(key);
            self.type_char(match key {
                BoundaryKey::Space => ' ',
                BoundaryKey::Enter => '\n',
                BoundaryKey::Tab => '\t',
            });
        }
    }
}

/// How the fake backend behaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendMode {
    /// Applies plans.
    Works,
    /// Sends nothing.
    SendsNothing,
    /// Sends only part (here: only the deletions).
    SendsPart,
}

/// Fake `InputBackend` writing into the shared screen.
pub struct FakeBackend {
    pub screen: Rc<RefCell<Screen>>,
    pub mode: Rc<Cell<BackendMode>>,
    pub plans: Rc<RefCell<Vec<DeliveryStrategy>>>,
    pub masks: Rc<Cell<usize>>,
}

impl InputBackend for FakeBackend {
    fn mask_modifier(&mut self) {
        self.masks.set(self.masks.get() + 1);
    }

    fn deliver(&mut self, plan: &DeliveryPlan) -> DeliveryOutcome {
        self.plans.borrow_mut().push(plan.strategy());
        match self.mode.get() {
            BackendMode::Works => {
                self.screen.borrow_mut().apply(plan);
                DeliveryOutcome::Delivered
            }
            BackendMode::SendsNothing => DeliveryOutcome::NotSent,
            BackendMode::SendsPart => {
                let mut s = self.screen.borrow_mut();
                (0..plan.delete()).for_each(|_| s.backspace());
                DeliveryOutcome::Partial
            }
        }
    }
}

/// Fake clock: advances by `cost` every time it is read (simulated processing time).
#[derive(Clone, Default)]
pub struct FakeClock {
    pub now: Rc<Cell<u64>>,
    pub cost: Rc<Cell<u64>>,
}

impl Clock for FakeClock {
    fn now(&self) -> Micros {
        let t = self.now.get();
        self.now.set(t + self.cost.get());
        Micros(t)
    }
}

/// Records emitted events.
#[derive(Clone, Default)]
pub struct RecordingSink {
    pub events: Rc<RefCell<Vec<InputEvent>>>,
}

impl EventSink for RecordingSink {
    fn emit(&mut self, event: InputEvent) {
        self.events.borrow_mut().push(event);
    }
}

/// Fake hook control: re-attach results are taken from a queue (default: failure).
#[derive(Default)]
pub struct FakeHooks {
    pub results: VecDeque<bool>,
    pub calls: usize,
}

impl HookControl for FakeHooks {
    fn reattach(&mut self) -> bool {
        self.calls += 1;
        self.results.pop_front().unwrap_or(false)
    }
}

type Pipeline = InputPipeline<FakeBackend, FakeClock, RecordingSink>;

/// A field in a fake application.
#[derive(Debug, Clone)]
pub struct Field {
    pub focus: FocusSnapshot,
    pub context: ForegroundContext,
}

fn field(target: u64, process: u32, hint: FocusHint, app: &str) -> Field {
    let focus = FocusSnapshot {
        target: FocusTarget(target),
        process: ProcessKey(process),
        hint,
        surface: Surface::Application,
    };
    let context = ForegroundContext {
        target: focus.target,
        process: focus.process,
        app: AppId::from_image_path(app),
        fullscreen: Fullscreen::No,
        privilege: Privilege::Same,
        field: FieldKind::Normal,
        focused_class: None,
        caret_at_end: None,
        field_epoch: 0,
        surface: Surface::Application,
    };
    Field { focus, context }
}

/// Notepad's edit control.
pub fn notepad() -> Field {
    field(
        1,
        100,
        FocusHint::Win32Edit { password: false },
        r"C:\Windows\System32\notepad.exe",
    )
}

/// Another ordinary application (a different process).
pub fn word() -> Field {
    field(
        5,
        500,
        FocusHint::Other,
        r"C:\Program Files\Microsoft Office\WINWORD.EXE",
    )
}

/// VS Code (Electron).
pub fn vscode() -> Field {
    field(
        6,
        600,
        FocusHint::ChromiumContent,
        r"C:\Users\lan\AppData\Local\Programs\Microsoft VS Code\Code.exe",
    )
}

/// Zalo (Electron).
pub fn zalo() -> Field {
    field(
        7,
        700,
        FocusHint::ChromiumContent,
        r"C:\Users\lan\AppData\Local\Programs\Zalo\Zalo.exe",
    )
}

/// A field of a Store application: a window of its own process inside a frame of Windows.
pub fn store_app(process: u32, app: &str) -> Field {
    field(u64::from(process), process, FocusHint::StoreApp, app)
}

/// A field of a web page embedded in an application (the new Outlook).
pub fn embedded_page() -> Field {
    let app = r"C:\Program Files\WindowsApps\Outlook\olk.exe";
    field(10, 1000, FocusHint::ChromiumContent, app)
}

/// The search box of the Start menu.
pub fn start_menu() -> Field {
    let host = r"C:\Windows\SystemApps\SearchHost.exe";
    field(8, 800, FocusHint::Xaml, host)
}

/// Chrome's address bar.
pub fn chrome_address_bar() -> Field {
    let mut f = field(
        2,
        200,
        FocusHint::ChromiumUi,
        r"C:\Program Files\Google\Chrome\Application\chrome.exe",
    );
    f.context.focused_class = Some("OmniboxViewViews".into());
    f
}

/// A text field inside a web page in Chrome.
pub fn chrome_page() -> Field {
    let mut f = field(
        3,
        200,
        FocusHint::ChromiumContent,
        r"C:\Program Files\Google\Chrome\Application\chrome.exe",
    );
    f.context.focused_class = Some("".into());
    f
}

/// Firefox's address bar.
pub fn firefox_address_bar() -> Field {
    let mut f = field(
        8,
        800,
        FocusHint::Gecko,
        r"C:\Program Files\Mozilla Firefox\firefox.exe",
    );
    f.context.focused_class = Some("urlbar-input textbox-input".into());
    f
}

/// A text field inside a web page in Firefox.
pub fn firefox_page() -> Field {
    let mut f = firefox_address_bar();
    f.context.focused_class = Some("search-box".into());
    f
}

/// A full-screen game.
pub fn game() -> Field {
    let mut f = field(4, 300, FocusHint::Other, r"D:\Games\Racer\Racer.exe");
    f.context.fullscreen = Fullscreen::Yes;
    f
}

/// Process shared by the taskbar and File Explorer windows, as on a real desktop.
const EXPLORER: (u32, &str) = (700, r"C:\Windows\explorer.exe");

/// The taskbar: focused when the user clicks the tray icon.
pub fn taskbar() -> Field {
    let mut f = field(7, EXPLORER.0, FocusHint::Other, EXPLORER.1);
    f.focus.surface = Surface::TaskbarOrSelf;
    f.context.surface = Surface::TaskbarOrSelf;
    f
}

/// A File Explorer window (renaming a file): an application like any other.
pub fn file_explorer() -> Field {
    field(
        8,
        EXPLORER.0,
        FocusHint::Win32Edit { password: false },
        EXPLORER.1,
    )
}

/// A window of OKey itself (tray menu, settings). The context thread skips OKey's own
/// windows, so no context ever arrives: focus it with `enter_without_context`.
pub fn okey_window() -> Field {
    let mut f = field(10, 1_000, FocusHint::Other, r"C:\okey\okey.exe");
    f.focus.surface = Surface::TaskbarOrSelf;
    f.context.surface = Surface::TaskbarOrSelf;
    f
}

/// An application running as administrator.
pub fn elevated_app() -> Field {
    let mut f = field(
        9,
        900,
        FocusHint::Win32Edit { password: false },
        r"C:\Windows\regedit.exe",
    );
    f.context.privilege = Privilege::Higher;
    f
}

/// Builds the pipeline with the product's built-in profiles.
pub struct Harness {
    pub pipeline: Pipeline,
    pub screen: Rc<RefCell<Screen>>,
    pub backend_mode: Rc<Cell<BackendMode>>,
    pub plans: Rc<RefCell<Vec<DeliveryStrategy>>>,
    pub masks: Rc<Cell<usize>>,
    pub clock: FakeClock,
    pub events: Rc<RefCell<Vec<InputEvent>>>,
    pub hooks: FakeHooks,
    pub focus: Option<FocusSnapshot>,
}

impl Harness {
    /// Default options.
    pub fn new() -> Self {
        Self::with_options(InputOptions::default())
    }

    /// Given options.
    pub fn with_options(options: InputOptions) -> Self {
        Self::with_config(StartConfig {
            options,
            ..StartConfig::default()
        })
    }

    /// Given configuration.
    pub fn with_config(config: StartConfig) -> Self {
        let screen = Rc::new(RefCell::new(Screen::default()));
        let backend_mode = Rc::new(Cell::new(BackendMode::Works));
        let plans = Rc::new(RefCell::new(Vec::new()));
        let masks = Rc::new(Cell::new(0));
        let backend = FakeBackend {
            screen: screen.clone(),
            mode: backend_mode.clone(),
            plans: plans.clone(),
            masks: masks.clone(),
        };
        let clock = FakeClock::default();
        let sink = RecordingSink::default();
        let events = sink.events.clone();
        let (coordinator, rejected) = InputCoordinatorFactory::create(config, &builtin_profiles())
            .expect("valid configuration");
        assert!(rejected.is_empty(), "{rejected:?}");
        let pipeline = InputPipeline::new(coordinator, backend, clock.clone(), sink);
        Self {
            pipeline,
            screen,
            backend_mode,
            plans,
            masks,
            clock,
            events,
            hooks: FakeHooks::default(),
            focus: None,
        }
    }

    /// Focuses a field: the screen is cleared, the field's context arrives right away.
    pub fn enter(&mut self, f: &Field) {
        self.enter_without_context(f);
        self.context(f.context.clone());
    }

    /// Focuses a field whose context has not arrived yet.
    pub fn enter_without_context(&mut self, f: &Field) {
        let autocomplete = matches!(
            f.context.focused_class.as_deref(),
            Some("OmniboxViewViews" | "urlbar-input textbox-input")
        );
        *self.screen.borrow_mut() = Screen {
            autocomplete,
            ..Screen::default()
        };
        self.focus = Some(f.focus);
    }

    /// Delivers a context computed by the context thread just now.
    pub fn context(&mut self, mut c: ForegroundContext) {
        c.field_epoch = self.pipeline.coordinator().field_epoch();
        self.late_context(c);
    }

    /// Delivers a context whose computation began earlier (`field_epoch` as given).
    pub fn late_context(&mut self, c: ForegroundContext) {
        self.command(InputCommand::Context(Box::new(c)));
    }

    /// Applies a command from desktop-shell or the context thread.
    pub fn command(&mut self, c: InputCommand) {
        self.pipeline.apply(c, &mut self.hooks, self.focus);
    }

    /// Advances the clock.
    pub fn wait(&mut self, micros: u64) {
        self.clock.now.set(self.clock.now.get() + micros);
    }

    /// One key event; when passed through, the application handles the original key.
    pub fn key(&mut self, stroke: KeyStroke) -> HookVerdict {
        let verdict = self.pipeline.handle_key(stroke, self.focus);
        if verdict == HookVerdict::Pass
            && stroke.is_down()
            && !stroke.modifiers.has_command_modifier()
        {
            let mut s = self.screen.borrow_mut();
            match stroke.kind {
                KeyKind::Char(k) => {
                    s.type_char(k.char());
                    s.suggest();
                }
                KeyKind::Boundary(c) => s.type_char(c),
                KeyKind::Backspace => s.backspace(),
                KeyKind::Navigation(n) => s.navigate(n),
                _ => {}
            }
        }
        verdict
    }

    /// Types text (letters, digits, punctuation, spaces) key by key.
    pub fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            self.key(KeyStroke::down(kind_of(c)));
            self.key(KeyStroke::up(kind_of(c)));
        }
    }

    /// Presses a navigation key.
    pub fn nav(&mut self, n: NavKey) -> HookVerdict {
        self.key(KeyStroke::down(KeyKind::Navigation(n)))
    }

    /// Clicks the mouse.
    pub fn click(&mut self) {
        self.pipeline.handle_mouse_click();
    }

    /// Presses and releases Ctrl+Shift with nothing else.
    pub fn ctrl_shift(&mut self) {
        let ctrl = Modifiers {
            ctrl: true,
            ..Modifiers::NONE
        };
        let both = Modifiers {
            shift: true,
            ..ctrl
        };
        self.key(KeyStroke::down(KeyKind::Modifier(ModifierKey::Ctrl)));
        self.key(KeyStroke::down(KeyKind::Modifier(ModifierKey::Shift)).with_modifiers(ctrl));
        self.key(KeyStroke::up(KeyKind::Modifier(ModifierKey::Shift)).with_modifiers(both));
        self.key(KeyStroke::up(KeyKind::Modifier(ModifierKey::Ctrl)).with_modifiers(ctrl));
    }

    /// The field's text.
    pub fn content(&self) -> String {
        self.screen.borrow().content()
    }

    /// Takes the events emitted so far.
    pub fn take_events(&mut self) -> Vec<InputEvent> {
        std::mem::take(&mut *self.events.borrow_mut())
    }

    /// The effective mode.
    pub fn mode(&self) -> InputMode {
        self.pipeline.coordinator().mode()
    }
}

/// The key kind of a character.
pub fn kind_of(c: char) -> KeyKind {
    match c {
        ' ' | '\n' | '\t' => KeyKind::Boundary(c),
        _ => KeyKind::Char(KeyInput::new(c).expect("printable")),
    }
}

/// A character key-down with modifiers.
pub fn chord_key(c: char, modifiers: Modifiers) -> KeyStroke {
    KeyStroke::down(kind_of(c)).with_modifiers(modifiers)
}

/// Empty macro table.
pub fn no_macros() -> Arc<MacroTable> {
    Arc::new(MacroTable::empty())
}
