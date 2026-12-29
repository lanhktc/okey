//! `InputCoordinator` aggregate root: decides, for each key, whether to pass it through or to
//! replace it with a delivery plan, and owns the single typing session.

use std::fmt;
use std::sync::Arc;

use typing_engine::{
    Decision, FieldContext, InputMode, InputSignal, MacroTable, ResetReason, TypingOptions,
    TypingSession,
};

use super::app_id::AppId;
use super::budget::{Micros, PENDING_CONTEXT_LIMIT};
use super::catalog::CompatProfileCatalog;
use super::channel::ChannelState;
use super::chord::{ChordAction, ToggleChordDetector};
use super::context::{
    FieldKind, FocusHint, FocusRole, FocusSnapshot, ForegroundContext, Fullscreen, Privilege,
    ProcessKey, Surface,
};
use super::delivery::{CaretTracker, DeliveryPlan, plan_delivery};
use super::events::InputEvent;
use super::keystroke::{KeyKind, KeyStroke};
use super::memory::AppModeMemory;
use super::mode::{ModeInputs, ModeSource, flip, resolve_mode};
use super::options::InputOptions;
use super::profile::{CompatProfile, DeliveryStrategy};
use super::support::{SupportStatus, evaluate_support};

/// The single outcome of one key.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(
    clippy::large_enum_variant,
    reason = "short-lived return value moved once; boxing would add an allocation on every key"
)]
pub enum KeyOutcome {
    /// Let the key reach the application unchanged.
    PassThrough,
    /// Swallow the key and apply this plan instead.
    Deliver(DeliveryPlan),
    /// Swallow the key: it was the key of the toggle chord.
    Consumed,
    /// Swallow the key of a toggle chord held with Alt or Win, and send a neutral mask key so
    /// the application does not see a bare Alt/Win tap (menu bar, Start menu).
    ConsumedWithMask,
}

/// Process-level and field-level context currently applied.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Applied {
    process: Option<ProcessKey>,
    app: Option<AppId>,
    fullscreen: Fullscreen,
    privilege: Privilege,
    field: FieldKind,
    focused_class: Option<Box<str>>,
}

impl Default for Applied {
    fn default() -> Self {
        Self {
            process: None,
            app: None,
            fullscreen: Fullscreen::Unknown,
            privilege: Privilege::Unknown,
            field: FieldKind::Unknown,
            focused_class: None,
        }
    }
}

/// The application whose mode is in effect: the last one that can own a mode. The taskbar and
/// OKey's own windows never replace it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct TypingApp {
    process: Option<ProcessKey>,
    app: Option<AppId>,
    fullscreen: Fullscreen,
}

/// A mode chosen by the user in one application (cleared when leaving it).
#[derive(Debug, Clone, PartialEq, Eq)]
struct UserChoice {
    process: Option<ProcessKey>,
    mode: InputMode,
    source: ModeSource,
    /// Chosen before the application was known: remember it once its context arrives.
    remember_pending: bool,
}

/// Aggregate root of the input integration. Lives on the input thread only.
pub struct InputCoordinator {
    session: TypingSession,
    options: InputOptions,
    catalog: Arc<CompatProfileCatalog>,
    memory: AppModeMemory,
    chord: ToggleChordDetector,
    mode: InputMode,
    mode_source: ModeSource,
    base_mode: InputMode,
    user_choice: Option<UserChoice>,
    focus: Option<FocusSnapshot>,
    pending_until: Option<Micros>,
    /// Counts the moments the focus may have moved inside the same window.
    field_epoch: u32,
    applied: Applied,
    typing_app: TypingApp,
    last_context: Option<ForegroundContext>,
    caret: CaretTracker,
    raw_word: bool,
    channel: ChannelState,
    delivery_failed_here: bool,
    support: SupportStatus,
    outbox: Vec<InputEvent>,
}

impl fmt::Debug for InputCoordinator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // WHY: content-free on purpose.
        f.debug_struct("InputCoordinator")
            .field("mode", &self.mode)
            .field("mode_source", &self.mode_source)
            .field("support", &self.support)
            .field("channel", &self.channel)
            .field("pending", &self.pending_until.is_some())
            .finish_non_exhaustive()
    }
}

