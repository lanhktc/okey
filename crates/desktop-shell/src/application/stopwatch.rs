//! The stopwatches on the page of the timer. Like the countdown they compare moments and never
//! add up seconds, so nothing has to happen while nobody looks; they live only in memory.
//!
//! AI-DLC: unit=desktop-shell story=US-desktop-shell-stopwatch
//! adr=ADR-desktop-shell-widget-utilities

use super::countdown::{Now, figures};

const SECOND_MS: u64 = 1000;
/// The longest time shown, in seconds: 99:59:59.
const LONGEST: u64 = 100 * 3600 - 1;

/// A stopwatch: unused, running or paused (`Stopwatch` of the domain model). The window counts
/// the seconds itself: the state does not change every second.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Stopwatch {
    /// Milliseconds counted before the last pause.
    before: u64,
    /// When it was started, or went on after a pause; `None`: it stands still.
    since: Option<u64>,
}

impl Stopwatch {
    /// Starts it, pauses it, or lets it go on.
    pub(crate) fn toggle(&mut self, now: &Now) {
        if self.is_running() {
            self.before = self.counted_ms(now);
            self.since = None;
        } else {
            self.since = Some(now.ticks);
        }
    }

    /// Whether it counts.
    pub fn is_running(&self) -> bool {
        self.since.is_some()
    }

    /// Whether it stands at the beginning: there is nothing to set back.
    pub fn is_unused(&self) -> bool {
        *self == Self::default()
    }

    fn counted_ms(&self, now: &Now) -> u64 {
        let running = self.since.map_or(0, |s| now.ticks.saturating_sub(s));
        self.before.saturating_add(running)
    }

    /// Whole seconds counted, as far as they are shown.
    pub(crate) fn seconds(&self, now: &Now) -> u64 {
        (self.counted_ms(now) / SECOND_MS).min(LONGEST)
    }

    /// "12:31", and from an hour on "1:12:31".
    pub fn words(&self, now: &Now) -> String {
        figures(self.seconds(now))
    }

    /// How long the words for `now` stay right while it runs: 1 to 1000 milliseconds.
    pub fn ms_to_next_second(&self, now: &Now) -> u32 {
        let rest = SECOND_MS - self.counted_ms(now) % SECOND_MS;
        u32::try_from(rest).unwrap_or(1000)
    }
}

/// Most sessions at the same time: as many as the page has room for without scrolling.
pub const MOST_SESSIONS: u8 = 5;

/// One thing that is timed: a stopwatch with its number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Session {
    /// 1 to [`MOST_SESSIONS`].
    pub number: u8,
    /// Its time.
    pub watch: Stopwatch,
}

/// The sessions, in the order of their numbers (`StopwatchSet` of the domain model). There is
/// always one, and one is chosen: the one the buttons are about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StopwatchSet {
    sessions: Vec<Session>,
    /// Never one that is not there.
    chosen: Session,
}

impl Default for StopwatchSet {
    fn default() -> Self {
        let first = Session {
            number: 1,
            watch: Stopwatch::default(),
        };
        Self {
            sessions: vec![first],
            chosen: first,
        }
    }
}

impl StopwatchSet {
    /// All of them.
    pub fn sessions(&self) -> &[Session] {
        &self.sessions
    }

    /// The one the buttons are about.
    pub fn chosen(&self) -> Session {
        self.chosen
    }

    /// Whether there is room for another one.
    pub fn can_add(&self) -> bool {
        self.sessions.len() < usize::from(MOST_SESSIONS)
    }

    /// Whether the chosen one can go: the last one stays.
    pub fn can_remove(&self) -> bool {
        self.sessions.len() > 1
    }

    /// How many are counting.
    pub fn running(&self) -> usize {
        self.sessions
            .iter()
            .filter(|s| s.watch.is_running())
            .count()
    }

    /// The one that was started last, among those that count.
    pub fn latest(&self) -> Option<Session> {
        let running = self.sessions.iter().filter(|s| s.watch.is_running());
        running.max_by_key(|s| s.watch.since).copied()
    }

    /// Whose seconds the page follows; `None`: nothing changes.
    ///
    /// WHY one and not all: they were started at different moments, and the page would be
    /// painted once a second for each of them.
    pub fn beat(&self) -> Option<Stopwatch> {
        let chosen = Some(self.chosen).filter(|s| s.watch.is_running());
        chosen.or_else(|| self.latest()).map(|s| s.watch)
    }

    /// Starts another one, which gets the smallest free number and is chosen.
    pub(crate) fn add(&mut self, now: &Now) {
        let is_free = |n: &u8| self.sessions.iter().all(|s| s.number != *n);
        let Some(number) = (1..=MOST_SESSIONS).find(is_free) else {
            return;
        };
        let mut watch = Stopwatch::default();
        watch.toggle(now);
        self.chosen = Session { number, watch };
        let place = self.sessions.partition_point(|s| s.number < number);
        self.sessions.insert(place, self.chosen);
    }

    /// Removes the chosen one; the next one is chosen, or the one before when none follows.
    pub(crate) fn remove(&mut self) {
        if !self.can_remove() {
            return;
        }
        let number = self.chosen.number;
        self.sessions.retain(|s| s.number != number);
        let next = self.sessions.iter().find(|s| s.number > number);
        if let Some(session) = next.or(self.sessions.last()) {
            self.chosen = *session;
        }
    }

    /// Chooses a session; `false`: it is not there any more.
    pub(crate) fn choose(&mut self, number: u8) -> bool {
        let found = self.sessions.iter().find(|s| s.number == number);
        if let Some(session) = found {
            self.chosen = *session;
        }
        found.is_some()
    }

    /// Starts the chosen one, pauses it, or lets it go on.
    pub(crate) fn toggle(&mut self, now: &Now) {
        self.change(|watch| watch.toggle(now));
    }

    /// Sets the chosen one back.
    pub(crate) fn reset(&mut self) {
        self.change(|watch| *watch = Stopwatch::default());
    }

    fn change(&mut self, change: impl FnOnce(&mut Stopwatch)) {
        change(&mut self.chosen.watch);
        for session in &mut self.sessions {
            if session.number == self.chosen.number {
                *session = self.chosen;
            }
        }
    }
}
