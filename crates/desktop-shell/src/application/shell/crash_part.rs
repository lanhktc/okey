//! `ShellApp`: the report about a failure of the last run. The user sees all of it and saves it
//! to a file, or not; OKey sends it nowhere.

use privacy_permissions::domain::crash::CrashNote;

use super::{Effect, ShellApp};
use crate::application::launching::OpenFailure;
use crate::application::privacy_form::words;
use crate::application::sheet::{SheetButton, SheetPart, SheetView};
use crate::application::text::{TextKey, text};

/// The note that was found, and what is going on with it.
#[derive(Default)]
pub(super) struct CrashPart {
    /// The disk was looked at.
    looked: bool,
    /// Content of the note; `None`: nothing to ask about.
    note: Option<String>,
    build: Option<u32>,
    saving: bool,
    /// Why the last attempt to save did not work.
    problem: Option<TextKey>,
}

impl ShellApp {
    /// Start is over: asks about a failure of the last run, once. The window of the first start
    /// goes first; the note then waits for the next start.
    pub(super) fn look_for_crash(&mut self) {
        if self.crash.looked || self.removed || self.consent_view().is_some() {
            return;
        }
        self.crash.looked = true;
        let Some(note) = self.parts.crash.load() else {
            return;
        };
        if CrashNote::parse(&note).is_none() {
            self.parts.crash.delete();
            return;
        }
        self.crash.build = self.parts.crash.windows_build();
        self.crash.note = Some(note);
        self.effects.push(Effect::RaiseCrash(false));
    }

    /// The report as it is shown, and saved.
    fn crash_report(&self) -> Option<String> {
        let note = CrashNote::parse(self.crash.note.as_ref()?)?;
        Some(note.describe(self.crash.build, words(self.language())))
    }

    /// The window about the failure, `None` when closed.
    pub fn crash_view(&self) -> Option<SheetView> {
        let report = self.crash_report()?;
        let t = |key| text(key, self.language());
        let problem = self.crash.problem.map(t);
        // Running as administrator, OKey opens no file dialog; closing the window to start it
        // the normal way must not delete the note.
        let (intro, buttons) = if self.parts.system.elevated {
            let discard = (SheetButton::Skip, t(TextKey::CrashDiscard));
            let close = (SheetButton::Leave, t(TextKey::Close));
            (TextKey::CrashElevated, vec![discard, close])
        } else {
            let save = (SheetButton::Allow, t(TextKey::CrashSave));
            let discard = (SheetButton::Leave, t(TextKey::CrashDiscard));
            (TextKey::CrashIntro, vec![save, discard])
        };
        let texts = problem.into_iter().chain([t(intro)]);
        let mut parts: Vec<_> = texts.map(|p| SheetPart::Text(p.to_owned())).collect();
        parts.push(SheetPart::Reader(report));
        Some(SheetView {
            offers_update: false,
            title: t(TextKey::CrashTitle),
            parts,
            buttons,
        })
    }

    /// The user pressed a button of that window, or closed it.
    pub fn crash_used(&mut self, button: SheetButton) {
        let elevated = self.parts.system.elevated;
        match button {
            SheetButton::Allow if elevated || self.crash.saving => return,
            SheetButton::Allow => {}
            SheetButton::Leave if elevated => {
                self.close_crash();
                return;
            }
            _ => {
                self.forget_crash();
                return;
            }
        }
        if let Some(report) = self.crash_report() {
            self.crash.problem = None;
            self.crash.saving = true;
            self.effects.push(Effect::ExportCrash(report));
        }
    }

    /// Result of [`Effect::ExportCrash`].
    pub fn crash_saved(&mut self, result: Result<(), OpenFailure>) {
        self.crash.saving = false;
        // Discarded meanwhile.
        if self.crash.note.is_none() {
            return;
        }
        match result {
            Ok(()) => {
                self.forget_crash();
                self.notify(TextKey::CrashSaved);
            }
            Err(OpenFailure::Cancelled) => {}
            Err(_) => {
                self.crash.problem = Some(TextKey::CrashNotSaved);
                self.effects.push(Effect::RaiseCrash(true));
            }
        }
    }

    fn forget_crash(&mut self) {
        if self.crash.note.take().is_some() {
            self.parts.crash.delete();
        }
    }

    /// The window goes, the note stays as it is.
    pub(super) fn close_crash(&mut self) {
        self.crash.note = None;
    }
}
