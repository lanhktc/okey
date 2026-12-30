//! The stopwatch on the page of the timer: one session with large figures, or several in a
//! list, and the buttons for the chosen one. The controls are there as long as the page is, and
//! hidden while it shows the countdown.
//!
//! AI-DLC: unit=desktop-shell story=US-desktop-shell-stopwatch

use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus, VK_DELETE};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BN_CLICKED, BS_PUSHBUTTON, GetClientRect, LB_GETCURSEL, LB_SETCURSEL, LB_SETITEMDATA,
    LB_SETITEMHEIGHT, LBN_SELCHANGE, LBS_HASSTRINGS, LBS_NOINTEGRALHEIGHT, LBS_NOTIFY,
    LBS_OWNERDRAWFIXED, WS_TABSTOP,
};

use super::controls::{Area, create, enable, place, send, set_text, show, text_of};
use super::fields::{fill_list, selected};
use super::system;
use super::theme::{ButtonLook, Look, ROW_ICON_ROOM, Theme, TimedRow, icon};
use super::widget_page::{LINE, PageFrame, SS_OWNERDRAW};
use crate::application::countdown::{TimerInput, TimerView};
use crate::application::stopwatch::{MOST_SESSIONS, StopwatchSet};

const ID_GO: usize = 59;
const ID_RESET: usize = 60;
const ID_ROWS: usize = 61;
const ID_ADD: usize = 62;
const ID_REMOVE: usize = 63;

// Lengths at 96 DPI.
const GAP: i32 = 10;
/// A row of the list, when there is room.
const ROW: i32 = 32;
/// The large figures with the line below them.
const FIGURES: i32 = 100;
/// The line below the buttons.
const INFO: i32 = 24;

const RESET: ButtonLook = ButtonLook::Action(Some(icon::RESET));
const ADD: ButtonLook = ButtonLook::Action(Some(icon::ADD));
const REMOVE: ButtonLook = ButtonLook::Action(Some(icon::DELETE));

/// The button that starts, pauses and goes on.
fn go_look(is_running: bool) -> ButtonLook {
    ButtonLook::Main(if is_running { icon::PAUSE } else { icon::PLAY })
}

/// The controls of the stopwatch.
pub(super) struct WatchPart {
    /// Not visible (no size): it names the list for screen readers.
    label: HWND,
    list: HWND,
    figures: HWND,
    go: HWND,
    reset: HWND,
    add: HWND,
    remove: HWND,
    /// Everything `go` can say: it is as wide as the longest, so nothing moves below the mouse.
    names: [&'static str; 3],
    info: &'static str,
    watches: StopwatchSet,
    rows: Vec<String>,
}

impl WatchPart {
    /// Adds the controls to the page, which destroys them.
    pub(super) fn new(window: HWND, frame: &mut PageFrame, theme: &Theme) -> Self {
        let label = frame.add(create(window, "STATIC", "", 0, 0));
        #[allow(clippy::cast_sign_loss, reason = "style bits")]
        let style = (LBS_NOTIFY | LBS_NOINTEGRALHEIGHT | LBS_OWNERDRAWFIXED | LBS_HASSTRINGS)
            as u32
            | WS_TABSTOP;
        let list = frame.add(create(window, "LISTBOX", "", style, ID_ROWS));
        theme.dress(list, Look::Timed);
        let figures = frame.text("", SS_OWNERDRAW, Look::Remaining(None), theme);
        let go = frame.button("", BS_PUSHBUTTON, ID_GO, go_look(false), theme);
        let reset = frame.button("", BS_PUSHBUTTON, ID_RESET, RESET, theme);
        let add = frame.button("", BS_PUSHBUTTON, ID_ADD, ADD, theme);
        let remove = frame.button("", BS_PUSHBUTTON, ID_REMOVE, REMOVE, theme);
        Self {
            label,
            list,
            figures,
            go,
            reset,
            add,
            remove,
            names: [""; 3],
            info: "",
            watches: StopwatchSet::default(),
            rows: Vec::new(),
        }
    }