impl InputCoordinator {
    /// Assembles the aggregate (use `InputCoordinatorFactory`, which validates first). The
    /// session must already use `options.initial_mode`.
    pub fn new(
        session: TypingSession,
        options: InputOptions,
        catalog: Arc<CompatProfileCatalog>,
        memory: AppModeMemory,
    ) -> Self {
        let mode = options.initial_mode;
        Self {
            session,
            chord: ToggleChordDetector::new(options.toggle_chord),
            options,
            catalog,
            memory,
            mode,
            mode_source: ModeSource::Default,
            base_mode: mode,
            user_choice: None,
            focus: None,
            pending_until: None,
            field_epoch: 0,
            applied: Applied::default(),
            typing_app: TypingApp {
                process: None,
                app: None,
                fullscreen: Fullscreen::Unknown,
            },
            last_context: None,
            caret: CaretTracker::default(),
            raw_word: false,
            channel: ChannelState::Active,
            delivery_failed_here: false,
            support: SupportStatus::Supported,
            outbox: Vec::new(),
        }
    }

    /// Effective mode.
    pub fn mode(&self) -> InputMode {
        self.mode
    }

    /// Why the effective mode is in effect.
    pub fn mode_source(&self) -> ModeSource {
        self.mode_source
    }

    /// Support status of the current window.
    pub fn support(&self) -> SupportStatus {
        self.support
    }

    /// Characters of the word being composed in the engine (count only).
    pub fn composing_len(&self) -> usize {
        self.session.composing_len()
    }

    /// The profile catalog in effect.
    pub fn catalog(&self) -> &CompatProfileCatalog {
        &self.catalog
    }

    /// The per-application memory, least recently used first.
    pub fn memory_snapshot(&self) -> Vec<(AppId, InputMode)> {
        self.memory.snapshot()
    }

    /// Options in effect.
    pub fn options(&self) -> &InputOptions {
        &self.options
    }

    /// Counter a context has to carry to speak about the present field.
    pub fn field_epoch(&self) -> u32 {
        self.field_epoch
    }

    /// Takes the events raised since the last call.
    pub fn take_events(&mut self) -> Vec<InputEvent> {
        std::mem::take(&mut self.outbox)
    }

    /// The input thread saw the focused field (on every key). A different field resets the
    /// session before the key is processed.
    pub fn on_focus(&mut self, snapshot: FocusSnapshot, now: Micros) {
        if self
            .focus
            .is_some_and(|f| f.target == snapshot.target && f.hint == snapshot.hint)
        {
            return;
        }
        self.focus = Some(snapshot);
        self.reset(ResetReason::WindowChanged);
        self.apply_engine_mode();
        self.caret.focus_gained();
        self.pending_until = None;
        self.raw_word = false;
        // WHY: the taskbar and File Explorer windows share one process, so a window that owns a
        // mode is also "new" when the typing application is still another process.
        let owns_mode = snapshot.surface == Surface::Application;
        if self.applied.process != Some(snapshot.process)
            || (owns_mode && self.typing_app.process != Some(snapshot.process))
        {
            let cached = self
                .last_context
                .clone()
                .filter(|c| c.process == snapshot.process && c.surface == snapshot.surface);
            match cached {
                Some(ctx) => self.apply_process_level(&ctx),
                None => self.enter_unknown_process(snapshot.process, owns_mode),
            }
        }
        self.applied.field = match snapshot.hint {
            FocusHint::Win32Edit { password: true } | FocusHint::SignInDialog => {
                FieldKind::Password
            }
            FocusHint::Win32Edit { password: false } => FieldKind::Normal,
            _ => FieldKind::Unknown,
        };
        self.applied.focused_class = None;
        match self
            .last_context
            .clone()
            .filter(|c| c.target == snapshot.target && c.field_epoch == self.field_epoch)
        {
            Some(ctx) => self.apply_field_level(&ctx, false),
            None if self.must_wait_for_context(snapshot.hint) => {
                self.pending_until = Some(now.saturating_add(PENDING_CONTEXT_LIMIT));
            }
            None => {}
        }
    }

