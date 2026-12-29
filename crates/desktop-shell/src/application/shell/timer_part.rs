//! `ShellApp`: the countdown.

use super::widget_part::Page;
use super::{Effect, Question, ShellApp};
use crate::application::countdown::{Countdown, Now, TimerBadge, TimerForm, TimerInput};
use crate::application::text::{self, TextKey};
use crate::domain::tray::TypingLabel;

impl ShellApp {
    /// It lies on the clock: without a clock there is no way to it.
    fn has_timer(&self) -> bool {
        self.settings.utilities.clock && self.settings.utilities.timer
    }

    /// The line below the time; `None`: switched off.
    pub(super) fn timer_badge(&self) -> Option<TimerBadge> {
        let badge = self.countdown.as_ref().map(Countdown::badge);
        self.has_timer().then(|| badge.unwrap_or(TimerBadge::Idle))
    }

    /// The label below the floating button when a countdown is over.
    pub(super) fn timer_label(&self) -> Option<TypingLabel> {
        let is_news = self.countdown.as_ref().is_some_and(Countdown::is_news);
        is_news.then(|| TypingLabel {
            text: text::text(TextKey::LabelTimeUp, self.language()),
            is_warning: true,
        })
    }

    /// The user did something about the countdown.
    pub(super) fn timer_used(&mut self, input: TimerInput) {
        if !self.has_timer() {
            return;
        }
        let Some(widget) = &mut self.widget else {
            return;
        };
        let form = match &mut widget.page {
            Some(Page::Timer(form)) => Some(form),
            _ => None,
        };
        match (form, input) {
            (Some(_), TimerInput::Open | TimerInput::Close) => widget.page = None,
            (None, TimerInput::Open) => widget.page = Some(Page::Timer(TimerForm::new())),
            (Some(form), TimerInput::Typed(text)) => form.typed(text),
            (Some(form), TimerInput::StartTyped(now)) => {
                if let Some(minutes) = form.minutes() {
                    self.start_timer(minutes, &now);
                }
            }
            (Some(_), TimerInput::Start(minutes, now)) => self.start_timer(minutes, &now),
            (Some(_), TimerInput::Stop) => self.stop_timer(),
            (None, _) => {}
        }
    }

    fn start_timer(&mut self, minutes: u16, now: &Now) {
        if self.is_counting() {
            // One at a time.
            return;
        }
        if let Some(countdown) = Countdown::start(minutes, now) {
            self.countdown = Some(countdown);
            self.timer_due(*now);
        }
    }

    pub(super) fn stop_timer(&mut self) {
        if self.is_counting() {
            self.effects.push(Effect::CountdownTimer(None));
        }
        self.countdown = None;
    }

    pub(super) fn is_counting(&self) -> bool {
        self.countdown.as_ref().is_some_and(Countdown::is_running)
    }

    /// The timer of [`Effect::CountdownTimer`] fired, or the computer woke up: waits for the
    /// rest, or tells the user.
    pub fn timer_due(&mut self, now: Now) {
        let language = self.language();
        let Some(countdown) = self.countdown.as_mut().filter(|c| c.is_running()) else {
            return;
        };
        self.effects.push(match countdown.wait(&now) {
            Some(wait) => Effect::CountdownTimer(Some(wait)),
            None => Effect::Ring(format!(
                "{}: {}",
                text::text(TextKey::TimerOver, language),
                countdown.details(language)
            )),
        });
    }

    /// The user opens the widget or clicks the button: the label has done its work.
    pub(super) fn notice_timer(&mut self) {
        if let Some(countdown) = &mut self.countdown {
            countdown.notice();
        }
    }

    /// The widget opens again after the user has seen that a countdown was over.
    pub(super) fn forget_seen_timer(&mut self) {
        if self
            .countdown
            .as_ref()
            .is_some_and(Countdown::is_over_and_seen)
        {
            self.countdown = None;
        }
    }

    /// The user wants to leave: asks first when that would lose a countdown.
    pub(super) fn leave(&mut self) {
        let counting = self.countdown.as_ref().filter(|c| c.is_running());
        match counting.map(Countdown::minutes) {
            Some(minutes) => {
                let question = text::leave_timer(minutes, self.language());
                self.ask(Question::LeaveTimer, question);
            }
            None => self.effects.push(Effect::Quit),
        }
    }

    /// The settings changed: without its switch nothing counts any more.
    pub(super) fn timer_settings_changed(&mut self) {
        if self.has_timer() {
            return;
        }
        self.stop_timer();
        if let Some(widget) = &mut self.widget
            && matches!(widget.page, Some(Page::Timer(_)))
        {
            widget.page = None;
        }
    }
}
