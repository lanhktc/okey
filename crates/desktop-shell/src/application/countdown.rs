//! A countdown set in the widget. It is compared with the moment it ends, never added up, and
//! lives only in memory.

use super::clock::ClockTime;
use super::text::{TextKey, text};
use crate::domain::language::UiLanguage;

/// Minutes that can be set.
pub const MINUTES: std::ops::RangeInclusive<u16> = 1..=600;
/// Minutes to choose with one click.
pub const PRESETS: [u16; 3] = [5, 15, 25];

const SECOND_MS: u64 = 1000;
const MINUTE_MS: u64 = 60 * SECOND_MS;
const DAY_MINUTES: u64 = 24 * 60;

/// This moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Now {
    /// Milliseconds since Windows started, also those it slept: nobody can turn this clock.
    pub ticks: u64,
    /// What the clock of the computer shows.
    pub time: ClockTime,
}

impl Now {
    /// Hour and minute `ms` before (negative) or after now.
    fn clock_at(&self, ms: i64) -> String {
        let time = &self.time;
        let minutes = u64::from(time.hour) * 60 + u64::from(time.minute);
        let now = (minutes * 60 + u64::from(time.second)) * SECOND_MS;
        let now = now + u64::from(time.millisecond);
        let day = DAY_MINUTES * MINUTE_MS;
        // The longest countdown is shorter than a day, a sleep need not be.
        let then = now.cast_signed().saturating_add(ms);
        let minute = then.rem_euclid(day.cast_signed()) / MINUTE_MS.cast_signed();
        format!("{:02}:{:02}", minute / 60, minute % 60)
    }
}

/// What the user did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimerInput {
    /// Asked for this page, or once more to close it.
    Open,
    /// Closed it.
    Close,
    /// Chose a number of minutes.
    Start(u16, Now),
    /// Typed a number of minutes; the whole text.
    Typed(String),
    /// Wants the number typed.
    StartTyped(Now),
    /// Stopped it.
    Stop,
}

/// A countdown, running or over (`Countdown` of the domain model).
#[derive(Debug)]
pub(crate) struct Countdown {
    minutes: u16,
    set_at: String,
    ends: u64,
    /// When it was over, by the clock of the computer.
    ended_at: Option<String>,
    /// The user knows that it is over.
    seen: bool,
}

impl Countdown {
    pub(crate) fn start(minutes: u16, now: &Now) -> Option<Self> {
        MINUTES.contains(&minutes).then(|| Self {
            minutes,
            set_at: now.clock_at(0),
            ends: now.ticks + u64::from(minutes) * MINUTE_MS,
            ended_at: None,
            seen: false,
        })
    }

    pub(crate) fn is_running(&self) -> bool {
        self.ended_at.is_none()
    }

    /// It is over and the user has not noticed yet.
    pub(crate) fn is_news(&self) -> bool {
        !self.is_running() && !self.seen
    }

    pub(crate) fn is_over_and_seen(&self) -> bool {
        !self.is_running() && self.seen
    }

    pub(crate) fn notice(&mut self) {
        self.seen |= !self.is_running();
    }

    pub(crate) fn minutes(&self) -> u16 {
        self.minutes
    }

    /// Milliseconds until it ends; `None`: it is over now.
    pub(crate) fn wait(&mut self, now: &Now) -> Option<u32> {
        let wait = self.ends.saturating_sub(now.ticks);
        if wait > 0 {
            // 600 minutes have 36,000,000 milliseconds.
            return Some(u32::try_from(wait).unwrap_or(u32::MAX));
        }
        let ago = i64::try_from(now.ticks - self.ends).unwrap_or(i64::MAX);
        self.ended_at = Some(now.clock_at(ago.saturating_neg()));
        None
    }

    /// "25 phút, đặt lúc 11:08, hết lúc 11:33."
    pub(crate) fn details(&self, language: UiLanguage) -> String {
        let (minutes, set) = (minutes_text(self.minutes, language), &self.set_at);
        let ended = self.ended_at.as_deref().unwrap_or_default();
        match language {
            UiLanguage::Vietnamese => format!("{minutes}, đặt lúc {set}, hết lúc {ended}."),
            UiLanguage::English => format!("{minutes}, set at {set}, ended at {ended}."),
        }
    }

    pub(crate) fn badge(&self) -> TimerBadge {
        if self.is_running() {
            TimerBadge::Running(self.running())
        } else {
            TimerBadge::Over
        }
    }

    pub(crate) fn state(&self, language: UiLanguage) -> TimerState {
        if self.is_running() {
            TimerState::Running(self.running())
        } else {
            TimerState::Over(self.details(language))
        }
    }

    fn running(&self) -> RunningTimer {
        RunningTimer {
            minutes: self.minutes,
            ends: self.ends,
        }
    }
}

