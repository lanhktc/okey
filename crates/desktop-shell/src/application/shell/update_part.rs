//! `ShellApp`: looking for updates, the window about them, and the moment after an update.
//! The update centre decides; this part shows it and passes on what the user did.
//!
//! This is the only file that turns a click into a [`UserActionToken`]; a test checks that.

use std::time::Duration;

use privacy_permissions::domain::connection::{UpdateAim, UserActionToken, Version};
use privacy_permissions::domain::log::UpdateNews;
use privacy_permissions::domain::permission::PermissionKind;
use software_update::application::center::{CheckResult, Refused, UpdateCenter, UpdateProblem};
use software_update::application::change_over::{End, Opening, READY_WITHIN, THEN_RUNS_FOR};
use software_update::domain::schedule::AFTER_START;

use super::{Effect, ShellApp};
use crate::application::sheet::{SheetButton, SheetPart, SheetView};
use crate::application::text::{TextKey, text};
use crate::application::update_text::{self, UpdateStatus};
use crate::application::updates::{Fetched, UpdateTimer, Updates};

/// The previous version needs a moment to end before its file can be deleted.
const UNTIL_CLEAN_UP: Duration = Duration::from_secs(3);

/// What the window about updates shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Showing {
    Checking,
    Downloading(Version),
    Offer,
    Result(CheckResult),
    Refused(Refused),
    Problem(UpdateProblem),
}

/// Whether this new version has shown that it works.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Settling {
    /// Nothing to show.
    No,
    /// The previous version is watching.
    Watched { ready: bool },
    /// Nobody is watching.
    Alone { ready: bool },
}

/// Updates and what is open about them.
pub(super) struct UpdatePart {
    center: UpdateCenter,
    clock: Box<dyn Fn() -> u64>,
    showing: Option<Showing>,
    /// The check going on was not asked for: only a new version is told.
    quiet: bool,
    /// A new version was found and the user does not know yet.
    untold: bool,
    /// The timer of the daily check is running.
    planned: bool,
    settling: Settling,
}

impl UpdatePart {
    pub(super) fn new(updates: Updates) -> (Self, Opening) {
        let Updates {
            store,
            files,
            facts,
            opening,
            clock,
        } = updates;
        let settling = match opening {
            Opening::UnderWatch => Settling::Watched { ready: false },
            Opening::WatchItself => Settling::Alone { ready: false },
            Opening::Usual(_) | Opening::StartAgain => Settling::No,
        };
        let part = Self {
            center: UpdateCenter::new(store, files, facts, opening),
            clock,
            showing: None,
            quiet: false,
            untold: false,
            planned: false,
            settling,
        };
        (part, opening)
    }
}

impl ShellApp {
    /// After start: tells how an update ended, or begins to show that this version works.
    pub(super) fn open_updates(&mut self, opening: Opening) {
        match opening {
            Opening::Usual(Some(end)) => self.tell_end(end),
            Opening::WatchItself => self.set_timer(UpdateTimer::Settle, Some(READY_WITHIN)),
            Opening::Usual(None) | Opening::UnderWatch | Opening::StartAgain => {}
        }
        self.plan_check();
    }

    fn set_timer(&mut self, timer: UpdateTimer, after: Option<Duration>) {
        self.effects.push(Effect::UpdateTimer(timer, after));
    }

    fn tell_end(&mut self, end: End) {
        let (version, news) = match end {
            End::Installed(v) => (v, UpdateNews::Installed),
            End::RolledBack(v) => (v, UpdateNews::RolledBack),
            End::NotInstalled(v) => (v, UpdateNews::Failed),
        };
        self.privacy.center.update_news(Some(version), news);
        let current = self.updates.center.current();
        let message = update_text::end(end, current, self.language());
        self.effects.push(Effect::Notify(message));
    }

    // ---- Daily check ---------------------------------------------------------------------

    /// Starts or stops the timer of the daily check when the permission was changed; without
    /// the permission there is none.
    pub(super) fn plan_check(&mut self) {
        let part = &mut self.updates;
        let wait = part
            .center
            .wait_before_check(&self.privacy.center, (part.clock)());
        if wait.is_some() != part.planned {
            part.planned = wait.is_some();
            let after = wait.map(|w| w.max(AFTER_START));
            self.set_timer(UpdateTimer::Check, after);
        }
    }

    /// The computer was asleep, and its timers with it: the wait begins anew with what is left.
    pub fn woke_up(&mut self) {
        self.updates.planned = false;
        self.plan_check();
    }

    /// A timer of [`Effect::UpdateTimer`] fired.
    pub fn update_timer(&mut self, timer: UpdateTimer) {
        if self.removed {
            return;
        }
        match timer {
            UpdateTimer::Check => self.time_to_check(),
            UpdateTimer::CleanUp => self.updates.center.clean_up(),
            UpdateTimer::Settle => match self.updates.settling {
                Settling::Alone { ready: true } => self.works(),
                // It cannot receive keys or show its icon: the next start goes back.
                Settling::Alone { ready: false } => self.effects.push(Effect::StartAgain),
                Settling::No | Settling::Watched { .. } => {}
            },
        }
    }

