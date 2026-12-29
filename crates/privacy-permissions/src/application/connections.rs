//! `PrivacyCenter`: the rules for connections, and what the log tells about them. The only
//! place that creates a [`ConnectionPermit`].
//!
//! | Basis | What may be done |
//! |---|---|
//! | the user clicked "check" | one check |
//! | the user clicked "update" for version X | the files of version X |
//! | the permission is on | a check (the caller keeps to once a day) |
//! | the administrator forbids updates | nothing, whoever asks |

use super::center::PrivacyCenter;
use super::ports::NotWritten;
use crate::domain::connection::{
    ConnectionBasis, ConnectionPermit, ConnectionReceipt, ProgramFile, UpdateAim, Version,
};
use crate::domain::log::{AllowedBy, LogEvent, Refusal, UpdateNews};
use crate::domain::permission::PermissionKind;

/// Why there is no permit. Nothing was connected in any case.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ConnectionDenied {
    /// The administrator forbids updates.
    #[error("updates are forbidden by the administrator")]
    ByAdministrator,
    /// The permission is off.
    #[error("the permission to check for updates is off")]
    NotPermitted,
    /// What cannot be written down is not done.
    #[error(transparent)]
    NotRecorded(#[from] NotWritten),
}

impl PrivacyCenter {
    /// Whether the administrator forbids updates; as last read.
    pub fn updates_forbidden(&self) -> bool {
        self.ledger.admin().forbids_updates()
    }

    /// Whether OKey may look for a new version by itself.
    pub fn may_check_by_itself(&self) -> bool {
        self.ledger.is_granted(PermissionKind::AutoUpdateCheck)
    }

    /// Asks for a permit. The policy of the administrator is read again; every connection is in
    /// the log, on the disk, before the permit exists. `files`: what a download needs, each
    /// one a connection of its own; not looked at for a check.
    ///
    /// # Errors
    ///
    /// [`ConnectionDenied`].
    pub fn allow_connection(
        &mut self,
        basis: ConnectionBasis,
        files: &[ProgramFile],
    ) -> Result<ConnectionPermit, ConnectionDenied> {
        self.refresh_policy();
        let aim = basis.aim();
        let refusal = if self.updates_forbidden() {
            Some((Refusal::ByAdministrator, ConnectionDenied::ByAdministrator))
        } else if basis == ConnectionBasis::Permission && !self.may_check_by_itself() {
            Some((Refusal::NotPermitted, ConnectionDenied::NotPermitted))
        } else {
            None
        };
        if let Some((why, denied)) = refusal {
            let _nothing_connects = self.log(LogEvent::ConnectionRefused(aim, why));
            return Err(denied);
        }
        let by = AllowedBy::from(&basis);
        let files = match aim {
            UpdateAim::Check => Vec::new(),
            UpdateAim::Download(_) => files.to_vec(),
        };
        if aim == UpdateAim::Check {
            self.log(LogEvent::ConnectionAllowed(aim, None, by))?;
        }
        for file in &files {
            self.log(LogEvent::ConnectionAllowed(aim, Some(*file), by))?;
        }
        Ok(ConnectionPermit::new(aim, files))
    }

    /// Writes down how each allowed connection ended.
    pub fn connection_ended(&mut self, receipt: ConnectionReceipt) {
        for (aim, file, report) in receipt.into_parts() {
            let ended = LogEvent::ConnectionEnded {
                aim,
                file,
                outcome: report.outcome,
                hosts: report.hosts,
                received: report.received,
            };
            // It has happened; that it was allowed is in the log already.
            let _allowed_is_logged = self.log(ended);
        }
    }

    /// Writes down what became of an update.
    pub fn update_news(&mut self, version: Option<Version>, news: UpdateNews) {
        let _user_is_told_anyway = self.log(LogEvent::Update(version, news));
    }
}