    /// A context computed by the context thread arrived. `current` is the focus the input
    /// thread reads at that moment: a context for another process (computed before a later
    /// focus change) is only cached, never applied.
    pub fn on_context(
        &mut self,
        context: ForegroundContext,
        now: Micros,
        current: Option<FocusSnapshot>,
    ) {
        if let Some(focus) = current {
            self.on_focus(focus, now);
        }
        self.last_context = Some(context.clone());
        if self.focus.is_some_and(|f| f.process != context.process) {
            return;
        }
        self.apply_process_level(&context);
        if self.focus.is_some_and(|f| f.target == context.target) {
            self.apply_field_level(&context, true);
        }
    }

    /// One key event.
    pub fn on_key(&mut self, key: KeyStroke, now: Micros) -> KeyOutcome {
        if key.injected_by_okey {
            return KeyOutcome::PassThrough;
        }
        match self.chord.observe(&key) {
            ChordAction::Toggle => {
                self.user_sets_mode(flip(self.mode), ModeSource::UserToggle);
                return KeyOutcome::PassThrough;
            }
            ChordAction::ToggleAndConsume => {
                self.user_sets_mode(flip(self.mode), ModeSource::UserToggle);
                let held = self.options.toggle_chord.shortcut().modifiers;
                return if held.alt || held.win {
                    KeyOutcome::ConsumedWithMask
                } else {
                    KeyOutcome::Consumed
                };
            }
            ChordAction::Consume => return KeyOutcome::Consumed,
            ChordAction::None => {}
        }
        if !key.is_down() || !self.support.is_supported() {
            return KeyOutcome::PassThrough;
        }
        if key.modifiers.has_command_modifier() && !matches!(key.kind, KeyKind::Modifier(_)) {
            // WHY: Ctrl+Left / Ctrl+Home move the caret too; the address-bar strategy must
            // know it is no longer at the end.
            if let KeyKind::Navigation(n) = key.kind {
                self.caret.on_navigation(n);
            }
            self.reset(ResetReason::CaretMoved);
            return KeyOutcome::PassThrough;
        }
        let signal = match key.kind {
            KeyKind::Char(k) => InputSignal::Char(k),
            KeyKind::Boundary(c) => InputSignal::WordBoundary(c),
            KeyKind::Backspace => InputSignal::Backspace,
            KeyKind::Navigation(n) => {
                self.caret.on_navigation(n);
                self.reset(ResetReason::CaretMoved);
                return KeyOutcome::PassThrough;
            }
            KeyKind::Modifier(_) => return KeyOutcome::PassThrough,
            KeyKind::Function(_) | KeyKind::Other => {
                self.reset(ResetReason::CaretMoved);
                return KeyOutcome::PassThrough;
            }
        };
        if let Some(until) = self.pending_until {
            if now < until {
                match signal {
                    InputSignal::Char(_) => self.raw_word = true,
                    // WHY: the wait is for the field focused last, not for the one in between.
                    InputSignal::WordBoundary('\t') => {
                        self.raw_word = false;
                        self.field_may_have_changed(now);
                    }
                    _ => {}
                }
                return KeyOutcome::PassThrough;
            }
            self.pending_until = None;
        }
        if self.raw_word {
            // WHY: letters of this word reached the application untouched while waiting for the
            // context; starting the engine mid-word would transform a fragment.
            match signal {
                InputSignal::WordBoundary(_) => self.raw_word = false,
                _ => return KeyOutcome::PassThrough,
            }
        }
        let outcome = self.process(signal);
        if signal == InputSignal::WordBoundary('\t') {
            self.field_may_have_changed(now);
        }
        outcome
    }

    /// A mouse button was pressed.
    pub fn on_mouse_click(&mut self, now: Micros) {
        self.chord.taint();
        self.caret.on_click();
        self.reset(ResetReason::MouseClick);
        self.field_may_have_changed(now);
    }