    fn time_to_check(&mut self) {
        let part = &mut self.updates;
        part.planned = false;
        let now = (part.clock)();
        let wait = part.center.wait_before_check(&self.privacy.center, now);
        if wait == Some(Duration::ZERO)
            && let Ok(permit) = part.center.begin_check(&mut self.privacy.center, None, now)
        {
            part.quiet = true;
            self.effects.push(Effect::Fetch(permit));
        }
        self.plan_check();
    }

    /// Tells about a new version once, and not on top of a full-screen application.
    pub(super) fn tell_offer(&mut self) {
        let full_screen = self.full_screen_window || self.full_screen_taskbar;
        if !self.updates.untold || full_screen {
            return;
        }
        self.updates.untold = false;
        if let Some(version) = self.updates.center.offer().map(|o| o.version) {
            let message = update_text::offered(version, self.language());
            self.effects.push(Effect::Notify(message));
        }
    }

    /// The user clicked a notification: the one about a new version leads to its changes.
    pub fn notification_clicked(&mut self) {
        let is_free = self.updates.showing.is_none() && !self.removed;
        if is_free && self.updates.center.offer().is_some() {
            self.updates.untold = false;
            self.show_update(Showing::Offer);
        }
    }

    // ---- What the user does ----------------------------------------------------------------

    fn show_update(&mut self, showing: Showing) {
        self.updates.showing = Some(showing);
        self.effects.push(Effect::RaiseUpdate);
    }

    /// "Check for updates": one connection, whatever the permission says.
    pub(super) fn check_for_updates(&mut self) {
        let part = &mut self.updates;
        if part.quiet {
            // OKey is asking right now: the user sees the answer.
            part.quiet = false;
            self.show_update(Showing::Checking);
            return;
        }
        if let Some(Showing::Checking | Showing::Downloading(_)) = part.showing {
            self.effects.push(Effect::RaiseUpdate);
            return;
        }
        let click = UserActionToken::from_click(UpdateAim::Check);
        let now = (part.clock)();
        let begun = part
            .center
            .begin_check(&mut self.privacy.center, Some(click), now);
        match begun {
            Ok(permit) => {
                self.show_update(Showing::Checking);
                self.effects.push(Effect::Fetch(permit));
            }
            Err(why) => self.show_update(Showing::Refused(why)),
        }
        self.read_log();
    }

    /// The user pressed a button of the window about updates.
    pub fn update_used(&mut self, button: SheetButton) {
        let Some(showing) = self.updates.showing.take() else {
            return;
        };
        match (showing, button) {
            (Showing::Offer, SheetButton::Allow) => self.update_now(),
            (Showing::Offer, SheetButton::Skip) => {
                if let Err(e) = self.updates.center.skip() {
                    self.show_update(Showing::Refused(e.into()));
                }
            }
            (Showing::Offer, SheetButton::Leave) => self.updates.center.postpone(),
            (Showing::Checking | Showing::Downloading(_), SheetButton::Leave) => {
                self.effects.push(Effect::StopFetch);
            }
            (_, SheetButton::Leave) => {}
            // Not a button of this window.
            _ => self.updates.showing = Some(showing),
        }
    }

    fn update_now(&mut self) {
        let Some(version) = self.updates.center.offer().map(|o| o.version) else {
            return;
        };
        let click = UserActionToken::from_click(UpdateAim::Download(version));
        let center = &mut self.updates.center;
        match center.begin_update(&mut self.privacy.center, click) {
            Ok(permit) => {
                self.show_update(Showing::Downloading(version));
                self.effects.push(Effect::Fetch(permit));
            }
            Err(why) => self.show_update(Showing::Refused(why)),
        }
        self.read_log();
    }

    /// Result of [`Effect::Fetch`].
    pub fn fetched(&mut self, fetched: Fetched) {
        if self.removed {
            // WHY not even the log: its folder may just have been deleted, as the user wished.
            return;
        }
        let Fetched { receipt, contents } = fetched;
        let quiet = std::mem::take(&mut self.updates.quiet);
        let asked = self.updates.showing.is_some();
        let center = &mut self.updates.center;
        if receipt.aim() == UpdateAim::Check {
            let content = contents.first().map_or(&[][..], Vec::as_slice);
            let result = center.check_ended(&mut self.privacy.center, receipt, content);
            match result {
                CheckResult::Available(_) if quiet => {
                    self.updates.untold = true;
                    self.tell_offer();
                }
                CheckResult::Available(_) if asked => self.show_update(Showing::Offer),
                // Closed while it was going on: not now.
                CheckResult::Available(_) => self.updates.center.postpone(),
                _ if asked && !quiet => self.show_update(Showing::Result(result)),
                _ => {}
            }
            // OKey looked by itself while the user was reading, and the offer is no more.
            let is_gone = self.updates.center.offer().is_none();
            if is_gone && self.updates.showing == Some(Showing::Offer) {
                self.updates.showing = None;
            }
        } else {
            match center.update_ended(&mut self.privacy.center, receipt, &contents) {
                Ok(()) => {
                    self.updates.showing = None;
                    self.effects.push(Effect::ChangeOver);
                }
                Err(problem) if asked => self.show_update(Showing::Problem(problem)),
                Err(_) => {}
            }
        }
        self.read_log();
    }

