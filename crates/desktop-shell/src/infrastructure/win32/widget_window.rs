//! The widget window: how to type, the shortcuts, settings, collapse. Created when opened, destroyed when
//! collapsed; it decides nothing itself.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::ptr::{null, null_mut};

use typing_engine::InputMethod;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    COLOR_3DFACE, HBRUSH, InvalidateRect, RDW_ALLCHILDREN, RDW_UPDATENOW, RedrawWindow,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetDoubleClickTime, GetFocus, SetFocus, VK_DELETE, VK_F2, VK_LEFT, VK_RETURN, VK_RIGHT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BN_CLICKED, BS_AUTORADIOBUTTON, BS_PUSHBUTTON, BS_PUSHLIKE, CreateWindowExW, DefWindowProcW,
    DestroyWindow, GWL_STYLE, GetClientRect, GetWindowRect, IDC_ARROW, IDCANCEL, IsChild,
    LoadCursorW, PostMessageW, RegisterClassExW, SW_SHOW, SW_SHOWNOACTIVATE, SetForegroundWindow,
    SetWindowLongPtrW, ShowWindow, WA_INACTIVE, WM_ACTIVATE, WM_APP, WM_CAPTURECHANGED, WM_CLOSE,
    WM_COMMAND, WM_CONTEXTMENU, WM_CTLCOLOREDIT, WM_CTLCOLORLISTBOX, WM_CTLCOLORSTATIC,
    WM_DPICHANGED, WM_DRAWITEM, WM_ERASEBKGND, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_NOTIFY, WM_SETCURSOR, WM_SETFOCUS, WM_SYSCOLORCHANGE, WM_THEMECHANGED, WM_TIMER,
    WNDCLASSEXW, WS_BORDER, WS_EX_COMPOSITED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_GROUP, WS_POPUP,
    WS_TABSTOP,
};

use super::carry::{self, Release};
use super::controls::{
    Area, all_at_once, create, cursor, place, round_corners, set_check, set_text, show, text_of,
    work_area,
};
use super::drop_target::DropArea;
use super::grid_events::{GridEvent, read_notification};
use super::group_box::{create_group, name_group};
use super::item_menu::ItemMenu;
use super::paint::is_high_contrast;
use super::theme::{self, ButtonLook, CardPart, Look, Theme, TodayCard, icon};
use super::widget_board::{Board, TIMER_MOVE};
use super::widget_clock::{self, Clock, ID_MONTH, ID_TIMER};
use super::widget_keys::WidgetKeys;
use super::widget_page::Panel;
use super::widget_place::beside;
use super::{host, system, wide};
use crate::application::clock::ClockTime;
use crate::application::countdown::{TimerInput, TimerPart, TimerState};
use crate::application::date_form::DateInput;
use crate::application::month_page::MonthInput;
use crate::application::widget::{ItemAction, PageView, WidgetInput, WidgetView, version_and_page};
use crate::domain::launcher::ShortcutId;

#[path = "widget_layout.rs"]
mod layout;
#[path = "widget_proc.rs"]
mod proc;
#[cfg(test)]
#[path = "widget_test_api.rs"]
mod test_api;
#[path = "widget_used.rs"]
mod used;

use self::proc::register_class;

/// Window class.
const CLASS: &str = "OkeyWidget";
/// A control was used (posted: handling it may destroy the control).
const WM_OKEY_USED: u32 = WM_APP + 1;
/// Inputs wait in [`INPUTS`].
const WM_OKEY_INPUTS: u32 = WM_APP + 2;
/// Load a few more pictures.
const WM_OKEY_ICONS: u32 = WM_APP + 3;
/// Take items from other windows from now on.
const WM_OKEY_ACCEPT: u32 = WM_APP + 4;

const ID_ENGLISH: usize = 12;
const ID_TELEX: usize = 13;
const ID_VNI: usize = 14;
const ID_GRID: usize = 15;
const ID_SETTINGS: usize = 17;
const ID_TEXT_TOOLS: usize = 18;
const ID_DATES: usize = 19;
const ID_HOME: usize = 20;
const ID_ADD: usize = 21;
const ID_STYLE: usize = 24;
/// Also what Esc sends.
#[allow(
    clippy::cast_sign_loss,
    reason = "IDCANCEL is a small positive constant"
)]
const ID_COLLAPSE: usize = IDCANCEL as usize;

