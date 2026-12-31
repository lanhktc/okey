//! `ShellApp`: the floating button, the widget and its shortcuts.

use std::collections::HashMap;

use typing_engine::InputMode;

use super::{Effect, Question, ShellApp};
use crate::application::countdown::TimerForm;
use crate::application::date_form::{DateForm, DateInput};
use crate::application::launching::{OpenFailure, OpenRequest, UserClick};
use crate::application::month_page::{MonthInput, MonthPage};
use crate::application::text::{self, TextKey};
use crate::application::widget::{
    DroppedItem, PageView, ShortcutView, WidgetInput, WidgetLabels, WidgetView,
};
use crate::domain::floating::{ButtonPosition, Screen, button_visible, position_of};
use crate::domain::launcher::{AppShortcut, BOARD_CAPACITY, ShortcutId};
use crate::domain::settings::SettingChange;
use crate::domain::shortcut::{
    DropRejection, ShortcutHealth, ShortcutLabel, TargetKind, classify_address, classify_path,
};
use crate::domain::tray::{TrayGlyph, TrayStatus, TypingLabel};

/// The floating button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ButtonView {
    /// Whether it is on the screen.
    pub visible: bool,
    /// Picture, the same as in the tray.
    pub glyph: TrayGlyph,
    /// Typing method or legacy character set; `None` when Vietnamese is not being typed.
    pub label: Option<TypingLabel>,
    /// State in words, for screen readers.
    pub name: String,
    /// Where the user put it.
    pub position: Option<ButtonPosition>,
}

/// What is in the place of the typing options and the shortcuts.
pub(super) enum Page {
    Dates(DateForm),
    Month(MonthPage),
    Timer(TimerForm),
}

/// State of the open widget; nothing of it is stored.
#[derive(Default)]
pub(super) struct OpenWidget {
    health: HashMap<ShortcutId, ShortcutHealth>,
    message: Option<String>,
    pub(super) page: Option<Page>,
}

impl ShellApp {
    // ---- Floating button ---------------------------------------------------------------

    /// The floating button for the current state.
    pub fn button_view(&self) -> ButtonView {
        let full_screen = self.full_screen_window || self.full_screen_taskbar;
        let time_up = self.timer_label();
        ButtonView {
            visible: button_visible(self.settings.floating, full_screen) && !self.is_away(),
            glyph: self.tray.status().glyph(),
            label: time_up.or_else(|| {
                let is_typing = self.tray.status() == TrayStatus::Mode(InputMode::Vietnamese);
                is_typing.then(|| text::typing_label(&self.settings.input.typing, self.language()))
            }),
            name: match time_up {
                Some(label) => format!("{} · {}", label.text, self.tray_view().tooltip),
                None => self.tray_view().tooltip,
            },
            position: self.settings.floating.position,
        }
    }

    /// The button was clicked: opens the widget, or collapses the open one.
    pub fn button_clicked(&mut self) {
        if self.widget.is_some() {
            self.notice_timer();
            self.widget = None;
        } else {
            self.open_widget();
        }
    }

    /// The button was dragged; `corner` is its new upper left corner.
    pub fn button_moved(&mut self, corner: (i32, i32), screens: &[Screen]) {
        if let Some(position) = position_of(corner, screens) {
            self.change(SettingChange::ButtonPosition(Some(position)));
        }
    }

    /// The taskbar reports that a full-screen application appeared or left (F11 changes no
    /// window, so the input integration does not see it).
    pub fn full_screen_changed(&mut self, full_screen: bool) {
        if full_screen && !self.full_screen_taskbar {
            // WHY only this source: the widget is not to lie on top of a film or a game, but
            // the other one may also take the pictures of Alt+Tab for a full-screen window, and
            // the user switches windows to fetch something for the widget.
            self.widget = None;
        }
        self.full_screen_taskbar = full_screen;
        if !full_screen {
            self.full_screen_window = false;
        }
        // Windows does not report a focus change when the same window goes full screen.
        if let Some(input) = &mut self.input {
            // Stopped: nobody types through OKey, nothing to look at.
            let _stopped = input.recheck_context();
        }
        self.tell_offer();
    }

    // ---- Widget ------------------------------------------------------------------------

    /// Opens the widget, or brings it to the front. Called only for a user action.
    pub(super) fn open_widget(&mut self) {
        if self.removed {
            return;
        }
        self.come_back();
        self.effects.push(Effect::RaiseWidget);
        if self.widget.is_none() {
            self.new_widget();
        }
        self.notice_timer();
    }

    /// A widget as it is every time it opens.
    pub(super) fn new_widget(&mut self) {
        self.forget_seen_timer();
        self.widget = Some(OpenWidget::default());
        self.check_all();
    }