    // ---- What the user sees ------------------------------------------------------------------

    /// The window about updates, `None` when closed.
    pub fn update_view(&self) -> Option<SheetView> {
        let showing = self.updates.showing?;
        let language = self.language();
        let current = self.updates.center.current();
        let t = |key| text(key, language);
        let title = t(TextKey::UpdateTitle);
        let simple = |message: String, button| SheetView {
            offers_update: false,
            title,
            parts: vec![SheetPart::Text(message)],
            buttons: vec![(SheetButton::Leave, t(button))],
        };
        Some(match showing {
            Showing::Offer => {
                let release = self.updates.center.offer()?;
                SheetView {
                    offers_update: true,
                    title,
                    parts: vec![
                        SheetPart::Text(update_text::offer(release, current, language)),
                        SheetPart::Reader(update_text::changes(release, language)),
                    ],
                    buttons: vec![
                        (SheetButton::Allow, t(TextKey::UpdateStart)),
                        (SheetButton::Leave, t(TextKey::UpdateLater)),
                        (SheetButton::Skip, t(TextKey::UpdateSkip)),
                    ],
                }
            }
            Showing::Checking => simple(update_text::checking(language), TextKey::SheetCancel),
            Showing::Downloading(version) => simple(
                update_text::downloading(version, language),
                TextKey::SheetCancel,
            ),
            Showing::Result(result) => simple(
                update_text::check_result(result, current, language),
                TextKey::Close,
            ),
            Showing::Refused(why) => simple(update_text::refused(why, language), TextKey::Close),
            Showing::Problem(problem) => {
                simple(update_text::problem(problem, language), TextKey::Close)
            }
        })
    }

    /// What the page "General" says about updates.
    pub(super) fn update_status(&self) -> UpdateStatus {
        if self.privacy.center.updates_forbidden() {
            UpdateStatus::Forbidden
        } else if !self.updates.center.has_source() {
            UpdateStatus::NoSource
        } else if self.privacy.center.may_check_by_itself() {
            UpdateStatus::ByItself
        } else {
            UpdateStatus::OnClick
        }
    }

    /// "Check for updates once a day": opens the request for exactly this permission.
    pub(super) fn ask_for_daily_check(&mut self) {
        self.permission_pressed(PermissionKind::AutoUpdateCheck);
    }

    // ---- After an update ------------------------------------------------------------------------

    /// Whether the tray icon is there; told after every change of the view. Together with
    /// receiving keys this is what "it works" means.
    pub fn icon_shown(&mut self, shown: bool) {
        let works = shown && self.input.is_some() && !self.tray.channel_failed();
        match &mut self.updates.settling {
            Settling::Watched { ready } if works && !*ready => {
                *ready = true;
                self.effects.push(Effect::SayReady);
            }
            Settling::Alone { ready } if works && !*ready => {
                *ready = true;
                self.set_timer(UpdateTimer::Settle, Some(THEN_RUNS_FOR));
            }
            _ => {}
        }
    }

    /// The previous version agreed (`true`), or ended without a word.
    pub fn watcher_said(&mut self, stay: bool) {
        let Settling::Watched { .. } = self.updates.settling else {
            return;
        };
        if stay {
            self.works();
        } else {
            self.updates.center.watcher_is_gone();
            self.updates.settling = Settling::Alone { ready: false };
            self.set_timer(UpdateTimer::Settle, Some(READY_WITHIN));
        }
    }

    fn works(&mut self) {
        self.updates.settling = Settling::No;
        if let Some(end) = self.updates.center.works() {
            self.tell_end(end);
            self.set_timer(UpdateTimer::CleanUp, Some(UNTIL_CLEAN_UP));
        }
        self.plan_check();
    }

    /// OKey is leaving in good order. A new version that was ready has shown enough; `true`:
    /// the previous version is still watching and has to know that this is no failure.
    pub fn leaves_in_order(&mut self) -> bool {
        if self.removed {
            return false;
        }
        match self.updates.settling {
            Settling::Alone { ready: true } => {
                self.works();
                false
            }
            Settling::Watched { ready } => ready,
            Settling::No | Settling::Alone { ready: false } => false,
        }
    }

    /// OKey is being removed: nothing is fetched any more, and no file of an update stays.
    pub(super) fn updates_removed(&mut self) {
        self.updates.showing = None;
        self.updates.center.removed();
        self.effects.push(Effect::StopFetch);
        self.set_timer(UpdateTimer::Check, None);
    }
}