    /// One session needs no list.
    fn has_list(&self) -> bool {
        self.watches.sessions().len() > 1
    }

    /// Place of the chosen session in the list.
    fn chosen(&self) -> usize {
        let number = self.watches.chosen().number;
        let mut sessions = self.watches.sessions().iter();
        sessions.position(|s| s.number == number).unwrap_or(0)
    }

    /// Shows the stopwatch of `view`, or hides everything.
    pub(super) fn show(&mut self, view: &TimerView, is_shown: bool, theme: &Theme) {
        let l = &view.labels;
        self.watches = view.watches.clone();
        self.names = l.watch;
        self.info = l.watch_info;
        let watch = view.watch();
        for (control, text) in [
            (self.go, l.go(&watch)),
            (self.reset, l.reset),
            (self.add, l.add),
            (self.remove, l.remove),
            (self.label, l.sessions),
        ] {
            set_text(control, text);
        }
        if theme.dress(self.go, Look::Button(go_look(watch.is_running()))) {
            theme.redraw_control(self.go);
        }
        // Filled only when something else stands there: the user may be going through it with
        // the arrow keys.
        if self.rows != view.rows {
            self.rows.clone_from(&view.rows);
            fill_list(self.list, &self.rows, Some(self.chosen()));
        } else if selected(self.list, LB_GETCURSEL) != Some(self.chosen()) {
            send(self.list, LB_SETCURSEL, self.chosen(), 0);
        }
        let has_list = self.has_list();
        let look = if has_list {
            Look::BelowFirst
        } else {
            Look::Remaining(None)
        };
        theme.dress(self.figures, look);
        for control in [self.label, self.list] {
            show(control, is_shown && has_list);
        }
        for control in [self.figures, self.go] {
            show(control, is_shown);
        }
        // Always there, so that no button moves when a session comes or goes.
        for (control, is_usable) in [
            (self.reset, !watch.is_unused()),
            (self.add, self.watches.can_add()),
            (self.remove, self.watches.can_remove()),
        ] {
            show(control, is_shown);
            enable(control, is_shown && is_usable);
        }
    }

    /// Writes the time counted.
    pub(super) fn tick(&self, theme: &Theme) {
        let now = system::now();
        let words = self.watches.chosen().watch.words(&now);
        let info = self.info;
        if !self.has_list() {
            set_text(self.figures, &format!("{words}\n{info}"));
            theme.redraw_control(self.figures);
            return;
        }
        // The first line is only for screen readers: the list does not tell them the times.
        let row = self.rows.get(self.chosen()).map_or("", String::as_str);
        let name = row.lines().next().unwrap_or("");
        set_text(self.figures, &format!("{name}: {words}\n{info}"));
        for (place, session) in self.watches.sessions().iter().enumerate() {
            let row = TimedRow {
                seconds: session.watch.seconds(&now),
                is_running: session.watch.is_running(),
            };
            send(self.list, LB_SETITEMDATA, place, row.packed());
        }
        theme.redraw_control(self.list);
    }

    /// Puts everything into `room`. The buttons have the same place with and without a list.
    pub(super) fn layout(&self, room: Area, theme: &Theme) {
        let s = |length| theme.font.scale(length);
        let most = i32::from(MOST_SESSIONS);
        // A message of the widget below the page takes some of the room.
        let row = ((room.height - s(GAP + GAP + LINE + INFO)) / most).min(s(ROW));
        let top = room.y + s(GAP);
        let buttons = top + most * row + s(GAP);
        let line = |y, height| Area { y, height, ..room };
        if self.has_list() {
            send(
                self.list,
                LB_SETITEMHEIGHT,
                0,
                LPARAM::try_from(row).unwrap_or(0),
            );
            let count = i32::try_from(self.watches.sessions().len()).unwrap_or(most);
            place(self.list, line(top, count * row));
            let below = buttons + s(LINE);
            let rest = room.y + room.height - below - s(INFO);
            // Clear of the shadows of the buttons.
            let gap = (rest / 2).max(s(3));
            place(self.figures, line(below + gap, s(INFO)));
        } else {
            let above = (most * row - s(FIGURES)) / 2;
            place(self.figures, line(top + above, s(FIGURES)));
        }
        let widths = self.names.map(|n| theme.width(n, go_look(false)));
        let go = widths.into_iter().max().unwrap_or(0);
        let width = |control, look| theme.width(&text_of(control), look);
        let row = [
            (self.go, go),
            (self.reset, width(self.reset, RESET)),
            (self.add, width(self.add, ADD)),
            (self.remove, width(self.remove, REMOVE)),
        ];
        let all = row.iter().map(|(_, w)| w + s(GAP)).sum::<i32>() - s(GAP);
        let mut x = room.x + (room.width - all) / 2;
        for (button, width) in row {
            let area = Area {
                x,
                width,
                ..line(buttons, s(LINE))
            };
            theme.place_button(button, area);
            x += width + s(GAP);
        }
    }