    /// The user switches the floating button on or off.
    pub(super) fn show_button(&mut self, is_on: bool) {
        if is_on {
            self.come_back();
        }
        self.change(SettingChange::FloatingButton(is_on));
    }

    pub(super) fn check_all(&mut self) {
        let all: Vec<_> = self.board.shortcuts().iter().map(|s| s.id).collect();
        self.check(&all);
    }

    /// Asks the host to look at targets on this computer. Targets on another computer are not
    /// touched before the user opens them.
    fn check(&mut self, ids: &[ShortcutId]) {
        let list: Vec<_> = self
            .board
            .shortcuts()
            .iter()
            .filter(|s| ids.contains(&s.id))
            .filter(|s| s.target.kind() != TargetKind::WebUrl && !s.target.is_network_path())
            .map(|s| (s.id, s.target.clone()))
            .collect();
        if !list.is_empty() {
            self.effects.push(Effect::CheckShortcuts(list));
        }
    }

    /// Results of [`Effect::CheckShortcuts`].
    pub fn shortcuts_checked(&mut self, results: Vec<(ShortcutId, ShortcutHealth)>) {
        if let Some(widget) = &mut self.widget {
            widget.health.extend(results);
        }
    }

    /// The widget to show, `None` when collapsed.
    pub fn widget_view(&self) -> Option<WidgetView> {
        let widget = self.widget.as_ref()?;
        let language = self.language();
        let shortcuts: Vec<_> = self
            .board
            .shortcuts()
            .iter()
            .map(|s| self.shortcut_view(s, widget))
            .collect();
        let storage = self.launcher_file.error.map(|e| self.save_note(e));
        let message = widget.message.as_deref().into_iter().chain(storage);
        let message = message.collect::<Vec<_>>().join(" ");
        Some(WidgetView {
            labels: WidgetLabels::new(language, self.style()),
            version: self.parts.system.version,
            clock: self.settings.utilities.clock.then_some(language),
            timer: self.timer_badge(),
            page: widget.page.as_ref().map(|p| match p {
                Page::Dates(dates) => PageView::Dates(dates.view(language)),
                Page::Month(month) => PageView::Month(month.view(language)),
                Page::Timer(form) => {
                    let countdown = self.countdown.as_ref();
                    PageView::Timer(form.view(countdown, &self.stopwatches, language))
                }
            }),
            method: (self.tray.mode() == InputMode::Vietnamese)
                .then_some(self.settings.input.typing.input_method),
            can_add: shortcuts.len() < BOARD_CAPACITY,
            hint: shortcuts
                .is_empty()
                .then(|| text::text(TextKey::WidgetEmpty, language)),
            shortcuts,
            message: (!message.is_empty()).then_some(message),
        })
    }

    fn shortcut_view(&self, s: &AppShortcut, widget: &OpenWidget) -> ShortcutView {
        let unknown = match s.target.kind() {
            TargetKind::WebUrl => Some(ShortcutHealth::Ok),
            _ if s.target.is_network_path() => Some(ShortcutHealth::NotChecked),
            _ => None,
        };
        let health = widget.health.get(&s.id).copied().or(unknown);
        ShortcutView {
            id: s.id,
            label: s.label.as_str().to_owned(),
            caption: text::shortcut_caption(s.label.as_str(), health, self.language()),
            kind: s.target.kind(),
            icon: s.icon.clone(),
            mark: s.target.site_mark(),
            health,
        }
    }

    fn say(&mut self, message: Option<String>) {
        if let Some(widget) = &mut self.widget {
            widget.message = message;
        }
    }

    /// The user did something in the widget. Without an open widget there is no user action,
    /// so nothing happens.
    pub fn widget_used(&mut self, input: WidgetInput) {
        // WHY: collapsing the widget ends typing a name; the name comes second and must not be
        // lost.
        if let WidgetInput::Rename(id, name) = &input {
            self.rename_shortcut(*id, name);
            return;
        }
        if self.widget.is_none() {
            return;
        }
        match input {
            WidgetInput::TypeVietnamese(method) => {
                self.change(SettingChange::InputMethod(method));
                // WHY even when Vietnamese is shown: a change to English may still be on its way.
                self.set_mode(InputMode::Vietnamese);
            }
            WidgetInput::TypeEnglish => self.set_mode(InputMode::English),
            WidgetInput::OpenSettings => self.open_settings(),
            WidgetInput::OpenTextTools => self.effects.push(Effect::OpenTextTools),
            WidgetInput::SwitchStyle => self.change(SettingChange::Style(self.style().next())),
            WidgetInput::OpenHomePage => self.open_home_page(),
            WidgetInput::Collapse => self.widget = None,
            WidgetInput::Open(id) => self.open_shortcut(id, UserClick(())),
            WidgetInput::Rename(..) => {}
            WidgetInput::AddShortcut => self.pick_shortcuts(),
            WidgetInput::Dates(input) => self.dates_used(input),
            WidgetInput::Month(input) => self.month_used(&input),
            WidgetInput::Timer(input) => self.timer_used(input),
            WidgetInput::Move(id, position) => {
                if self.board.move_to(id, position) {
                    self.save_board();
                }
            }
            WidgetInput::Delete(id) => {
                if let Some(s) = self.board.get(id) {
                    let question = text::delete_shortcut(s.label.as_str(), self.language());
                    self.ask(Question::DeleteShortcut(id), question);
                }
            }
        }
    }