    /// Tab or a click may move the focus to another field inside the same window, whose kind
    /// (password?) only UI Automation knows: wait for a fresh context again. Without a new
    /// context (the focus did not move) the known field kind still holds afterwards.
    fn field_may_have_changed(&mut self, now: Micros) {
        let plain = self.profile().flags.plain_fields;
        if self.focus.is_some_and(|f| f.hint.is_asked_about(plain)) {
            self.field_epoch = self.field_epoch.wrapping_add(1);
            self.pending_until = Some(now.saturating_add(PENDING_CONTEXT_LIMIT));
        }
    }

    /// The plan was not (fully) delivered: reset, report, and in an
    /// application of unknown privilege stop serving it.
    pub fn on_delivery_failed(&mut self, strategy: DeliveryStrategy) {
        self.reset(ResetReason::CaretMoved);
        let profile = self.profile().id.clone();
        self.outbox
            .push(InputEvent::DeliveryFailed { strategy, profile });
        if self.applied.privilege == Privilege::Unknown {
            self.delivery_failed_here = true;
            self.refresh_support();
        }
    }

    /// Processing exceeded the budget: the key was passed through.
    pub fn on_budget_exceeded(&mut self) {
        self.reset(ResetReason::CaretMoved);
        self.outbox.push(InputEvent::KeyPassedThroughOnBudget);
    }

    /// The key channel changed state.
    pub fn set_channel_state(&mut self, state: ChannelState) {
        self.channel = state;
        self.refresh_support();
    }

    /// New options (already validated). The word being typed is dropped only if the engine
    /// options changed.
    pub fn set_options(&mut self, options: InputOptions) {
        if options.toggle_chord != self.options.toggle_chord {
            self.chord = ToggleChordDetector::new(options.toggle_chord);
        }
        self.options = options;
        self.apply_engine_mode();
        self.refresh_mode();
    }

    /// Mode chosen from the tray icon.
    pub fn set_mode_from_tray(&mut self, mode: InputMode) {
        self.user_sets_mode(mode, ModeSource::Tray);
    }

    /// New macro table snapshot.
    pub fn replace_macros(&mut self, table: Arc<MacroTable>) {
        self.session.replace_macros(table);
    }

    /// New profile catalog (user exceptions changed).
    pub fn set_catalog(&mut self, catalog: Arc<CompatProfileCatalog>) {
        self.catalog = catalog;
        self.refresh_mode();
    }

    /// New per-application memory from desktop-shell (entries removed in settings).
    pub fn replace_mode_memory(&mut self, snapshot: Vec<(AppId, InputMode)>) {
        self.memory = AppModeMemory::from_snapshot(snapshot);
        self.refresh_mode();
    }

    fn process(&mut self, signal: InputSignal) -> KeyOutcome {
        let catalog = Arc::clone(&self.catalog);
        let profile = catalog.resolve(self.applied.app.as_ref());
        if profile.strategy == DeliveryStrategy::PassOnly {
            return KeyOutcome::PassThrough;
        }
        let app = self.applied.app.as_ref();
        let no_capitals = profile.flags.capitalization_excluded
            || app.is_some_and(|a| self.options.is_without_capitals(a));
        let field = match self.applied.field {
            FieldKind::Password => FieldContext::Password,
            FieldKind::Normal | FieldKind::Unknown if no_capitals => {
                FieldContext::CapitalizationExcluded
            }
            FieldKind::Normal | FieldKind::Unknown => FieldContext::Normal,
        };
        let boundary = match signal {
            InputSignal::WordBoundary(c) => Some(c),
            _ => None,
        };
        match self.session.process(signal, field) {
            Decision::PassThrough => KeyOutcome::PassThrough,
            Decision::Replace { delete, insert } => {
                let role = self.focus_role(profile);
                KeyOutcome::Deliver(plan_delivery(
                    profile, role, self.caret, delete, insert, boundary,
                ))
            }
        }
    }

    fn profile(&self) -> &CompatProfile {
        self.catalog.resolve(self.applied.app.as_ref())
    }

    fn focus_role(&self, profile: &CompatProfile) -> FocusRole {
        match &self.applied.focused_class {
            Some(class) if profile.is_address_bar_class(class) => FocusRole::AddressBar,
            Some(_) => FocusRole::Other,
            None if self.focus.is_some_and(|f| f.hint == FocusHint::ChromiumUi) => {
                FocusRole::AddressBar
            }
            None => FocusRole::Other,
        }
    }

