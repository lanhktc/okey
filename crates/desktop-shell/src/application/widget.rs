//! The widget as data: what it shows and what the user can do in it. The Win32 layer draws
//! this and reports input back.

use std::fmt;

use typing_engine::{InputMethod, InputMode};

use super::countdown::{TimerBadge, TimerInput, TimerView};
use super::date_form::{DateInput, DateView};
use super::month_page::{MonthInput, MonthView};
use super::text::{TextKey, text};
use crate::domain::language::UiLanguage;
use crate::domain::launcher::ShortcutId;
use crate::domain::shortcut::{IconSource, ShortcutHealth, TargetKind};

/// An item dropped on the widget, after the Windows layer looked at it.
#[derive(Clone, PartialEq, Eq)]
pub enum DroppedItem {
    /// A file or folder.
    Path {
        /// Full path.
        path: String,
        /// Whether it is a folder.
        is_folder: bool,
        /// Where its picture comes from.
        icon: Option<IconSource>,
    },
    /// A web address (dragged from a browser, or from a `.url` file).
    Address {
        /// Address.
        url: String,
        /// Its name, when known.
        title: Option<String>,
    },
    /// The item could not be read.
    Unreadable,
    /// Something else (text, a picture…).
    Unsupported,
}

impl fmt::Debug for DroppedItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Content-free: paths and addresses stay out of messages.
        f.write_str(match self {
            Self::Path { .. } => "Path",
            Self::Address { .. } => "Address",
            Self::Unreadable => "Unreadable",
            Self::Unsupported => "Unsupported",
        })
    }
}

/// What the user did in the widget.
#[derive(Clone, PartialEq, Eq)]
pub enum WidgetInput {
    /// Chose a mode.
    SetMode(InputMode),
    /// Chose a typing method.
    SetMethod(InputMethod),
    /// Opened the settings.
    OpenSettings,
    /// Opened the window that converts text.
    OpenTextTools,
    /// Clicked the version: the page of OKey.
    OpenHomePage,
    /// Pressed Esc or the collapse button.
    Collapse,
    /// Opened a shortcut (double click or Enter on it).
    Open(ShortcutId),
    /// Typed a new name.
    Rename(ShortcutId, String),
    /// Moved a shortcut to a position.
    Move(ShortcutId, usize),
    /// Asked to delete a shortcut.
    Delete(ShortcutId),
    /// Something about converting dates.
    Dates(DateInput),
    /// Something in the calendar.
    Month(MonthInput),
    /// Something about the countdown.
    Timer(TimerInput),
}

impl fmt::Debug for WidgetInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Without the typed name.
        f.write_str(match self {
            Self::SetMode(_) => "SetMode",
            Self::SetMethod(_) => "SetMethod",
            Self::OpenSettings => "OpenSettings",
            Self::OpenTextTools => "OpenTextTools",
            Self::OpenHomePage => "OpenHomePage",
            Self::Collapse => "Collapse",
            Self::Open(_) => "Open",
            Self::Rename(..) => "Rename",
            Self::Move(..) => "Move",
            Self::Delete(_) => "Delete",
            Self::Dates(_) => "Dates",
            Self::Month(_) => "Month",
            Self::Timer(_) => "Timer",
        })
    }
}

/// Text of the button with the version: what is seen, and below it what a click opens, for
/// screen readers.
pub fn version_and_page(version: &str, labels: &WidgetLabels) -> String {
    format!("v{version}\n{}", labels.home_page)
}

/// Entry of the menu of a shortcut.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemAction {
    /// Open.
    Open,
    /// Rename.
    Rename,
    /// One place towards the start.
    MoveBefore,
    /// One place towards the end.
    MoveAfter,
    /// Delete.
    Delete,
}