    /// The user did something about converting dates.
    fn dates_used(&mut self, input: DateInput) {
        let has_button = self.settings.utilities.clock;
        let Some(widget) = &mut self.widget else {
            return;
        };
        match (&mut widget.page, input) {
            (Some(Page::Dates(_)), DateInput::Open(_) | DateInput::Close) => widget.page = None,
            (Some(Page::Dates(dates)), input) => dates.used(input),
            (page, DateInput::Open(time)) if has_button => {
                // From the calendar: about the day that is chosen there.
                let day = match page {
                    Some(Page::Month(month)) => Some(month.day()),
                    _ => time.date(),
                };
                widget.page = day.map(|d| Page::Dates(DateForm::new(d)));
            }
            _ => {}
        }
    }

    /// The user did something about the calendar.
    fn month_used(&mut self, input: &MonthInput) {
        let has_card = self.settings.utilities.clock;
        let Some(widget) = &mut self.widget else {
            return;
        };
        match (&mut widget.page, input) {
            (Some(Page::Month(_)), MonthInput::Open(_) | MonthInput::Close) => widget.page = None,
            (Some(Page::Month(month)), input) => month.used(input),
            (page, MonthInput::Open(time)) if has_card => {
                let day = match page {
                    Some(Page::Dates(dates)) => dates.day(),
                    _ => None,
                };
                if let Some(month) = MonthPage::new(time, day) {
                    widget.page = Some(Page::Month(month));
                }
            }
            _ => {}
        }
    }

    /// Shows the typing options and the shortcuts again.
    pub(super) fn close_page(&mut self) {
        if let Some(widget) = &mut self.widget {
            widget.page = None;
        }
    }

    /// The user confirmed deleting a shortcut. Its target is not touched.
    pub(super) fn delete_shortcut(&mut self, id: ShortcutId) {
        if self.board.remove(id) {
            self.say(None);
            self.launcher_file.forget = true;
            self.save_board();
        }
    }

    fn rename_shortcut(&mut self, id: ShortcutId, name: &str) {
        if ShortcutLabel::new(name).is_some_and(|label| self.board.rename(id, label)) {
            self.save_board();
        }
    }

    /// Items the user dropped on the widget, after they were looked at. That may take a while
    /// (slow drive, network): the widget can be collapsed by then.
    pub fn items_dropped(&mut self, items: Vec<DroppedItem>) {
        // The user sees where they went, or why not.
        self.close_page();
        let language = self.language();
        let mut added = Vec::new();
        let mut refused = Vec::new();
        for item in items {
            let name = match &item {
                DroppedItem::Path { path, .. } => {
                    let last = path.trim_end_matches('\\').rsplit('\\').next();
                    last.and_then(ShortcutLabel::new)
                }
                _ => None,
            };
            match self.add_dropped(item) {
                Ok(id) => added.push(id),
                Err(reason) => refused.push((name, reason)),
            }
        }
        if !added.is_empty() {
            self.save_board();
            self.check(&added);
        }
        let message = match refused.first() {
            Some((name, reason)) => {
                // Not in a notification, see `shortcut_opened`.
                let name = name.as_ref().filter(|_| self.widget.is_some());
                let name = name.map(ShortcutLabel::as_str);
                Some(text::drop_refused(
                    name,
                    *reason,
                    refused.len() - 1,
                    language,
                ))
            }
            None if added.is_empty() => None,
            None => Some(text::shortcuts_added(added.len(), language)),
        };
        if self.widget.is_some() {
            self.say(message);
        } else if let Some(message) = message {
            self.effects.push(Effect::Notify(message));
        }
    }

