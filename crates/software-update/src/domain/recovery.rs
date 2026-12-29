//! What to do with an unfinished update when OKey starts (logical design 5.4).

use super::transaction::{Step, UpdateTransaction};
use privacy_permissions::domain::connection::Version;

/// How this copy of OKey was started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Started {
    /// Its version.
    pub version: Version,
    /// The user opened the kept previous version, `okey.old.exe`.
    pub as_old_file: bool,
    /// The previous version started it and is watching.
    pub watched: bool,
}

/// What to do first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recovery {
    /// Nothing is unfinished.
    None,
    /// Nothing was replaced yet: delete what was downloaded.
    DropDownload,
    /// Put the previous files back. `blocks`: the new version did not work.
    GoBack {
        /// The version is not offered again.
        blocks: bool,
    },
    /// This is the new version, and nobody is watching: it watches itself.
    WatchItself,
    /// This is the new version and the previous one is watching: it decides.
    LeaveToWatcher,
    /// It is over: tell the user and delete the previous files.
    TellAndClean,
}

/// Decides. The program that runs may be the previous or the new one in every state, because
/// the power can be cut between any two steps.
pub fn decide(transaction: Option<&UpdateTransaction>, started: Started) -> Recovery {
    let Some(tx) = transaction else {
        return Recovery::None;
    };
    let is_new = started.version == tx.target;
    match tx.step {
        Step::Downloading | Step::Verified => Recovery::DropDownload,
        Step::Swapping => Recovery::GoBack { blocks: false },
        Step::GoingBack { blocks } => Recovery::GoBack { blocks },
        Step::Awaiting { .. } if started.as_old_file || !is_new => {
            Recovery::GoBack { blocks: true }
        }
        Step::Awaiting { .. } if started.watched => Recovery::LeaveToWatcher,
        Step::Awaiting { starts: 0 } => Recovery::WatchItself,
        Step::Awaiting { .. } => Recovery::GoBack { blocks: true },
        // Opened on purpose although the new version was fine: the user wants the old one.
        Step::Completed if started.as_old_file => Recovery::GoBack { blocks: true },
        Step::Completed | Step::RolledBack | Step::Failed => Recovery::TellAndClean,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use privacy_permissions::domain::connection::ProgramFile;

    const BACK: Recovery = Recovery::GoBack { blocks: true };

    fn v(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    fn at(step: Step, version: &str, as_old_file: bool, watched: bool) -> Recovery {
        let files = vec![ProgramFile::Okey];
        let mut tx =
            UpdateTransaction::begin(v("0.2.0"), v("0.1.0"), "here".into(), files).unwrap();
        tx.step = step;
        let version = v(version);
        decide(
            Some(&tx),
            Started {
                version,
                as_old_file,
                watched,
            },
        )
    }

    #[test]
    fn every_row_of_the_table() {
        let first = Step::Awaiting { starts: 0 };
        for (step, version, old, watched, expected) in [
            (
                Step::Downloading,
                "0.1.0",
                false,
                false,
                Recovery::DropDownload,
            ),
            (
                Step::Verified,
                "0.1.0",
                false,
                false,
                Recovery::DropDownload,
            ),
            (
                Step::Swapping,
                "0.1.0",
                false,
                false,
                Recovery::GoBack { blocks: false },
            ),
            (
                Step::Swapping,
                "0.2.0",
                false,
                false,
                Recovery::GoBack { blocks: false },
            ),
            (
                Step::Swapping,
                "0.1.0",
                true,
                false,
                Recovery::GoBack { blocks: false },
            ),
            (first, "0.2.0", false, true, Recovery::LeaveToWatcher),
            (first, "0.2.0", false, false, Recovery::WatchItself),
            (Step::Awaiting { starts: 1 }, "0.2.0", false, false, BACK),
            (first, "0.1.0", true, false, BACK),
            (first, "0.1.0", false, false, BACK),
            (
                Step::GoingBack { blocks: true },
                "0.2.0",
                false,
                false,
                BACK,
            ),
            (
                Step::GoingBack { blocks: false },
                "0.1.0",
                false,
                false,
                Recovery::GoBack { blocks: false },
            ),
            (
                Step::Completed,
                "0.2.0",
                false,
                false,
                Recovery::TellAndClean,
            ),
            (Step::Completed, "0.1.0", true, false, BACK),
            (
                Step::RolledBack,
                "0.1.0",
                false,
                false,
                Recovery::TellAndClean,
            ),
            (Step::Failed, "0.1.0", false, false, Recovery::TellAndClean),
        ] {
            assert_eq!(
                at(step, version, old, watched),
                expected,
                "{step:?} {version} {old}"
            );
        }
        let started = Started {
            version: v("0.1.0"),
            as_old_file: true,
            watched: false,
        };
        assert_eq!(decide(None, started), Recovery::None);
    }
}