// Lengths at 96 DPI.
const SIZE: (i32, i32) = (420, 410);
const MARGIN: i32 = 10;
const GAP: i32 = 6;
const LINE: i32 = 28;
/// The choice of how to type: what OKey is for comes first and is large.
const MODES: i32 = 38;
/// The card with the time, and how much taller the widget is with it.
const CLOCK: i32 = 34;
const CLOCK_ROOM: i32 = 32;
/// Height of the button on it.
const ON_CARD: i32 = 24;
const MESSAGE_HEIGHT: i32 = 34;
/// Between the widget and the button.
const BESIDE: i32 = 8;

const SETTINGS: ButtonLook = ButtonLook::Action(Some(icon::SETTINGS));
const TEXT_TOOLS: ButtonLook = ButtonLook::Action(Some(icon::CHARACTERS));
const STYLE: ButtonLook = ButtonLook::Icon(icon::LOOKS);
const COLLAPSE: ButtonLook = ButtonLook::Action(Some(icon::COLLAPSE));

thread_local! {
    /// What the user did, handled after the control that reported it has returned.
    static INPUTS: RefCell<VecDeque<WidgetInput>> = const { RefCell::new(VecDeque::new()) };
}

/// Queues an input for the open widget.
fn queue(window: HWND, input: WidgetInput) {
    // While the thread ends, its queue may already be gone: nobody would read it.
    let _gone = INPUTS.try_with(|q| q.borrow_mut().push_back(input));
    // SAFETY: plain values.
    unsafe { PostMessageW(window, WM_OKEY_INPUTS, 0, 0) };
}

/// Next queued input.
pub(super) fn next_input() -> Option<WidgetInput> {
    INPUTS.with(|q| q.borrow_mut().pop_front())
}

/// The open widget; dropping it destroys the window with everything in it.
pub(super) struct WidgetWindow {
    /// Declared first: withdrawn while the window still exists.
    drop_area: Option<DropArea>,
    board: Board,
    window: HWND,
    clock: Clock,
    /// Opens and closes the page that converts dates.
    dates: HWND,
    panel: Option<Panel>,
    /// Midnight of the day that was told last.
    today: Cell<Option<ClockTime>>,
    /// Names the choice of how to type, for screen readers.
    ways: HWND,
    /// The ways to type side by side; without a typing method: English.
    choices: [(HWND, Option<InputMethod>); 3],
    grid_label: HWND,
    message: HWND,
    settings: HWND,
    text_tools: HWND,
    /// Changes to the other look.
    switch_style: HWND,
    collapse: HWND,
    version: HWND,
    shown: Option<WidgetView>,
    /// The shortcut clicked last, and when.
    clicked: Option<(ShortcutId, u64)>,
    /// The click going on only ends typing a name.
    click_ends_name: bool,
    theme: Theme,
}

