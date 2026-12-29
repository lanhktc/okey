//! The page with the countdown: set it, watch it, or see that it is over.

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Accessibility::NotifyWinEvent;
use windows_sys::Win32::UI::Controls::EM_SETSEL;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BN_CLICKED, BS_PUSHBUTTON, EN_CHANGE, ES_AUTOHSCROLL, ES_NUMBER, EVENT_SYSTEM_ALERT, IDOK,
    OBJID_CLIENT, WS_TABSTOP,
};

use super::controls::{Area, create, place, send, set_text, show, text_of};
use super::system;
use super::theme::{ButtonLook, FieldLook, Inside, Look, TextLook, Theme, icon};
use super::widget_page::{ID_BACK, LINE, PAD, PageFrame, SS_NOPREFIX};
use crate::application::countdown::{PRESETS, TimerInput, TimerState, TimerView};
use crate::application::widget::WidgetInput;
use crate::domain::language::UiLanguage;

/// Longest text of a box; the message is not in the bindings used here.
const EM_LIMITTEXT: u32 = 0x00C5;
const SS_OWNERDRAW: u32 = 0x000D;

const ID_FIRST_PRESET: usize = 51;
const ID_BOX: usize = 54;
const ID_START: usize = 55;
const ID_STOP: usize = 56;

// Lengths at 96 DPI.
const NAME: i32 = 18;
const GAP: i32 = 10;
const PRESET: i32 = 46;
const BOX: i32 = 72;
const NOTE: i32 = 56;
const LEAST_NOTE: i32 = 44;
const OVER: i32 = 62;
const REMAINING: i32 = 130;

const START: ButtonLook = ButtonLook::Main(icon::PLAY);
const STOP: ButtonLook = ButtonLook::Action(Some(icon::STOP));

pub(super) struct TimerPanel {
    pub(super) frame: PageFrame,
    over: HWND,
    quick: HWND,
    presets: [HWND; 3],
    other: HWND,
    minutes: HWND,
    start: HWND,
    note: HWND,
    remaining: HWND,
    stop: HWND,
    state: TimerState,
    is_filled: bool,
}

impl TimerPanel {
    pub(super) fn open(window: HWND, before: HWND, theme: &Theme) -> Self {
        let mut frame = PageFrame::new(window, theme);
        let quiet = Look::Text(TextLook::OnBoard(false));
        let over = frame.text("", SS_OWNERDRAW, Look::Over, theme);
        let quick = frame.text("", SS_NOPREFIX, quiet, theme);
        let mut ids = ID_FIRST_PRESET..;
        let presets = PRESETS.map(|_| {
            let id = ids.next().unwrap_or_default();
            frame.button("", BS_PUSHBUTTON, id, ButtonLook::Big, theme)
        });
        // The box is named by the text before it.
        let other = frame.text("", SS_NOPREFIX, quiet, theme);
        #[allow(clippy::cast_sign_loss, reason = "style bits")]
        let style = (ES_NUMBER | ES_AUTOHSCROLL) as u32 | WS_TABSTOP;
        let minutes = frame.add(create(window, "EDIT", "", style, ID_BOX));
        send(minutes, EM_LIMITTEXT, 3, 0);
        let start = frame.button("", BS_PUSHBUTTON, ID_START, START, theme);
        let note = frame.text("", SS_OWNERDRAW, Look::Note, theme);
        let remaining = frame.text("", SS_OWNERDRAW, Look::Remaining(0), theme);
        let stop = frame.button("", BS_PUSHBUTTON, ID_STOP, STOP, theme);
        frame.complete(before, theme);
        Self {
            frame,
            over,
            quick,
            presets,
            other,
            minutes,
            start,
            note,
            remaining,
            stop,
            state: TimerState::Idle,
            is_filled: false,
        }
    }

    fn is_running(&self) -> bool {
        matches!(self.state, TimerState::Running(_))
    }

    pub(super) fn take_focus(&self) {
        let [first, ..] = self.presets;
        let target = if self.is_running() { self.stop } else { first };
        // SAFETY: control of this thread.
        unsafe { SetFocus(target) };
    }

    pub(super) fn show(&mut self, view: &TimerView, language: UiLanguage, theme: &Theme) {
        // SAFETY: no arguments.
        let had_keyboard = self.frame.has(unsafe { GetFocus() });
        let l = &view.labels;
        self.frame.name(l.title, l.title, [l.back, ""]);
        let is_over = matches!(view.state, TimerState::Over(_));
        let quick = if is_over { l.again } else { l.quick };
        let note = view.refusal.unwrap_or(l.info);
        if view.refusal.is_some() && text_of(self.note) != note {
            self.tells(self.note, note);
        }
        for (control, text) in [
            (self.quick, quick),
            (self.other, l.other),
            (self.start, l.start),
            (self.stop, l.stop),
            (self.note, note),
        ] {
            set_text(control, text);
        }
        for (control, text) in self.presets.into_iter().zip(&l.presets) {
            set_text(control, text);
        }
        if let TimerState::Over(details) = &view.state {
            let news = format!("{}\n{details}", l.over);
            if text_of(self.over) != news {
                self.tells(self.over, &news);
            }
        }
        if !self.is_filled {
            self.is_filled = true;
            set_text(self.minutes, &view.typed);
            send(self.minutes, EM_SETSEL, 0, -1);
        }
        let before = self.is_running();
        self.state = view.state.clone();
        let is_running = self.is_running();
        show(self.over, is_over);
        for control in [self.quick, self.other, self.minutes, self.start, self.note]
            .into_iter()
            .chain(self.presets)
        {
            show(control, !is_running);
        }
        for control in [self.remaining, self.stop] {
            show(control, is_running);
        }
        self.tick(language, theme);
        if had_keyboard && before != is_running {
            // What had it is gone.
            self.take_focus();
        }
    }

