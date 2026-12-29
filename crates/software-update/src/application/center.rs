//! `UpdateCenter`: what is new, what the user decided, and whether a step is allowed now.
//! Fetching happens elsewhere, between `begin_…` and `…_ended`; every permit comes from the
//! privacy centre.

use std::time::Duration;

use privacy_permissions::application::center::PrivacyCenter;
use privacy_permissions::application::connections::ConnectionDenied;
use privacy_permissions::domain::connection::{
    ConnectionBasis, ConnectionOutcome, ConnectionPermit, ConnectionReceipt, UpdateAim,
    UserActionToken, Version,
};
use privacy_permissions::domain::log::UpdateNews;

use super::change_over::{End, Opening, tell_and_clean};
use super::ports::{FolderProblem, NotSaved, ProgramFiles, UpdateStore};
use super::verify::{InvalidRelease, VerifiedRelease, is_as_signed, verify};
use crate::domain::keys::TrustedKeySet;
use crate::domain::release::{ReleaseDate, ReleaseInfo};
use crate::domain::schedule::wait_before_check;
use crate::domain::state::{NotOffered, UpdateState};
use crate::domain::transaction::{Step, UpdateTransaction};

/// Facts about this copy of OKey.
#[derive(Debug, Clone)]
pub struct Facts {
    /// Version that is running.
    pub current: Version,
    /// There is an address new versions are released at.
    pub has_source: bool,
    /// Keys to trust.
    pub keys: TrustedKeySet,
    /// OKey runs with administrator rights.
    pub elevated: bool,
    /// The program that runs is the file `okey.exe`.
    pub is_okey_exe: bool,
}

/// Why nothing was begun. Nothing was connected in any case.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    /// This copy has no place of release or no keys yet.
    #[error("there is no place to update from")]
    NoSource,
    /// Something is going on already.
    #[error("another check or update is in progress")]
    Busy,
    /// OKey looked by itself less than a day ago.
    #[error("not yet time to check again")]
    NotDue,
    /// The gate said no.
    #[error(transparent)]
    Denied(#[from] ConnectionDenied),
    /// The state could not be written.
    #[error(transparent)]
    NotSaved(#[from] NotSaved),
    /// Nobody was offered this version.
    #[error("this version was not offered")]
    NotOffered,
    /// OKey runs with administrator rights.
    #[error("OKey runs as administrator")]
    Elevated,
    /// The program was renamed: an update would put another one next to it.
    #[error("the program is not called okey.exe")]
    Renamed,
    /// The folder cannot be updated.
    #[error(transparent)]
    Folder(#[from] FolderProblem),
    /// Another copy of OKey, in another folder, has an unfinished update.
    #[error("another copy has an unfinished update")]
    OtherCopy,
}

/// Result of a check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckResult {
    /// There is a new version; [`UpdateCenter::offer`] tells about it.
    Available(Version),
    /// The newest version is known and not offered. It is named with its date, so that
    /// somebody who only sees old information can notice.
    NotOffered {
        /// Newest version at the place of release.
        newest: Version,
        /// Its date.
        date: ReleaseDate,
        /// Why it is not offered.
        why: NotOffered,
    },
    /// Nothing arrived; not tried again.
    Failed(ConnectionOutcome),
    /// Something arrived that is not used.
    Invalid(InvalidRelease),
}

/// Why an update ended before anything was replaced. The version in use stays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum UpdateProblem {
    /// Not everything arrived.
    #[error("the download did not finish")]
    Connection(ConnectionOutcome),
    /// A file is not what was signed.
    #[error("a file is not what was signed")]
    Rejected,
    /// The files could not be written.
    #[error("the new files could not be written")]
    NotWritten,
}

/// What is going on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Idle,
    Checking,
    Downloading,
    /// Everything is there; the change follows at once.
    Ready,
    /// This is a new version that still has to show that it works.
    Settling,
}

/// The update centre.
pub struct UpdateCenter {
    store: Box<dyn UpdateStore>,
    files: Box<dyn ProgramFiles>,
    facts: Facts,
    state: UpdateState,
    offer: Option<VerifiedRelease>,
    phase: Phase,
}

impl UpdateCenter {
    /// The centre after [`super::change_over::recover`] told how this copy starts.
    pub fn new(
        mut store: Box<dyn UpdateStore>,
        files: Box<dyn ProgramFiles>,
        facts: Facts,
        opening: Opening,
    ) -> Self {
        let state = store.load();
        let phase = match opening {
            Opening::UnderWatch | Opening::WatchItself => Phase::Settling,
            Opening::Usual(_) | Opening::StartAgain => Phase::Idle,
        };
        Self {
            store,
            files,
            facts,
            state,
            offer: None,
            phase,
        }
    }

    /// Version that is running.
    pub fn current(&self) -> Version {
        self.facts.current
    }

    /// Whether this copy can look for updates at all.
    pub fn has_source(&self) -> bool {
        self.facts.has_source && self.facts.keys.active() > 0
    }

