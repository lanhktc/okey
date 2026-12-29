//! An update from the click to its end. It is written down before every step, so that after a
//! power cut OKey knows what to do.

use privacy_permissions::domain::connection::{ProgramFile, Version};

/// How far an update is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Files are being downloaded.
    Downloading,
    /// Every new file is next to the old one, complete and checked.
    Verified,
    /// Files are being replaced.
    Swapping,
    /// The new version is in place and has to show that it works. `starts`: how often it was
    /// started without anybody watching it.
    Awaiting {
        /// Starts without a watcher.
        starts: u32,
    },
    /// The previous files are being put back. `blocks`: because the new version did not work.
    GoingBack {
        /// The version is not offered again.
        blocks: bool,
    },
    /// The new version works.
    Completed,
    /// The previous version is back because the new one did not work.
    RolledBack,
    /// Nothing changed in the end, for a reason that is not the new version.
    Failed,
}

/// An update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateTransaction {
    /// The new version.
    pub target: Version,
    /// The version it replaces.
    pub previous: Version,
    /// Files that differ, in the order they are replaced; OKey itself is the last one.
    pub files: Vec<ProgramFile>,
    /// Which program folder it is about, see [`Self::is_about`].
    pub place: String,
    /// How far it is.
    pub step: Step,
    /// The user knows how it ended; only the previous files are still there.
    pub told: bool,
}

impl UpdateTransaction {
    /// An update in the folder `place` that begins with downloading `files`. `None` when it would not change OKey
    /// itself: then no new version could ever show that it works.
    pub fn begin(
        target: Version,
        previous: Version,
        place: String,
        mut files: Vec<ProgramFile>,
    ) -> Option<Self> {
        files.sort_unstable();
        files.dedup();
        let changes_okey = files.last() == Some(&ProgramFile::Okey);
        (target > previous && changes_okey).then_some(Self {
            target,
            previous,
            files,
            place,
            step: Step::Downloading,
            told: false,
        })
    }

    /// Whether it is about the program in this folder. WHY it can be another one: copies that
    /// are not portable share one data folder, and nobody may put the files of one of them
    /// back in the folder of another.
    pub fn is_about(&self, place: &str) -> bool {
        self.place == place
    }

    /// Whether it is over; then only the user has to be told and files to be deleted.
    pub fn is_over(&self) -> bool {
        matches!(self.step, Step::Completed | Step::RolledBack | Step::Failed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn okey_itself_is_replaced_last_and_always() {
        let v = |t| Version::parse(t).unwrap();
        let files = vec![
            ProgramFile::Okey,
            ProgramFile::License,
            ProgramFile::OkeyNet,
        ];
        let tx = UpdateTransaction::begin(v("0.2.0"), v("0.1.0"), "here".into(), files).unwrap();
        let order = [
            ProgramFile::License,
            ProgramFile::OkeyNet,
            ProgramFile::Okey,
        ];
        assert_eq!(tx.files, order);
        let only_text =
            UpdateTransaction::begin(v("0.2.0"), v("0.1.0"), "here".into(), order[..2].to_vec());
        assert_eq!(only_text, None);
        assert_eq!(
            UpdateTransaction::begin(v("0.1.0"), v("0.1.0"), "here".into(), order.to_vec()),
            None
        );
    }
}
