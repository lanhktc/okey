//! What OKey remembers about updates, and which versions it offers.

use privacy_permissions::domain::connection::Version;

use super::transaction::UpdateTransaction;

/// Most versions remembered as skipped or blocked; the oldest are dropped.
pub const MAX_VERSIONS: usize = 20;

/// Why a version is not offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotOffered {
    /// Not newer than the one that is running.
    NotNewer,
    /// The user skipped it.
    Skipped,
    /// It did not work on this computer.
    Blocked,
    /// OKey has already seen a newer one. WHY: somebody in between could keep offering a
    /// version that is rightly signed but whose faults are known.
    Outdated,
}

/// Everything in `update.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UpdateState {
    /// Last time OKey looked by itself, in seconds since 1970.
    pub last_check: Option<u64>,
    skipped: Vec<Version>,
    blocked: Vec<Version>,
    seen: Option<Version>,
    /// The update in progress, or the last one until the user was told how it ended.
    pub transaction: Option<UpdateTransaction>,
}

fn remember(list: &mut Vec<Version>, version: Version) {
    list.retain(|v| *v != version);
    list.push(version);
    let extra = list.len().saturating_sub(MAX_VERSIONS);
    list.drain(..extra);
}

impl UpdateState {
    /// The state from its parts.
    pub fn new(
        last_check: Option<u64>,
        skipped: Vec<Version>,
        blocked: Vec<Version>,
        seen: Option<Version>,
        transaction: Option<UpdateTransaction>,
    ) -> Self {
        let mut this = Self {
            last_check,
            seen,
            transaction,
            ..Self::default()
        };
        skipped.into_iter().for_each(|v| this.skip(v));
        blocked.into_iter().for_each(|v| this.block(v));
        this
    }

    /// Versions the user skipped.
    pub fn skipped(&self) -> &[Version] {
        &self.skipped
    }

    /// Versions that did not work here.
    pub fn blocked(&self) -> &[Version] {
        &self.blocked
    }

    /// Newest version OKey ever saw rightly signed.
    pub fn seen(&self) -> Option<Version> {
        self.seen
    }

    /// A rightly signed version was seen; `true` when it is the newest so far.
    pub fn saw(&mut self, version: Version) -> bool {
        let is_news = self.seen < Some(version);
        self.seen = self.seen.max(Some(version));
        is_news
    }

    /// The user does not want this version; later ones are offered as usual.
    pub fn skip(&mut self, version: Version) {
        remember(&mut self.skipped, version);
    }

    /// This version did not work here.
    pub fn block(&mut self, version: Version) {
        remember(&mut self.blocked, version);
    }

    /// Whether the version may be offered to somebody who runs `current`.
    ///
    /// # Errors
    ///
    /// [`NotOffered`]: why not.
    pub fn may_offer(&self, version: Version, current: Version) -> Result<(), NotOffered> {
        if version <= current {
            Err(NotOffered::NotNewer)
        } else if self.seen > Some(version) {
            Err(NotOffered::Outdated)
        } else if self.blocked.contains(&version) {
            Err(NotOffered::Blocked)
        } else if self.skipped.contains(&version) {
            Err(NotOffered::Skipped)
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    #[test]
    fn only_a_newer_version_neither_skipped_nor_blocked_is_offered() {
        let mut state = UpdateState::default();
        state.skip(v("0.2.0"));
        state.block(v("0.3.0"));
        let offer = |version| state.may_offer(v(version), v("0.1.5"));
        assert_eq!(offer("0.1.4"), Err(NotOffered::NotNewer));
        assert_eq!(offer("0.1.5"), Err(NotOffered::NotNewer));
        assert_eq!(offer("0.2.0"), Err(NotOffered::Skipped));
        assert_eq!(offer("0.3.0"), Err(NotOffered::Blocked));
        assert_eq!(offer("0.2.1"), Ok(()));
        assert!(state.saw(v("0.4.0")) && !state.saw(v("0.2.1")));
        let offer = |version| state.may_offer(v(version), v("0.1.5"));
        assert_eq!(offer("0.3.9"), Err(NotOffered::Outdated));
        assert_eq!(offer("0.4.0"), Ok(()));
    }

    #[test]
    fn the_lists_stay_short_and_keep_the_newest_entries() {
        let mut state = UpdateState::default();
        for n in 0..30 {
            state.skip(v(&format!("1.0.{n}")));
        }
        state.skip(v("1.0.29"));
        assert_eq!(state.skipped().len(), MAX_VERSIONS);
        assert_eq!(state.skipped().last(), Some(&v("1.0.29")));
    }
}