    fn in_address_bar(&self) -> bool {
        self.focus_role(self.profile()) == FocusRole::AddressBar
    }

    fn must_wait_for_context(&self, hint: FocusHint) -> bool {
        hint.waits_for_field_kind()
            || (!matches!(hint, FocusHint::Win32Edit { .. }) && self.profile().flags.needs_uia)
    }

    fn enter_unknown_process(&mut self, process: ProcessKey, owns_mode: bool) {
        // WHY: the mode stays as it is until the context arrives, so a game does not flip the
        // tray icon twice; privilege is unknown, which is still served.
        self.applied.process = Some(process);
        self.applied.app = None;
        self.applied.privilege = Privilege::Unknown;
        self.applied.fullscreen = Fullscreen::Unknown;
        if owns_mode && self.typing_app.process != Some(process) {
            self.typing_app = TypingApp {
                process: Some(process),
                app: None,
                fullscreen: Fullscreen::Unknown,
            };
        }
        self.delivery_failed_here = false;
        self.refresh_support();
    }

    fn apply_process_level(&mut self, ctx: &ForegroundContext) {
        let changed = self.applied.process != Some(ctx.process) || self.applied.app != ctx.app;
        let updated =
            self.applied.fullscreen != ctx.fullscreen || self.applied.privilege != ctx.privilege;
        self.applied.process = Some(ctx.process);
        self.applied.app = ctx.app.clone();
        self.applied.fullscreen = ctx.fullscreen;
        self.applied.privilege = ctx.privilege;
        if changed {
            self.delivery_failed_here = false;
        }
        if ctx.surface == Surface::Application {
            self.enter_typing_app(ctx);
        }
        if changed || updated {
            self.refresh_support();
            self.outbox.push(InputEvent::ForegroundChanged {
                fullscreen: ctx.fullscreen,
                support: self.support,
            });
        }
    }

    /// Makes `ctx` the application whose mode is in effect.
    fn enter_typing_app(&mut self, ctx: &ForegroundContext) {
        let changed =
            self.typing_app.process != Some(ctx.process) || self.typing_app.app != ctx.app;
        let updated = self.typing_app.fullscreen != ctx.fullscreen;
        self.typing_app = TypingApp {
            process: Some(ctx.process),
            app: ctx.app.clone(),
            fullscreen: ctx.fullscreen,
        };
        if changed {
            self.on_application_changed(ctx);
        }
        if changed || updated {
            self.refresh_mode();
        }
    }

    /// Applies what the context says about the field. The caret position is taken only from
    /// a context that just arrived (`fresh`): a cached one may predate a focus change.
    fn apply_field_level(&mut self, ctx: &ForegroundContext, fresh: bool) {
        if ctx.field_epoch != self.field_epoch {
            return;
        }
        // WHY: "unknown" for the same window means that UI Automation failed to answer this
        // time. A field known to be a password field stays one until a definite answer, and
        // without a possible change of field everything known stays.
        let nothing_changed = self.pending_until.is_none() && self.applied.focused_class.is_some();
        if fresh
            && ctx.field == FieldKind::Unknown
            && (nothing_changed || self.applied.field == FieldKind::Password)
        {
            return;
        }
        let was_elsewhere = self.applied.focused_class.is_some() && !self.in_address_bar();
        self.applied.field = ctx.field;
        self.applied.focused_class = ctx.focused_class.clone();
        // WHY: page and address bar are one window in some browsers. What happened to the caret
        // in the page says nothing about the address bar, which selects its text on focus.
        if fresh && was_elsewhere && self.in_address_bar() {
            self.caret.focus_gained();
        }
        if fresh && ctx.caret_at_end == Some(true) {
            self.caret.seen_at_end();
        }
        // WHY: an answer that still does not know the field kind of a web field keeps the
        // wait running until its deadline.
        let still_unknown = ctx.field == FieldKind::Unknown
            && self
                .focus
                .is_some_and(|f| self.must_wait_for_context(f.hint));
        if !still_unknown {
            self.pending_until = None;
        }
    }