    /// The version offered now. The user reads what changed before anything is downloaded.
    pub fn offer(&self) -> Option<&ReleaseInfo> {
        self.offer.as_ref().map(VerifiedRelease::info)
    }

    /// Whether a check, a download or a change is going on.
    pub fn is_busy(&self) -> bool {
        self.phase != Phase::Idle
    }

    // ---- Checking ------------------------------------------------------------------------

    /// Time until OKey looks by itself; `None` when it does not, and then needs no timer.
    pub fn wait_before_check(&self, privacy: &PrivacyCenter, now: u64) -> Option<Duration> {
        let looks = privacy.may_check_by_itself() && self.has_source();
        looks.then(|| wait_before_check(self.state.last_check, now))
    }

    /// Asks for one check. `now`: seconds since 1970. A click is never too early and does not
    /// move the daily check.
    ///
    /// # Errors
    ///
    /// [`Refused`].
    pub fn begin_check(
        &mut self,
        privacy: &mut PrivacyCenter,
        click: Option<UserActionToken>,
        now: u64,
    ) -> Result<ConnectionPermit, Refused> {
        if !self.has_source() {
            return Err(Refused::NoSource);
        }
        if self.is_busy() {
            return Err(Refused::Busy);
        }
        let basis = match click {
            Some(click) if click.aim() == UpdateAim::Check => ConnectionBasis::UserAction(click),
            Some(_) => return Err(Refused::NotOffered),
            None => ConnectionBasis::Permission,
        };
        if basis == ConnectionBasis::Permission {
            if !privacy.may_check_by_itself() {
                return Err(ConnectionDenied::NotPermitted.into());
            }
            if wait_before_check(self.state.last_check, now) > Duration::ZERO {
                return Err(Refused::NotDue);
            }
            // Written first: a check that fails is not repeated the same day either.
            self.state.last_check = Some(now);
            self.store.save(&self.state)?;
        }
        let permit = privacy.allow_connection(basis, &[])?;
        self.phase = Phase::Checking;
        Ok(permit)
    }

    /// What arrived for a check.
    pub fn check_ended(
        &mut self,
        privacy: &mut PrivacyCenter,
        receipt: ConnectionReceipt,
        content: &[u8],
    ) -> CheckResult {
        self.phase = Phase::Idle;
        let outcome = receipt.outcome();
        privacy.connection_ended(receipt);
        if outcome != ConnectionOutcome::Done {
            return CheckResult::Failed(outcome);
        }
        let release = match verify(content, &self.facts.keys) {
            Ok(release) => release,
            Err(why) => {
                privacy.update_news(None, UpdateNews::Rejected);
                return CheckResult::Invalid(why);
            }
        };
        let (newest, date) = (release.info().version, release.info().date);
        let decision = self.state.may_offer(newest, self.facts.current);
        if self.state.saw(newest) {
            // Not saved: noticed again with the next check.
            let _next_time = self.store.save(&self.state);
        }
        match decision {
            Ok(()) => {
                self.offer = Some(release);
                CheckResult::Available(newest)
            }
            Err(why) => {
                self.offer = None;
                CheckResult::NotOffered { newest, date, why }
            }
        }
    }

    // ---- What the user decides -----------------------------------------------------------------

    /// "Later": nothing is offered until the next check finds it again.
    pub fn postpone(&mut self) {
        self.offer = None;
    }

    /// "Skip this version".
    ///
    /// # Errors
    ///
    /// [`NotSaved`]: skipped only until OKey ends.
    pub fn skip(&mut self) -> Result<(), NotSaved> {
        let Some(release) = self.offer.take() else {
            return Ok(());
        };
        self.state.skip(release.info().version);
        self.store.save(&self.state)
    }

    // ---- Updating ------------------------------------------------------------------------------

    /// Asks for the files of the version offered. Everything that could prevent the update is
    /// looked at before anything is downloaded.
    ///
    /// # Errors
    ///
    /// [`Refused`].
    pub fn begin_update(
        &mut self,
        privacy: &mut PrivacyCenter,
        click: UserActionToken,
    ) -> Result<ConnectionPermit, Refused> {
        if self.is_busy() {
            return Err(Refused::Busy);
        }
        // Files kept by the last update, which Windows still used at that time.
        self.clean_up();
        let place = self.files.place();
        if let Some(tx) = &self.state.transaction {
            let is_own = tx.is_about(&place);
            return Err(if is_own {
                Refused::Busy
            } else {
                Refused::OtherCopy
            });
        }
        let Some(release) = &self.offer else {
            return Err(Refused::NotOffered);
        };
        let info = release.info();
        if click.aim() != UpdateAim::Download(info.version) {
            return Err(Refused::NotOffered);
        }
        if self.facts.elevated {
            return Err(Refused::Elevated);
        }
        if !self.facts.is_okey_exe {
            return Err(Refused::Renamed);
        }
        self.files.check_folder()?;
        let changed: Vec<_> = info
            .files()
            .iter()
            .filter(|d| !self.files.is_current(d))
            .map(|d| d.file)
            .collect();
        let begun =
            UpdateTransaction::begin(info.version, self.facts.current, place, changed.clone());
        self.state.transaction = Some(begun.ok_or(Refused::NotOffered)?);
        if let Err(e) = self.store.save(&self.state) {
            self.state.transaction = None;
            return Err(e.into());
        }
        match privacy.allow_connection(ConnectionBasis::UserAction(click), &changed) {
            Ok(permit) => {
                self.phase = Phase::Downloading;
                Ok(permit)
            }
            Err(denied) => {
                self.forget();
                Err(denied.into())
            }
        }
    }

