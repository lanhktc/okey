//! The first line of the widget: the time, and the timer that keeps it right.

use std::ptr::null;

use windows_sys::Win32::Foundation::{HWND, POINT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{ClientToScreen, InvalidateRect};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    KillTimer, PBT_APMRESUMEAUTOMATIC, PostMessageW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SetTimer, SetWindowPos, WM_APP, WM_POWERBROADCAST, WM_TIMECHANGE, WM_TIMER, WS_CLIPSIBLINGS,
};

use super::card_part::create_part;
use super::controls::{Area, create, is_enabled, place, set_text, show};
use super::theme::{ButtonLook, CardPart, Look, Theme, TimerFace, TodayCard};
use super::widget_board::TIMER_MOVE;
use super::widget_window::WidgetWindow;
use super::{host, system};
use crate::application::clock::{ClockTime, clock_line, clock_words, ms_to_next_minute};
use crate::application::countdown::TimerBadge;
use crate::application::stopwatch::Stopwatch;
use crate::application::widget::WidgetLabels;
use crate::domain::language::UiLanguage;

/// The buttons over the dates and over the time.
pub(super) const ID_MONTH: usize = 22;
pub(super) const ID_TIMER: usize = 23;

/// The clock of the computer jumped. The numbers before it belong to `widget_window`.
const WM_OKEY_CLOCK: u32 = WM_APP + 5;
/// The next minute begins. A timer of the widget: Windows ends it with the window, so nothing
/// wakes OKey up while the widget is collapsed.
pub(super) const TIMER_CLOCK: usize = TIMER_MOVE + 1;
/// Timers may be a little early; the line would then stay behind for a moment.
const MARGIN_MS: u32 = 30;
/// Until the next attempt, when the widget is in use further up the call stack.
const AGAIN_MS: u32 = 50;
/// Style of STATIC: painted by OKey.
const SS_OWNERDRAW: u32 = 0x000D;

/// The card in the widget.
pub(super) struct Clock {
    widget: HWND,
    line: HWND,
    /// What can be clicked on it, for the keyboard.
    parts: [(HWND, CardPart); 2],
}

impl Clock {
    pub(super) fn new(widget: HWND, theme: &Theme) -> Self {
        // Before the card, which they lie on.
        let parts = [(ID_MONTH, CardPart::Dates), (ID_TIMER, CardPart::Time)];
        let parts = parts.map(|(id, part)| {
            let control = create_part(widget, "", id);
            theme.dress(control, Look::Button(ButtonLook::Part));
            (control, part)
        });
        // The buttons on it are drawn after it.
        let style = SS_OWNERDRAW | WS_CLIPSIBLINGS;
        let line = create(widget, "STATIC", "", style, 0);
        theme.dress(line, Look::Today);
        Self {
            widget,
            line,
            parts,
        }
    }

    /// The card is drawn before the button `button`, which lies on it.
    pub(super) fn goes_behind(&self, button: HWND) {
        let flags = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE;
        // SAFETY: valid windows; only their order changes.
        unsafe { SetWindowPos(self.line, button, 0, 0, 0, 0, flags) };
    }

    /// The buttons on it.
    pub(super) fn parts(&self) -> [HWND; 2] {
        self.parts.map(|(control, _)| control)
    }

    /// Puts the buttons over their parts of the card, which grow and shrink with the texts.
    pub(super) fn place_parts(&self, is_shown: bool, theme: &Theme) {
        let mut origin = POINT::default();
        // SAFETY: `origin` is valid for writes.
        unsafe { ClientToScreen(self.widget, &mut origin) };
        for (control, part) in self.parts {
            let place_on_screen = theme.part_on_screen(self.line, part).filter(|_| is_shown);
            if is_enabled(control) != place_on_screen.is_some() {
                show(control, place_on_screen.is_some());
            }
            if let Some(rect) = place_on_screen {
                let area = Area {
                    x: rect.left - origin.x,
                    y: rect.top - origin.y,
                    width: rect.right - rect.left,
                    height: rect.bottom - rect.top,
                };
                place(control, area);
                // SAFETY: valid control; it shows the same as the card.
                unsafe { InvalidateRect(control, null(), 0) };
            }
        }
    }

