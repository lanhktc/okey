//! From the previous version to the new one and, when that does not work, back
//! (logical design 5.3 and 5.4). At every moment there is an `okey.exe` that can be started.

use std::time::Duration;

use privacy_permissions::domain::connection::Version;

use super::ports::{FileFailed, Launcher, NotSaved, ProgramFiles, UpdateStore};
use crate::domain::recovery::{Recovery, Started, decide};
use crate::domain::state::UpdateState;
use crate::domain::transaction::{Step, UpdateTransaction};

/// The new version has to receive keys and show its icon within this time…
pub const READY_WITHIN: Duration = Duration::from_secs(15);
/// …and then keep running for this long.
pub const THEN_RUNS_FOR: Duration = Duration::from_secs(10);

/// Who is running after the change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum After {
    /// The new version works.
    NewRuns,
    /// The previous version was started again.
    PreviousRuns,
    /// Windows did not start any; `okey.exe` is the previous version.
    NothingRuns,
}

/// How the last update ended, to tell the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// The new version works.
    Installed(Version),
    /// It did not work; the previous one is back.
    RolledBack(Version),
    /// It was not put in place; the previous version stayed.
    NotInstalled(Version),
}

/// What this copy of OKey does after [`recover`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opening {
    /// Runs as usual, and tells how an update ended.
    Usual(Option<End>),
    /// Runs; says when it is ready, and waits for the previous version to agree.
    UnderWatch,
    /// Runs; decides itself whether it works.
    WatchItself,
    /// The right program is now `okey.exe`: starts that and leaves.
    StartAgain,
}

/// Puts every previous file back, the last one replaced first.
fn go_back(
    store: &mut dyn UpdateStore,
    files: &mut dyn ProgramFiles,
    state: &mut UpdateState,
    blocks: bool,
) -> Result<(), FileFailed> {
    let Some(tx) = &mut state.transaction else {
        return Ok(());
    };
    tx.step = Step::GoingBack { blocks };
    let (target, changed) = (tx.target, tx.files.clone());
    // Going back does not wait for a disk that cannot be written: every state so far leads
    // back too.
    let _leads_back_anyway = store.save(state);
    // All of them, also after a failure: each one that is back is one less to do.
    let results: Vec<_> = changed.iter().rev().map(|f| files.put_back(*f)).collect();
    results.into_iter().collect::<Result<(), _>>()?;
    if blocks {
        state.block(target);
    }
    if let Some(tx) = &mut state.transaction {
        tx.step = if blocks {
            Step::RolledBack
        } else {
            Step::Failed
        };
    }
    let _done_again_next_time = store.save(state);
    Ok(())
}

fn set_step(
    store: &mut dyn UpdateStore,
    state: &mut UpdateState,
    step: Step,
) -> Result<(), NotSaved> {
    if let Some(tx) = &mut state.transaction {
        tx.step = step;
    }
    store.save(state)
}

/// Puts the new version in place and watches it. Called by the previous version after it gave
/// up the keyboard, its icon and the lock against a second copy; it leaves afterwards.
pub fn change_over(
    store: &mut dyn UpdateStore,
    files: &mut dyn ProgramFiles,
    launcher: &mut dyn Launcher,
) -> After {
    let mut state = store.load();
    let place = files.place();
    let ready = |tx: &UpdateTransaction| tx.step == Step::Verified && tx.is_about(&place);
    if !state.transaction.as_ref().is_some_and(ready) {
        return previous(launcher);
    }
    let blocks = match put_in_place(store, files, &mut state) {
        Err(()) => false,
        Ok(()) => match launcher.start_watched() {
            None => true,
            Some(mut new) => {
                if new.is_ready_within(READY_WITHIN) && new.runs_for(THEN_RUNS_FOR) {
                    // Not saved: the new version writes the same as soon as it is told.
                    let _new_version_writes_it = set_step(store, &mut state, Step::Completed);
                    new.confirm();
                    return After::NewRuns;
                }
                new.stop();
                true
            }
        },
    };
    // When a file cannot be put back, `okey.exe` tries again as soon as it starts.
    let _tried_again_at_start = go_back(store, files, &mut state, blocks);
    previous(launcher)
}

fn put_in_place(
    store: &mut dyn UpdateStore,
    files: &mut dyn ProgramFiles,
    state: &mut UpdateState,
) -> Result<(), ()> {
    set_step(store, state, Step::Swapping).map_err(|_| ())?;
    let changed = state.transaction.as_ref().map(|tx| tx.files.clone());
    for file in changed.into_iter().flatten() {
        files.swap_in(file).map_err(|_| ())?;
    }
    set_step(store, state, Step::Awaiting { starts: 0 }).map_err(|_| ())
}

fn previous(launcher: &mut dyn Launcher) -> After {
    if launcher.start() {
        After::PreviousRuns
    } else {
        After::NothingRuns
    }
}

/// Finishes or takes back what an earlier run left unfinished. Has to be called before
/// anything else of OKey starts, by the only copy that runs.
pub fn recover(
    store: &mut dyn UpdateStore,
    files: &mut dyn ProgramFiles,
    started: Started,
) -> Opening {
    let mut state = store.load();
    let place = files.place();
    // The one of another copy is left to that copy.
    let own = state.transaction.as_ref().filter(|tx| tx.is_about(&place));
    match decide(own, started) {
        Recovery::None => Opening::Usual(None),
        Recovery::LeaveToWatcher => Opening::UnderWatch,
        Recovery::WatchItself => {
            // Not saved: it is watched all the same, only a crash is noticed one start later.
            let _watched_anyway = set_step(store, &mut state, Step::Awaiting { starts: 1 });
            Opening::WatchItself
        }
        Recovery::DropDownload => {
            if let Some(tx) = &mut state.transaction {
                tx.step = Step::Failed;
            }
            Opening::Usual(tell_and_clean(store, files, &mut state))
        }
        Recovery::TellAndClean => Opening::Usual(tell_and_clean(store, files, &mut state)),
        Recovery::GoBack { blocks } => {
            let is_previous = state
                .transaction
                .as_ref()
                .is_some_and(|tx| tx.previous == started.version);
            match go_back(store, files, &mut state, blocks) {
                // WHY not again and again: the program that runs is better than none.
                Err(FileFailed) => Opening::Usual(None),
                Ok(()) if is_previous && !started.as_old_file => {
                    Opening::Usual(tell_and_clean(store, files, &mut state))
                }
                Ok(()) => Opening::StartAgain,
            }
        }
    }
}

/// What to tell, once; deletes the previous files and forgets the update when they are gone.
pub(super) fn tell_and_clean(
    store: &mut dyn UpdateStore,
    files: &mut dyn ProgramFiles,
    state: &mut UpdateState,
) -> Option<End> {
    let tx = state.transaction.as_mut()?;
    let end = match tx.step {
        Step::Completed => End::Installed(tx.target),
        Step::RolledBack => End::RolledBack(tx.target),
        _ => End::NotInstalled(tx.target),
    };
    let news = (!std::mem::replace(&mut tx.told, true)).then_some(end);
    if files.clean_up().is_ok() {
        state.transaction = None;
    }
    let _told_again_next_time = store.save(state);
    news
}