    /// Result of [`Effect::PickShortcuts`].
    pub fn shortcuts_picked(&mut self, result: Result<Vec<DroppedItem>, OpenFailure>) {
        self.picking = false;
        match result {
            // The same way as dropped items, and the same rules.
            Ok(items) => self.items_dropped(items),
            Err(OpenFailure::Cancelled) => {}
            Err(_) => self.say_key(TextKey::ShortcutsNotPicked),
        }
    }

    /// Lets the user choose shortcuts, one dialog at a time.
    fn pick_shortcuts(&mut self) {
        if self.parts.system.elevated {
            // WHY: a program started from the dialog would run as administrator too.
            self.say_key(TextKey::ExportElevated);
        } else if !std::mem::replace(&mut self.picking, true) {
            self.effects.push(Effect::PickShortcuts);
        }
    }

    fn say_key(&mut self, key: TextKey) {
        let message = text::text(key, self.language()).to_owned();
        self.say(Some(message));
    }

    fn add_dropped(&mut self, item: DroppedItem) -> Result<ShortcutId, DropRejection> {
        match item {
            DroppedItem::Path {
                path,
                is_folder,
                icon,
            } => {
                let target = classify_path(&path, is_folder)?;
                self.board.add(target, None, icon)
            }
            DroppedItem::Address { url, title } => {
                let target = classify_address(&url)?;
                let label = title.as_deref().and_then(|t| target.page_label(t));
                self.board.add(target, label, None)
            }
            DroppedItem::Unreadable => Err(DropRejection::Unreadable),
            DroppedItem::Unsupported => Err(DropRejection::Unsupported),
        }
    }

    // ---- Opening -----------------------------------------------------------------------

    /// Result of [`Effect::OpenTextTools`]. The window belongs to another process, which says
    /// itself what happens in it.
    pub fn text_tools_opened(&mut self, result: Result<(), OpenFailure>) {
        if result.is_err() {
            self.notify(TextKey::TextToolsNotOpened);
        }
    }

    /// The user clicked the version. The browser connects, not OKey.
    fn open_home_page(&mut self) {
        if self.parts.system.elevated {
            // WHY: as for shortcuts, the browser would run as administrator too.
            let message = text::text(TextKey::HomePageElevated, self.language()).to_owned();
            self.say(Some(message));
        } else if !std::mem::replace(&mut self.opening_home_page, true) {
            self.effects.push(Effect::OpenHomePage);
            self.say(None);
        }
    }

    /// Result of [`Effect::OpenHomePage`].
    pub fn home_page_opened(&mut self, result: Result<(), OpenFailure>) {
        self.opening_home_page = false;
        let message = match result {
            Ok(()) | Err(OpenFailure::Cancelled) => return,
            Err(failure) => text::open_failed(Some("GitHub"), failure, self.language()),
        };
        if self.widget.is_some() {
            self.say(Some(message));
        } else {
            self.effects.push(Effect::Notify(message));
        }
    }

    /// The only way to open a shortcut: it needs the proof of a user action.
    fn open_shortcut(&mut self, id: ShortcutId, click: UserClick) {
        let Some(shortcut) = self.board.get(id) else {
            return;
        };
        if self.parts.system.elevated {
            // WHY: whatever OKey opens would run as administrator too.
            let message = text::text(TextKey::OpenElevated, self.language()).to_owned();
            self.say(Some(message));
            return;
        }
        if self.opening.contains(&id) {
            // Still being opened: one program per request, however impatient the clicks.
            return;
        }
        self.opening.push(id);
        let request = OpenRequest::new(id, shortcut.target.clone(), click);
        self.effects.push(Effect::OpenShortcut(request));
        self.say(None);
    }

    /// Result of [`Effect::OpenShortcut`].
    pub fn shortcut_opened(&mut self, id: ShortcutId, result: Result<(), OpenFailure>) {
        self.opening.retain(|o| *o != id);
        let Some(shortcut) = self.board.get(id) else {
            return;
        };
        let message = match result {
            Ok(()) | Err(OpenFailure::Cancelled) => None,
            Err(failure) => {
                // WHY: Windows keeps notifications in a list of its own; names of shortcuts
                // stay in the widget and its file.
                let name = self.widget.is_some().then_some(shortcut.label.as_str());
                Some(text::open_failed(name, failure, self.language()))
            }
        };
        let health = match result {
            Ok(()) => Some(ShortcutHealth::Ok),
            Err(OpenFailure::NotFound) => Some(ShortcutHealth::Broken),
            Err(_) => None,
        };
        if let Some(widget) = &mut self.widget {
            widget.message = message;
            if let Some(health) = health {
                widget.health.insert(id, health);
            }
        } else if let Some(message) = message {
            // The widget closed meanwhile: the user still learns why nothing opened.
            self.effects.push(Effect::Notify(message));
        }
    }
}