    /// Writes a text the user has to know: the keyboard is somewhere else, so screen readers
    /// are told.
    fn tells(&self, control: HWND, text: &str) {
        set_text(control, text);
        // SAFETY: plain values.
        unsafe { NotifyWinEvent(EVENT_SYSTEM_ALERT, control, OBJID_CLIENT, 0) };
    }

    /// Writes the time left.
    pub(super) fn tick(&self, language: UiLanguage, theme: &Theme) {
        let TimerState::Running(running) = &self.state else {
            return;
        };
        let words = running.words(&system::now(), language);
        theme.dress(self.remaining, Look::Remaining(words.done));
        set_text(
            self.remaining,
            &format!("{}\n{}", words.left, words.details),
        );
        theme.redraw_control(self.remaining);
    }

    pub(super) fn layout(&mut self, area: Area, theme: &Theme) {
        let top = self.frame.layout(area, &[], theme);
        let s = |length| theme.font.scale(length);
        let (left, right) = (area.x + s(PAD), area.x + area.width - s(PAD));
        let part = |x, y, width, height| Area {
            x,
            y,
            width,
            height,
        };
        if self.is_running() {
            theme.remove_frame(self.minutes);
            let width = theme.width(&text_of(self.stop), STOP);
            let all = s(REMAINING + GAP + LINE);
            let room = area.y + area.height - top;
            let y = top + ((room - all) / 2 - s(GAP)).max(0);
            place(self.remaining, part(left, y, right - left, s(REMAINING)));
            let y = y + s(REMAINING + GAP);
            let x = left + (right - left - width) / 2;
            theme.place_button(self.stop, part(x, y, width, s(LINE)), STOP);
            return;
        }
        let mut y = top + s(GAP);
        if matches!(self.state, TimerState::Over(_)) {
            place(self.over, part(left, y, right - left, s(OVER)));
            y += s(OVER + GAP);
        }
        // Clear of the shadows below.
        place(self.quick, part(left, y, right - left, s(NAME - 2)));
        y += s(NAME);
        let width = (right - left - 2 * s(GAP)) / 3;
        for (i, preset) in (0..).zip(self.presets) {
            let x = left + i * (width + s(GAP));
            theme.place_button(preset, part(x, y, width, s(PRESET)), ButtonLook::Big);
        }
        y += s(PRESET + PAD);
        place(self.other, part(left, y, right - left, s(NAME - 2)));
        y += s(NAME);
        let field = part(left, y, s(BOX), s(LINE));
        theme.place_field(self.minutes, field, FieldLook::Input, Inside::Line);
        let width = theme.width(&text_of(self.start), START);
        let start = part(left + s(BOX + GAP), y, width, s(LINE));
        theme.place_button(self.start, start, START);
        y += s(LINE + PAD);
        let rest = area.y + area.height - s(GAP / 2) - y;
        // Two lines need this much; a message of the widget below may take the room.
        let height = if rest < s(LEAST_NOTE) {
            0
        } else {
            rest.min(s(NOTE))
        };
        place(self.note, part(left, y, right - left, height));
    }

    pub(super) fn closing() -> WidgetInput {
        WidgetInput::Timer(TimerInput::Close)
    }

    pub(super) fn input(&self, id: usize, code: u32) -> Option<WidgetInput> {
        if id == ID_BOX && code == EN_CHANGE {
            let typed = TimerInput::Typed(text_of(self.minutes));
            return Some(WidgetInput::Timer(typed));
        }
        if code != BN_CLICKED {
            return None;
        }
        let input = match id {
            ID_BACK => return Some(Self::closing()),
            ID_STOP => TimerInput::Stop,
            ID_START => TimerInput::StartTyped(system::now()),
            // Enter. Windows says so when it does not know which button is meant: only the Tab
            // key tells it, not a page that puts the keyboard somewhere.
            _ if i32::try_from(id) == Ok(IDOK) => {
                // SAFETY: no arguments.
                let focus = unsafe { GetFocus() };
                let preset = self.presets.iter().position(|p| *p == focus);
                if let Some(place) = preset {
                    return self.input(ID_FIRST_PRESET + place, code);
                }
                if self.is_running() {
                    TimerInput::Stop
                } else {
                    TimerInput::StartTyped(system::now())
                }
            }
            _ => {
                let place = id.checked_sub(ID_FIRST_PRESET)?;
                TimerInput::Start(*PRESETS.get(place)?, system::now())
            }
        };
        Some(WidgetInput::Timer(input))
    }

    /// Whether nothing painted is cut.
    #[cfg(test)]
    pub(super) fn texts_fit(&self, theme: &Theme) -> bool {
        let room = |control| {
            let mut rect = windows_sys::Win32::Foundation::RECT::default();
            // SAFETY: `rect` is valid for writes.
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect(control, &mut rect)
            };
            (rect.right - 2 * theme.font.scale(14), rect.bottom)
        };
        [self.note, self.over].into_iter().all(|control| {
            let (width, height) = room(control);
            let text = text_of(control);
            // Hidden, or without a height: it is not there.
            !super::controls::is_enabled(control)
                || height == 0
                || text.lines().all(|l| theme.text_width(l) <= width)
        })
    }

    /// What it says about the countdown, and the note below the box.
    #[cfg(test)]
    pub(super) fn told(&self) -> [String; 3] {
        [self.remaining, self.over, self.note].map(text_of)
    }
}