    /// The user's own choice in another application ends when leaving it;
    /// a choice made before this application was known is remembered now.
    fn on_application_changed(&mut self, ctx: &ForegroundContext) {
        match self.user_choice.as_mut() {
            Some(choice) if choice.process == Some(ctx.process) => {
                if choice.remember_pending {
                    choice.remember_pending = false;
                    let mode = choice.mode;
                    self.remember(ctx.app.clone(), mode);
                }
            }
            Some(_) => self.user_choice = None,
            None => {}
        }
    }

    fn user_sets_mode(&mut self, mode: InputMode, source: ModeSource) {
        let app = self.typing_app.app.clone();
        self.user_choice = Some(UserChoice {
            process: self.typing_app.process,
            mode,
            source,
            remember_pending: app.is_none(),
        });
        // WHY: switching inside a full-screen game (e.g. for its chat) must not change the
        // mode restored when leaving the game.
        if !self.fullscreen_game() {
            self.base_mode = mode;
        }
        self.remember(app, mode);
        self.set_effective(mode, source);
    }

    fn remember(&mut self, app: Option<AppId>, mode: InputMode) {
        if self.options.remember_per_app
            && let Some(app) = app
            && self.memory.remember(app.clone(), mode)
        {
            self.outbox
                .push(InputEvent::AppModeRemembered { app, mode });
        }
    }

    fn fullscreen_game(&self) -> bool {
        self.options.auto_english_fullscreen
            && self.typing_app.fullscreen == Fullscreen::Yes
            && self
                .catalog
                .resolve(self.typing_app.app.as_ref())
                .auto_english_when_fullscreen()
            && !self
                .typing_app
                .app
                .as_ref()
                .is_some_and(|a| self.options.is_game_exception(a))
    }

    fn refresh_mode(&mut self) {
        let app = self.typing_app.app.clone();
        let fullscreen_game = self.fullscreen_game();
        let remembered = if self.options.remember_per_app {
            app.as_ref().and_then(|a| self.memory.recall(a))
        } else {
            None
        };
        let user_choice_here = self
            .user_choice
            .as_ref()
            .filter(|c| c.process == self.typing_app.process)
            .map(|c| (c.mode, c.source));
        let (mode, source) = resolve_mode(ModeInputs {
            user_choice_here,
            fullscreen_game,
            remembered,
            base: self.base_mode,
        });
        self.set_effective(mode, source);
    }

    fn set_effective(&mut self, mode: InputMode, source: ModeSource) {
        self.mode_source = source;
        if mode == self.mode {
            return;
        }
        self.mode = mode;
        self.apply_engine_mode();
        self.outbox.push(InputEvent::ModeChanged { mode, source });
    }

    /// Options of the engine for the window that has the keyboard. In windows of OKey itself
    /// nothing expands and nothing is capitalized: there the user types the key of a macro, or
    /// the name of an application.
    fn engine_options(&self) -> TypingOptions {
        let mut options = self.options.typing_with_mode(self.mode);
        let is_own = |f: FocusSnapshot| f.surface == Surface::TaskbarOrSelf;
        if self.focus.is_some_and(is_own) {
            options.macros = false;
            options.macros_in_english = false;
            options.auto_capitalize = false;
        }
        options
    }

    fn apply_engine_mode(&mut self) {
        // WHY: options were validated by the factory/service; on the impossible error the
        // engine keeps its previous options, which is the safe side.
        if self.session.set_options(self.engine_options()).is_err() {
            self.reset(ResetReason::OptionsChanged);
        }
    }

    fn refresh_support(&mut self) {
        let status = evaluate_support(
            self.applied.privilege,
            self.channel,
            self.delivery_failed_here,
        );
        if status == self.support {
            return;
        }
        self.support = status;
        match status {
            SupportStatus::Supported => self.outbox.push(InputEvent::TargetSupported),
            SupportStatus::Unsupported(reason) => {
                self.reset(ResetReason::WindowChanged);
                self.outbox.push(InputEvent::TargetUnsupported { reason });
            }
        }
    }

    fn reset(&mut self, reason: ResetReason) {
        self.session
            .process(InputSignal::Reset(reason), FieldContext::Normal);
    }
}