    /// Puts the keyboard on the button that starts and pauses.
    pub(super) fn take_focus(&self) {
        // SAFETY: control of this thread.
        unsafe { SetFocus(self.go) };
    }

    /// What a used control means.
    pub(super) fn input(&self, id: usize, code: u32) -> Option<TimerInput> {
        match (id, code) {
            (ID_ROWS, LBN_SELCHANGE) => {
                let place = selected(self.list, LB_GETCURSEL)?;
                let session = self.watches.sessions().get(place)?;
                Some(TimerInput::Pick(session.number))
            }
            (ID_GO, BN_CLICKED) => Some(TimerInput::Toggle(system::now())),
            (ID_RESET, BN_CLICKED) => Some(TimerInput::Reset),
            (ID_ADD, BN_CLICKED) => Some(TimerInput::Add(system::now())),
            (ID_REMOVE, BN_CLICKED) => Some(TimerInput::Remove),
            _ => None,
        }
    }

    /// What Enter means: the button that has the keyboard, else the first.
    pub(super) fn enter(&self) -> Option<TimerInput> {
        // SAFETY: no arguments.
        let focus = unsafe { GetFocus() };
        let others = [
            (self.reset, ID_RESET),
            (self.add, ID_ADD),
            (self.remove, ID_REMOVE),
        ];
        let id = others.into_iter().find(|(button, _)| *button == focus);
        self.input(id.map_or(ID_GO, |(_, id)| id), BN_CLICKED)
    }

    /// What a key means before the controls see it. `repeated`: it is being held down, which
    /// must not remove one session after the other.
    pub(super) fn key(&self, key: u16, repeated: bool) -> Option<TimerInput> {
        // SAFETY: no arguments.
        let is_here = unsafe { GetFocus() } == self.list;
        (is_here && key == VK_DELETE && !repeated).then_some(TimerInput::Remove)
    }

    /// What pressing the mouse at `point` of `control` means before the control sees it: the
    /// icon of a row starts and pauses its session at once. The rest of a row only chooses it.
    pub(super) fn press(&self, control: HWND, point: POINT, theme: &Theme) -> Option<TimerInput> {
        if control != self.list || point.x >= theme.font.scale(ROW_ICON_ROOM) {
            return None;
        }
        let mut list = RECT::default();
        // SAFETY: `list` is valid for writes.
        unsafe { GetClientRect(self.list, &mut list) };
        let sessions = self.watches.sessions();
        let row = list.bottom / i32::try_from(sessions.len()).ok()?;
        let place = usize::try_from(point.y.checked_div(row)?).ok()?;
        let number = sessions.get(place)?.number;
        // SAFETY: control of this thread.
        unsafe { SetFocus(self.list) };
        Some(TimerInput::ToggleOne(number, system::now()))
    }

    /// The time counted, and below it what the stopwatch does while nobody looks.
    #[cfg(test)]
    pub(super) fn told(&self) -> String {
        text_of(self.figures)
    }

    /// The control with the figures.
    #[cfg(test)]
    pub(super) fn figures(&self) -> HWND {
        self.figures
    }
}