    /// What arrived for an update, in the order of the permit. When everything is as signed,
    /// it lies next to the files in use afterwards, and OKey can change over.
    ///
    /// # Errors
    ///
    /// [`UpdateProblem`]; nothing of the download is left.
    pub fn update_ended(
        &mut self,
        privacy: &mut PrivacyCenter,
        receipt: ConnectionReceipt,
        contents: &[Vec<u8>],
    ) -> Result<(), UpdateProblem> {
        self.phase = Phase::Idle;
        let outcome = receipt.outcome();
        privacy.connection_ended(receipt);
        let result = if outcome == ConnectionOutcome::Done {
            self.take_over(contents)
        } else {
            Err(UpdateProblem::Connection(outcome))
        };
        let version = self.offer().map(|info| info.version);
        match result {
            Ok(()) => self.phase = Phase::Ready,
            Err(problem) => {
                self.forget();
                let news = match problem {
                    UpdateProblem::Rejected => UpdateNews::Rejected,
                    UpdateProblem::Connection(_) | UpdateProblem::NotWritten => UpdateNews::Failed,
                };
                privacy.update_news(version, news);
            }
        }
        result
    }

    fn take_over(&mut self, contents: &[Vec<u8>]) -> Result<(), UpdateProblem> {
        let (Some(release), Some(tx)) = (&self.offer, &mut self.state.transaction) else {
            return Err(UpdateProblem::NotWritten);
        };
        let info = release.info();
        let files = tx.files.iter().map(|f| info.descriptor(*f));
        let files: Vec<_> = files
            .collect::<Option<_>>()
            .ok_or(UpdateProblem::Rejected)?;
        let all_there = files.len() == contents.len();
        // All of them before any is written.
        let mut pairs = files.iter().zip(contents);
        if !all_there || !pairs.all(|(file, content)| is_as_signed(file, content)) {
            return Err(UpdateProblem::Rejected);
        }
        for (file, content) in files.iter().zip(contents) {
            let written = self.files.put_new(file, content);
            written.map_err(|_| UpdateProblem::NotWritten)?;
        }
        tx.step = Step::Verified;
        let saved = self.store.save(&self.state);
        saved.map_err(|_| UpdateProblem::NotWritten)
    }

    /// The last update, when it is one of this folder.
    fn own(&self) -> Option<&UpdateTransaction> {
        let place = self.files.place();
        let tx = self.state.transaction.as_ref();
        tx.filter(|tx| tx.is_about(&place))
    }

    /// Drops an update that was not carried out, with everything downloaded.
    fn forget(&mut self) {
        if let Some(tx) = &mut self.state.transaction {
            (tx.step, tx.told) = (Step::Failed, true);
        }
        self.clean_up();
    }

    // ---- After an update ------------------------------------------------------------------------

    /// This new version has shown that it works, or the previous one says so.
    pub fn works(&mut self) -> Option<End> {
        if self.phase != Phase::Settling {
            return None;
        }
        self.phase = Phase::Idle;
        // The previous version may have written the file since.
        self.state = self.store.load();
        let tx = self.state.transaction.as_mut()?;
        (tx.step, tx.told) = (Step::Completed, true);
        let end = End::Installed(tx.target);
        // Not saved: the next start watches itself again, which does no harm.
        let _watched_again = self.store.save(&self.state);
        Some(end)
    }

    /// The previous version ended without a word while it was watching: this one watches
    /// itself from here on.
    pub fn watcher_is_gone(&mut self) {
        self.state = self.store.load();
        if let Some(tx) = &mut self.state.transaction
            && let Step::Awaiting { starts } = &mut tx.step
        {
            *starts = starts.saturating_add(1);
            let _noticed_one_start_later = self.store.save(&self.state);
        }
    }

    /// Deletes what the last update left. Windows does not delete a program that is still
    /// ending, so this may take more than one attempt; the next one is at the next start.
    pub fn clean_up(&mut self) {
        if self.phase == Phase::Idle && self.own().is_some_and(UpdateTransaction::is_over) {
            let store = self.store.as_mut();
            let _told_before = tell_and_clean(store, self.files.as_mut(), &mut self.state);
        }
    }

    /// The user removes OKey: deletes every file an update may have left next to it. The state
    /// itself is a file of the data folder and goes with that.
    pub fn removed(&mut self) {
        if self.own().is_some() {
            let _in_the_folder_the_user_deletes = self.files.clean_up();
        }
    }
}