/// "25 phút".
fn minutes_text(minutes: u16, language: UiLanguage) -> String {
    match language {
        UiLanguage::Vietnamese => format!("{minutes} phút"),
        UiLanguage::English => format!("{minutes} min"),
    }
}

/// A countdown for the window, which counts the seconds itself: the state does not change
/// every second.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunningTimer {
    minutes: u16,
    ends: u64,
}

/// What a running countdown says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunningWords {
    /// "24:31".
    pub left: String,
    /// When it ends, and what was set.
    pub details: String,
    /// Share that is over, in thousandths.
    pub done: u16,
}

impl RunningTimer {
    fn left_ms(&self, now: &Now) -> u64 {
        self.ends.saturating_sub(now.ticks)
    }

    /// The words for `now`.
    pub fn words(&self, now: &Now, language: UiLanguage) -> RunningWords {
        let left = self.left_ms(now);
        let seconds = left.div_ceil(SECOND_MS);
        let (minutes, second) = (seconds / 60, seconds % 60);
        let end = now.clock_at(i64::try_from(left).unwrap_or_default());
        let set = minutes_text(self.minutes, language);
        let whole = u64::from(self.minutes) * MINUTE_MS;
        let done = 1000 - (left * 1000 / whole.max(1)).min(1000);
        RunningWords {
            left: if minutes < 60 {
                format!("{minutes:02}:{second:02}")
            } else {
                format!("{}:{:02}:{second:02}", minutes / 60, minutes % 60)
            },
            details: match language {
                UiLanguage::Vietnamese => format!("Hết giờ lúc {end} · đặt {set}"),
                UiLanguage::English => format!("Ends at {end} · set to {set}"),
            },
            done: u16::try_from(done).unwrap_or_default(),
        }
    }

    /// How long the words for `now` stay right: 1 to 1000 milliseconds.
    pub fn ms_to_next_second(&self, now: &Now) -> u32 {
        let rest = self.left_ms(now) % SECOND_MS;
        u32::try_from(if rest == 0 { SECOND_MS } else { rest }).unwrap_or(1000)
    }
}

/// The small line below the time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerBadge {
    /// Nothing is set.
    Idle,
    /// Time left.
    Running(RunningTimer),
    /// Over.
    Over,
}

/// What the page shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimerState {
    /// Nothing is set.
    Idle,
    /// Counting.
    Running(RunningTimer),
    /// Over, with its details.
    Over(String),
}

/// Fixed labels, access keys included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimerLabels {
    /// Name of the page, and of the line below the time.
    pub title: &'static str,
    /// Back to the shortcuts.
    pub back: &'static str,
    /// Above the choices.
    pub quick: &'static str,
    /// Above the choices, when one is over.
    pub again: &'static str,
    /// The choices.
    pub presets: [String; 3],
    /// Name of the box.
    pub other: &'static str,
    /// Starts with the number typed.
    pub start: &'static str,
    /// Stops.
    pub stop: &'static str,
    /// It is over.
    pub over: &'static str,
    /// What will happen.
    pub info: &'static str,
}

/// The page as shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimerView {
    /// Labels.
    pub labels: TimerLabels,
    /// The countdown.
    pub state: TimerState,
    /// Number in the box when the page was opened.
    pub typed: String,
    /// What is wrong with the number.
    pub refusal: Option<&'static str>,
}

/// The page while it is open.
pub(crate) struct TimerForm {
    typed: String,
}

impl TimerForm {
    pub(crate) fn new() -> Self {
        Self { typed: "45".into() }
    }

    pub(crate) fn typed(&mut self, text: String) {
        self.typed = text;
    }

    /// The number typed, when it can be set.
    pub(crate) fn minutes(&self) -> Option<u16> {
        self.typed.parse().ok().filter(|m| MINUTES.contains(m))
    }

    pub(crate) fn view(&self, countdown: Option<&Countdown>, language: UiLanguage) -> TimerView {
        let t = |key| text(key, language);
        TimerView {
            labels: TimerLabels {
                title: t(TextKey::TimerTitle),
                back: t(TextKey::PageBack),
                quick: t(TextKey::TimerQuick),
                again: t(TextKey::TimerAgain),
                presets: PRESETS.map(|m| minutes_text(m, language)),
                other: t(TextKey::TimerOther),
                start: t(TextKey::TimerStart),
                stop: t(TextKey::TimerStop),
                over: t(TextKey::TimerOver),
                info: t(TextKey::TimerInfo),
            },
            state: countdown.map_or(TimerState::Idle, |c| c.state(language)),
            typed: self.typed.clone(),
            refusal: self
                .minutes()
                .is_none()
                .then(|| t(TextKey::TimerWrongNumber)),
        }
    }
}
