//! `ShellApp`: removing OKey from this computer, and a data folder that cannot be written.

use privacy_permissions::application::center::StatusNote;
use privacy_permissions::domain::change::SystemChangeKind;

use super::{Effect, ShellApp};
use crate::application::removal_text::{self, DataLeft};
use crate::application::sheet::{SheetButton, SheetPart, SheetView};
use crate::application::text::{TextKey, text};

/// The window about removing OKey.
#[derive(Default)]
pub(super) struct Removal {
    /// What the last attempt left behind.
    left: Vec<String>,
}

/// What the user can do about a change that is still there.
fn left_text(kind: SystemChangeKind) -> TextKey {
    match kind {
        SystemChangeKind::StartupRegistration => TextKey::StartupEntry,
    }
}

impl ShellApp {
    /// Whether the data folder can be written; looked at once, and told once when it cannot.
    pub(super) fn can_write(&mut self) -> bool {
        if let Some(known) = self.writable {
            return known;
        }
        let writable = self.parts.data.is_writable();
        self.writable = Some(writable);
        if !writable {
            self.notify(TextKey::FolderNotWritable);
        }
        writable
    }

    /// The user wants to remove OKey: shows what that means; nothing happens yet.
    pub(super) fn open_removal(&mut self) {
        if self.parts.system.elevated {
            self.tell(Some(TextKey::RemoveElevated));
            return;
        }
        self.removal.get_or_insert_default();
        self.effects.push(Effect::RaiseRemoval);
    }

    /// The window about removing OKey, `None` when closed.
    pub fn removal_view(&self) -> Option<SheetView> {
        let removal = self.removal.as_ref()?;
        let language = self.language();
        let has_entry = self.privacy.center.status().iter().any(|s| {
            let there = [
                Some(StatusNote::SwitchedOffInWindows),
                Some(StatusNote::StillThere),
            ];
            s.on || there.contains(&s.note)
        });
        let mut parts = Vec::new();
        if !removal.left.is_empty() {
            parts.push(SheetPart::Text(removal_text::failed(
                &removal.left,
                language,
            )));
        }
        parts.push(SheetPart::Text(
            removal_text::steps(has_entry, language).to_owned(),
        ));
        if let Some(path) = self.other_entry() {
            parts.push(SheetPart::Text(removal_text::other_entry(&path, language)));
        }
        if let Some(dir) = &self.parts.system.data_dir {
            parts.push(SheetPart::Check {
                label: text(TextKey::RemoveData, language).to_owned(),
                on: false,
            });
            parts.push(SheetPart::Text(removal_text::data(dir, language)));
        }
        if let Some(dir) = &self.parts.system.program_dir {
            parts.push(SheetPart::Text(removal_text::folder(dir, language)));
        }
        Some(SheetView {
            offers_update: false,
            title: text(TextKey::RemoveTitle, language),
            parts,
            buttons: vec![
                (SheetButton::Allow, text(TextKey::RemoveStart, language)),
                (SheetButton::Leave, text(TextKey::SheetCancel, language)),
            ],
        })
    }

    /// Program of an entry Windows has under the name of OKey that this copy does not own.
    fn other_entry(&self) -> Option<String> {
        let statuses = self.privacy.center.status();
        statuses.into_iter().find_map(|s| match s.note {
            Some(StatusNote::OtherCopy(path)) => Some(path),
            _ => None,
        })
    }

    /// The user pressed a button of that window; `checks`: whether to delete the data.
    pub fn removal_used(&mut self, button: SheetButton, checks: &[bool]) {
        if button != SheetButton::Allow || self.removal.is_none() {
            self.removal = None;
            return;
        }
        // An open window about permissions could allow something again; closing it is written to
        // the log, so that comes first.
        self.close_requests();
        // What waits to be written belongs to the data, kept or deleted.
        self.save_everything();
        self.updates_removed();
        let language = self.language();
        let changes = self.privacy.center.take_everything_back();
        let mut left: Vec<_> = changes
            .into_iter()
            .map(|kind| text(left_text(kind), language).to_owned())
            .collect();
        let delete = checks.first() == Some(&true);
        let mut data = Some(DataLeft::Kept);
        // The data tells what is still in Windows: it goes last.
        if left.is_empty() && delete {
            let deleted = self.parts.data.delete_files();
            left = deleted.left;
            data = deleted.has_others.then_some(DataLeft::OnlyOthers);
        }
        if left.is_empty() {
            self.say_goodbye(data);
        } else {
            self.removal = Some(Removal { left });
            self.effects.push(Effect::RaiseRemoval);
        }
    }

    /// Everything is done: from here on nothing is written (every save looks at `removed`) and
    /// no window opens any more.
    fn say_goodbye(&mut self, data: Option<DataLeft>) {
        self.removal = None;
        self.widget = None;
        self.settings_closed();
        self.policy_closed();
        self.close_import();
        self.close_crash();
        self.removed = true;
        let other_entry = self.other_entry();
        let facts = &self.parts.system;
        let about = removal_text::Done {
            program: facts.program_dir.as_deref(),
            data: facts.data_dir.as_deref().zip(data),
            other_entry: other_entry.as_deref(),
        };
        let message = removal_text::done(about, self.language());
        self.effects.push(Effect::Goodbye(message));
    }
}