impl WidgetWindow {
    /// Creates the widget, hidden, beside the floating button.
    #[allow(clippy::cast_sign_loss, reason = "style bits")]
    pub(super) fn open(view: WidgetView, button: Option<RECT>) -> Option<Self> {
        register_class();
        INPUTS.with(|q| q.borrow_mut().clear());
        let (class, title) = (wide(CLASS), wide(view.labels.title));
        let work = match button {
            Some(b) => work_area(POINT {
                x: b.left,
                y: b.top,
            }),
            None => work_area(cursor()),
        };
        // SAFETY: NUL-terminated texts that outlive the call; class registered above.
        let window = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_COMPOSITED,
                class.as_ptr(),
                title.as_ptr(),
                WS_POPUP | WS_BORDER,
                work.left,
                work.top,
                0,
                0,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            )
        };
        if window.is_null() {
            return None;
        }
        // In high contrast the strong edge stays.
        if !is_high_contrast() && round_corners(window) {
            // Windows then draws its own edge around it.
            // SAFETY: valid window; only the style of its frame changes.
            unsafe { SetWindowLongPtrW(window, GWL_STYLE, WS_POPUP as isize) };
        }
        // SAFETY: valid window.
        let theme = Theme::new(window, unsafe { GetDpiForWindow(window) }.max(96));
        let font = &theme.font;
        let size = (
            font.scale(SIZE.0).min(work.right - work.left),
            font.scale(height_of(&view)).min(work.bottom - work.top),
        );
        let (x, y) = beside(button, size, work, font.scale(BESIDE));
        place(
            window,
            Area {
                x,
                y,
                width: size.0,
                height: size.1,
            },
        );
        let l = &view.labels;
        let choice = |text, id, group| {
            let style = (BS_AUTORADIOBUTTON | BS_PUSHLIKE) as u32 | WS_TABSTOP | group;
            let button = create(window, "BUTTON", text, style, id);
            theme.dress(button, Look::Button(ButtonLook::Mode));
            button
        };
        let button = |text, id, look| {
            let style = BS_PUSHBUTTON as u32 | WS_TABSTOP;
            let button = create(window, "BUTTON", text, style, id);
            theme.dress(button, Look::Button(look));
            button
        };
        let ways = create_group(window, l.ways);
        let choices = [
            (
                choice(l.telex, ID_TELEX, WS_GROUP),
                Some(InputMethod::Telex),
            ),
            (choice(l.vni, ID_VNI, 0), Some(InputMethod::Vni)),
            (choice(l.english, ID_ENGLISH, 0), None),
        ];
        // The order of the Tab key is the one on the card; what lies on it comes before it.
        let clock = Clock::new(window, &theme);
        let dates = button(l.dates, ID_DATES, dates_look(false));
        theme.put_on_paper(dates);
        clock.goes_behind(dates);
        // Not visible (no size): it names the grid for screen readers and its access key.
        let grid_label = create(window, "STATIC", l.shortcuts, WS_GROUP, 0);
        let board = Board::new(window, (ID_GRID, ID_ADD), grid_label, &theme);
        // SS_NOPREFIX: a name with `&` is shown as it is.
        let message = create(window, "STATIC", "", 0x0080, 0);
        let settings = button(l.settings, ID_SETTINGS, SETTINGS);
        let text_tools = button(l.text_tools, ID_TEXT_TOOLS, TEXT_TOOLS);
        let switch_style = button(l.switch_style, ID_STYLE, STYLE);
        let version = version_and_page(view.version, l);
        let version = button(&version, ID_HOME, ButtonLook::Home);
        let collapse = button(l.collapse, ID_COLLAPSE, COLLAPSE);
        let mut this = Self {
            drop_area: None,
            board,
            window,
            clock,
            dates,
            panel: None,
            today: Cell::new(None),
            ways,
            choices,
            grid_label,
            message,
            settings,
            text_tools,
            switch_style,
            collapse,
            version,
            shown: None,
            clicked: None,
            click_ends_name: false,
            theme,
        };
        this.apply_font();
        this.show(view);
        // Taking items from other windows needs OLE, which takes a while: the widget appears
        // first.
        // SAFETY: plain values.
        unsafe { PostMessageW(window, WM_OKEY_ACCEPT, 0, 0) };
        Some(this)
    }

    pub(super) fn handle(&self) -> HWND {
        self.window
    }

    /// Makes the widget visible, in front, with the keyboard on the shortcuts.
    pub(super) fn raise(&self) {
        // SAFETY: valid window of this thread.
        unsafe {
            ShowWindow(self.window, SW_SHOW);
            SetForegroundWindow(self.window);
        }
        self.take_focus();
        self.draw_now();
    }

    /// Makes the widget visible, in front, while the keyboard stays where the user is typing.
    pub(super) fn show_quietly(&self) {
        // SAFETY: valid window of this thread.
        unsafe { ShowWindow(self.window, SW_SHOWNOACTIVATE) };
        self.draw_now();
    }

    fn draw_now(&self) {
        // WHY: painting comes after every waiting message, and loading pictures and OLE is
        // waiting: the user would look at an empty frame until then.
        let now = RDW_ALLCHILDREN | RDW_UPDATENOW;
        // SAFETY: valid window of this thread.
        unsafe { RedrawWindow(self.window, null(), null_mut(), now) };
    }

    /// Puts the keyboard on the shortcuts, or on what is in their place.
    pub(super) fn take_focus(&self) {
        if let Some(panel) = &self.panel {
            panel.take_focus();
            return;
        }
        self.board.grid.select_something();
        // SAFETY: valid window of this thread.
        unsafe { SetFocus(self.board.grid.handle()) };
    }

    /// Shows `view`.
    pub(super) fn show(&mut self, view: WidgetView) {
        let moves = self.shown.as_ref().is_none_or(|old| {
            old.labels != view.labels
                || old.message.is_some() != view.message.is_some()
                || old.clock.is_some() != view.clock.is_some()
                || shape_of(old) != shape_of(&view)
        });
        if moves {
            // Controls come, go and change their places: the user sees only the end of it.
            all_at_once(self.window, || self.change(view, true));
        } else {
            self.change(view, false);
        }
        self.ask_for_pictures();
    }

    fn change(&mut self, view: WidgetView, moves: bool) {
        let l = &view.labels;
        let [(telex, _), (vni, _), (en, _)] = self.choices;
        for (window, text) in [
            (self.window, l.title),
            (telex, l.telex),
            (vni, l.vni),
            (en, l.english),
            (self.grid_label, l.shortcuts),
            (self.settings, l.settings),
            (self.text_tools, l.text_tools),
            (self.switch_style, l.switch_style),
            (self.collapse, l.collapse),
            (self.dates, l.dates),
            (self.message, view.message.as_deref().unwrap_or("")),
        ] {
            set_text(window, text);
        }
        name_group(self.ways, l.ways);
        // The buttons change by themselves when pressed: always set to what is in effect.
        for (window, method) in self.choices {
            set_check(window, method == view.method);
        }
        self.board.show(&view, &self.theme);
        let height = height_of(&view);
        let is_taller = self.shown.as_ref().map(height_of) != Some(height);
        let had_keyboard = self.has_keyboard();
        let turned = self.turn_page(&view);
        self.shown = Some(view);
        if is_taller {
            self.fit(height);
        }
        self.tell_time();
        if moves {
            self.layout();
        }
        if turned && had_keyboard {
            self.take_focus();
        }
    }

    /// Shows the time of now on its card.
    pub(super) fn tell_time(&self) {
        let language = self.shown.as_ref().and_then(|v| v.clock);
        let page = self.shown.as_ref().and_then(|v| v.page.as_ref());
        let open = match page {
            Some(PageView::Month(_)) => Some(CardPart::Dates),
            Some(PageView::Timer(_)) => Some(CardPart::Time),
            Some(PageView::Dates(_)) | None => None,
        };
        let card = TodayCard {
            room: self.dates_room(),
            open,
            timer: None,
        };
        let shown = self.shown.as_ref();
        let timer = shown.and_then(|v| Some((v.timer?, &v.labels)));
        let watch = match page {
            Some(PageView::Timer(t)) if t.part == TimerPart::Stopwatch => t.watches.beat(),
            _ => None,
        };
        let today = self.clock.tell(language, &self.theme, card, timer, watch);
        self.clock.place_parts(language.is_some(), &self.theme);
        if let (Some(panel), Some(language)) = (&self.panel, language) {
            panel.tick(language, &self.theme);
        }
        let before = self.today.replace(today);
        if open == Some(CardPart::Dates)
            && before != today
            && let Some(time) = today
        {
            // The calendar marks today.
            queue(self.window, WidgetInput::Month(MonthInput::NewDay(time)));
        }
    }

    /// Room on the card for the button on it.
    fn dates_room(&self) -> i32 {
        let width = self.theme.width(&text_of(self.dates), dates_look(false));
        width + self.theme.font.scale(GAP + GAP / 2)
    }

    /// Shows a page instead of the shortcuts, or these again; the typing options always stay.
    /// `true` when that changed.
    fn turn_page(&mut self, view: &WidgetView) -> bool {
        let is_there = match (&self.panel, &view.page) {
            (Some(panel), Some(page)) => panel.is_for(page),
            (None, None) => true,
            _ => false,
        };
        if !is_there {
            if let Some(panel) = self.panel.take() {
                panel.close(&self.theme);
            }
            let is_empty = view.page.is_none();
            self.board.set_shown(is_empty, &self.theme);
            let is_open = matches!(view.page, Some(PageView::Dates(_)));
            let look = Look::Button(dates_look(is_open));
            if self.theme.dress(self.dates, look) {
                // SAFETY: valid control; it is drawn again.
                unsafe { InvalidateRect(self.dates, null(), 1) };
            }
        }
        if let Some(page) = &view.page {
            let before = self.board.grid.handle();
            let open = || Panel::open(self.window, before, page, &self.theme);
            let mut panel = self.panel.take().unwrap_or_else(open);
            // WHY: the widget is shown again after every change anywhere in OKey, and a month
            // has 42 days to go through.
            let before = self.shown.as_ref().and_then(|v| v.page.as_ref());
            if !is_there || before != Some(page) {
                let language = view.clock.unwrap_or_default();
                panel.show(page, language, &self.theme);
            }
            self.panel = Some(panel);
        }
        !is_there
    }

    /// The user goes to another window.
    fn leaves(&mut self) {
        if let Some(panel) = &mut self.panel {
            panel.frame_mut().leaves();
        }
    }

    /// Whether the user types into this window.
    fn has_keyboard(&self) -> bool {
        // SAFETY: no arguments; plain values.
        unsafe {
            let focus = GetFocus();
            focus == self.window || IsChild(self.window, focus) != 0
        }
    }

    /// Loads what is missing after other messages were handled.
    fn ask_for_pictures(&self) {
        if self.board.grid.pictures_missing() {
            // SAFETY: plain values.
            unsafe { PostMessageW(self.window, WM_OKEY_ICONS, 0, 0) };
        }
    }

    /// Takes items dragged from other windows, from now until the widget collapses.
    pub(super) fn accept_drops(&mut self) {
        if self.drop_area.is_none() {
            self.drop_area = DropArea::open(self.window);
        }
    }

    /// Loads a few pictures, then lets other messages through before the next ones.
    pub(super) fn load_pictures(&mut self) {
        if self.board.grid.load_some() {
            self.ask_for_pictures();
        }
    }

    /// An item from another window comes over the widget, or leaves it.
    pub(super) fn item_over(&mut self, over: bool) {
        self.board.item_over(over, &self.theme);
        if let Some(panel) = &mut self.panel {
            panel.frame_mut().item_over(over, &self.theme);
        }
        self.ask_for_pictures();
    }
}