/// Fixed labels of the widget, access keys included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WidgetLabels {
    /// Window title.
    pub title: &'static str,
    /// Name of the choice of a mode.
    pub mode_group: &'static str,
    /// Name of the choice of a typing method.
    pub method_group: &'static str,
    /// Vietnamese mode.
    pub vietnamese: &'static str,
    /// English mode.
    pub english: &'static str,
    /// Telex.
    pub telex: &'static str,
    /// VNI.
    pub vni: &'static str,
    /// Name of the grid.
    pub shortcuts: &'static str,
    /// Settings.
    pub settings: &'static str,
    /// The window that converts text.
    pub text_tools: &'static str,
    /// What a click on the version opens.
    pub home_page: &'static str,
    /// Collapse.
    pub collapse: &'static str,
    /// Converting dates.
    pub dates: &'static str,
    /// The calendar.
    pub month: &'static str,
    /// The countdown.
    pub timer: &'static str,
    /// The countdown is over.
    pub time_up: &'static str,
    /// Heading of an empty board.
    pub empty_title: &'static str,
    /// Menu of a shortcut.
    pub item_menu: [(ItemAction, &'static str); 5],
}

impl WidgetLabels {
    pub(crate) fn new(language: UiLanguage) -> Self {
        let t = |key| text(key, language);
        Self {
            title: t(TextKey::WidgetTitle),
            mode_group: t(TextKey::WidgetMode),
            method_group: t(TextKey::WidgetMethod),
            vietnamese: t(TextKey::MenuVietnamese),
            english: t(TextKey::MenuEnglish),
            telex: t(TextKey::MethodTelex),
            vni: t(TextKey::WidgetVni),
            shortcuts: t(TextKey::WidgetShortcuts),
            settings: t(TextKey::WidgetSettings),
            text_tools: t(TextKey::WidgetTextTools),
            home_page: t(TextKey::WidgetHomePage),
            collapse: t(TextKey::WidgetCollapse),
            dates: t(TextKey::DatesTitle),
            month: t(TextKey::MonthPage),
            timer: t(TextKey::TimerTitle),
            time_up: t(TextKey::LabelTimeUp),
            empty_title: t(TextKey::WidgetEmptyTitle),
            item_menu: [
                (ItemAction::Open, t(TextKey::ShortcutOpen)),
                (ItemAction::Rename, t(TextKey::ShortcutRename)),
                (ItemAction::MoveBefore, t(TextKey::ShortcutMoveBefore)),
                (ItemAction::MoveAfter, t(TextKey::ShortcutMoveAfter)),
                (ItemAction::Delete, t(TextKey::ShortcutDelete)),
            ],
        }
    }
}

/// A shortcut as shown.
#[derive(Clone, PartialEq, Eq)]
pub struct ShortcutView {
    /// Identity.
    pub id: ShortcutId,
    /// Name (what renaming starts from).
    pub label: String,
    /// Name with its state, for sighted and screen-reader users alike.
    pub caption: String,
    /// Kind, for the general picture.
    pub kind: TargetKind,
    /// Its own picture.
    pub icon: Option<IconSource>,
    /// State; `None` while it is being looked at.
    pub health: Option<ShortcutHealth>,
}

/// A page in the widget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageView {
    /// Converting dates.
    Dates(DateView),
    /// The calendar of a month.
    Month(MonthView),
    /// The countdown.
    Timer(TimerView),
}

/// The open widget.
#[derive(Clone, PartialEq, Eq)]
pub struct WidgetView {
    /// Labels.
    pub labels: WidgetLabels,
    /// Product version.
    pub version: &'static str,
    /// Language of the line with the time and the dates; `None`: switched off. The window
    /// fills it in: the state does not change every minute.
    pub clock: Option<UiLanguage>,
    /// The countdown, below the time; `None`: switched off.
    pub timer: Option<TimerBadge>,
    /// What is in the place of the typing options and the shortcuts; `None`: nothing.
    pub page: Option<PageView>,
    /// Mode in effect.
    pub mode: InputMode,
    /// Typing method.
    pub method: InputMethod,
    /// Shortcuts in order.
    pub shortcuts: Vec<ShortcutView>,
    /// How to fill an empty board.
    pub hint: Option<&'static str>,
    /// Result of the last action, when there is something to say.
    pub message: Option<String>,
}

impl fmt::Debug for ShortcutView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ShortcutView")
            .field("id", &self.id)
            .field("kind", &self.kind)
            .field("health", &self.health)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for WidgetView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WidgetView")
            .field("mode", &self.mode)
            .field("shortcuts", &self.shortcuts)
            .finish_non_exhaustive()
    }
}