    pub(super) fn handle(&self) -> HWND {
        self.line
    }

    /// Shows the time of now, and comes back when it is no longer right. `None`: switched off.
    /// `card`: what else is on it; `timer`: what stands beside the time; `watch`: the stopwatch
    /// whose seconds the open page follows. Then another one beside the time waits for the same
    /// moment: one look a second is enough.
    /// Returns midnight of that day.
    pub(super) fn tell(
        &self,
        language: Option<UiLanguage>,
        theme: &Theme,
        mut card: TodayCard,
        timer: Option<(TimerBadge, &WidgetLabels)>,
        watch: Option<Stopwatch>,
    ) -> Option<ClockTime> {
        let Some(language) = language else {
            set_text(self.line, "");
            // SAFETY: plain values; without the timer it only fails.
            unsafe { KillTimer(self.widget, TIMER_CLOCK) };
            return None;
        };
        let is_over = matches!(timer, Some((TimerBadge::Over, _)));
        if let Some((_, labels)) = timer {
            let time = if is_over {
                labels.time_up
            } else {
                labels.timer
            };
            for ((control, _), name) in self.parts.into_iter().zip([labels.month, time]) {
                set_text(control, name);
            }
        }
        let moment = system::now();
        let now = moment.time;
        let mut wait = ms_to_next_minute(&now);
        if let Some(watch) = watch {
            wait = wait.min(watch.ms_to_next_second(&moment));
        }
        // Without the time left: a text that changes every second only disturbs.
        let mut spoken = clock_line(&now, language);
        card.timer = timer.map(|(badge, labels)| {
            let text = match &badge {
                TimerBadge::Idle => labels.timer.to_owned(),
                TimerBadge::Over => labels.time_up.to_owned(),
                TimerBadge::Running(running) => {
                    wait = wait.min(running.ms_to_next_second(&moment));
                    running.words(&moment, language).left
                }
                TimerBadge::Watch(latest) => {
                    if watch.is_none() {
                        wait = wait.min(latest.ms_to_next_second(&moment));
                    }
                    latest.words(&moment)
                }
            };
            let is_over = badge == TimerBadge::Over;
            if is_over {
                spoken = format!("{spoken} · {text}");
            }
            TimerFace {
                text,
                is_set: badge != TimerBadge::Idle,
                is_over,
            }
        });
        theme.show_today(self.line, clock_words(&now, language), &spoken, card);
        wake_in(self.widget, wait + MARGIN_MS);
        Some(ClockTime {
            hour: 0,
            minute: 0,
            second: 0,
            millisecond: 0,
            ..now
        })
    }
}

fn wake_in(widget: HWND, delay_ms: u32) {
    // SAFETY: plain values; the same number replaces the timer before.
    unsafe { SetTimer(widget, TIMER_CLOCK, delay_ms, None) };
}

/// Handles the messages about time that reach the widget. `false`: not one of them, or Windows
/// has something to do with it too.
pub(super) fn handles(widget: HWND, message: u32, wparam: WPARAM) -> bool {
    let jumped = match message {
        // Another time, another time zone, or awake after a sleep.
        WM_TIMECHANGE => true,
        WM_POWERBROADCAST => u32::try_from(wparam) == Ok(PBT_APMRESUMEAUTOMATIC),
        _ => false,
    };
    if jumped {
        // Posted: Windows sends these, also while the host is busy.
        // SAFETY: plain values.
        unsafe { PostMessageW(widget, WM_OKEY_CLOCK, 0, 0) };
        return false;
    }
    let is_ours = message == WM_OKEY_CLOCK || (message == WM_TIMER && wparam == TIMER_CLOCK);
    if is_ours && host::with_widget(|w: &mut WidgetWindow| w.tell_time()).is_none() {
        wake_in(widget, AGAIN_MS);
    }
    is_ours
}