impl Drop for WidgetWindow {
    fn drop(&mut self) {
        carry::cancel();
        self.drop_area = None;
        // SAFETY: created by `open` on this thread, destroyed once; children go with it. The
        // image list of the grid is destroyed by the control, whose window is then gone.
        unsafe { DestroyWindow(self.window) };
    }
}

/// Height of the widget at 96 DPI: the card with the time takes nothing from the shortcuts.
fn height_of(view: &WidgetView) -> i32 {
    SIZE.1 + view.clock.map_or(0, |_| CLOCK_ROOM)
}

/// What decides where the controls are: the page, and the weeks of the month on it.
fn shape_of(view: &WidgetView) -> Option<usize> {
    view.page.as_ref().map(|page| match page {
        PageView::Dates(_) => 0,
        PageView::Month(month) => month.days.len(),
        // No month has as few days.
        PageView::Timer(timer) => match (timer.part, &timer.state) {
            (TimerPart::Countdown, TimerState::Idle) => 1,
            (TimerPart::Countdown, TimerState::Running(_)) => 2,
            (TimerPart::Countdown, TimerState::Over(_)) => 3,
            // The list is as high as it has rows.
            (TimerPart::Stopwatch, _) => 3 + timer.watches.sessions().len(),
        },
    })
}

fn dates_look(is_open: bool) -> ButtonLook {
    ButtonLook::Tint(icon::SWITCH, is_open)
}

#[cfg(test)]
#[path = "widget_window_tests.rs"]
mod tests;
