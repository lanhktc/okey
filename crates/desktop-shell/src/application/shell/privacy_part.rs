//! `ShellApp`: permissions, the window of the first start, the activity log, the policy.
//! Decisions are made by the privacy centre; this part shows them and passes on what the user
//! did.

use privacy_permissions::application::center::{GrantError, PrivacyCenter, StatusNote};
use privacy_permissions::application::ports::NotWritten;
use privacy_permissions::domain::log::{LogEntry, LogGroup};
use privacy_permissions::domain::permission::{ConsentBasis, PermissionKind};
use privacy_permissions::domain::policy::{WELCOME, policy_text};

use super::{Effect, Question, ShellApp};
use crate::application::launching::OpenFailure;
use crate::application::privacy_form::{PrivacyForm, group_at, state_text, words};
use crate::application::settings_form::{FieldId, FieldInput, Page};
use crate::application::sheet::{SheetButton, SheetPart, SheetView};
use crate::application::text::{self, TextKey, text};

/// Entries shown in the window; the exported file has all of them.
const SHOWN_ENTRIES: usize = 500;

/// Why the window about permissions is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Consent {
    /// First start: the user has not answered yet.
    FirstRun,
    /// The user wants to go through the permissions again.
    Review,
    /// The user wants to allow this one.
    Request(PermissionKind),
}

/// Permissions and what is open about them.
pub(super) struct PrivacyPart {
    pub(super) center: PrivacyCenter,
    consent: Option<Consent>,
    policy_open: bool,
    group: Option<LogGroup>,
    /// Lines of the log, read when the page opens and after every action.
    log: Vec<String>,
    note: Option<TextKey>,
    exporting: bool,
}

impl PrivacyPart {
    pub(super) fn new(center: PrivacyCenter) -> Self {
        Self {
            center,
            consent: None,
            policy_open: false,
            group: None,
            log: Vec::new(),
            note: None,
            exporting: false,
        }
    }

    /// Permissions the user can decide about, in display order.
    fn open_kinds(&self) -> impl Iterator<Item = PermissionKind> {
        let all = PermissionKind::ALL.into_iter();
        all.filter(|k| !self.center.is_locked(*k))
    }
}

/// What to tell about a permission that was not given.
fn grant_problem(error: GrantError) -> TextKey {
    match error {
        GrantError::Locked(_) => TextKey::StateByAdministrator,
        GrantError::NotRecorded(_) => TextKey::GrantNotRecorded,
        GrantError::Refused => TextKey::GrantRefused,
    }
}

impl ShellApp {
    /// After start: tells about broken records; opens the window of the first start.
    pub(super) fn greet(&mut self) {
        if self.privacy.center.ledger_unusable() {
            self.notify(TextKey::LedgerUnusable);
        }
        // Running as administrator, nothing can be allowed: asked at the next ordinary start.
        // The same when the answer could not be stored: it would be asked at every start.
        if self.privacy.center.must_ask() && !self.parts.system.elevated && self.can_write() {
            self.privacy.consent = Some(Consent::FirstRun);
            self.effects.push(Effect::RaiseConsent(false));
        }
    }

    // ---- Page ----------------------------------------------------------------------------

    /// Opens the settings window on the page about permissions.
    pub(super) fn open_privacy_page(&mut self) {
        self.open_settings();
        if let Some(window) = &mut self.window {
            window.page = Page::Privacy;
        }
        self.privacy_page_shown();
        self.macro_page_shown();
    }

    fn on_privacy_page(&self) -> bool {
        let page = self.window.as_ref().map(|w| w.page);
        page == Some(Page::Privacy)
    }

    /// Another page is shown: old messages go, the log is read again.
    pub(super) fn privacy_page_shown(&mut self) {
        self.privacy.note = None;
        if self.on_privacy_page() {
            self.privacy.center.refresh_policy();
            self.plan_check();
        }
        self.read_log();
    }

    pub(super) fn read_log(&mut self) {
        if !self.on_privacy_page() {
            self.privacy.log = Vec::new();
            return;
        }
        let language = self.language();
        let page = self
            .privacy
            .center
            .log_page(self.privacy.group, SHOWN_ENTRIES);
        let line = |e: &LogEntry| {
            let what = e.event.describe(words(language));
            format!("{}   {what}", e.at.short())
        };
        let mut lines: Vec<_> = page.entries.iter().map(line).collect();
        if page.more > 0 {
            lines.push(text::log_more(page.more, language));
        }
        if page.unreadable > 0 {
            lines.push(text::log_unreadable(page.unreadable, language));
        }
        self.privacy.log = lines;
    }

    /// Content of the page; empty for the others, which do not need to look at Windows.
    pub(super) fn privacy_form(&self, page: Page) -> PrivacyForm {
        if page != Page::Privacy {
            return PrivacyForm::default();
        }
        let part = &self.privacy;
        let permissions = part.center.status();
        PrivacyForm {
            locked: permissions
                .iter()
                .map(|p| part.center.is_locked(p.kind))
                .collect(),
            permissions,
            log: part.log.clone(),
            group: part.group,
            note: part.note.map(|key| text(key, self.language())),
            exporting: part.exporting,
        }
    }

    /// Shows the result of an action: on the page when it is open, else as a notification.
    pub(super) fn tell(&mut self, news: Option<TextKey>) {
        self.read_log();
        // The permission to check for updates may be another one now.
        self.plan_check();
        self.privacy.note = None;
        if self.on_privacy_page() {
            self.privacy.note = news;
        } else if let Some(key) = news {
            self.notify(key);
        }
    }

    /// The user used a field of the page; `false` when it is not one of them.
    pub(super) fn privacy_field_used(&mut self, id: FieldId, input: &FieldInput) -> bool {
        match (id, input) {
            (FieldId::PermissionAction(kind), FieldInput::Pressed { .. }) => {
                self.permission_pressed(kind);
            }
            (FieldId::PermissionReview, FieldInput::Pressed { .. }) => {
                self.open_consent(Consent::Review);
            }
            (FieldId::PolicyOpen, FieldInput::Pressed { .. }) => self.open_policy(),
            (FieldId::LogGroup, FieldInput::Selected(index)) => {
                if let Some(group) = group_at(*index) {
                    self.privacy.group = group;
                    self.read_log();
                }
            }
            (FieldId::RemoveOpen, FieldInput::Pressed { .. }) => self.open_removal(),
            (FieldId::LogExport, FieldInput::Pressed { .. }) => self.export_log(),
            (FieldId::LogClear, FieldInput::Pressed { .. }) => {
                let question = text(TextKey::LogClearQuestion, self.language());
                self.ask(Question::ClearLog, question.to_owned());
            }
            _ => return false,
        }
        true
    }

    /// The button of a permission: what it does follows from the state, as its label does.
    pub(super) fn permission_pressed(&mut self, kind: PermissionKind) {
        let status = self.privacy.center.status();
        let Some(status) = status.into_iter().find(|s| s.kind == kind) else {
            return;
        };
        if status.on {
            self.take_back(kind);
        } else if status.note == Some(StatusNote::StillThere) {
            self.privacy.center.retry_undo(kind);
            self.tell(None);
        } else {
            self.open_consent(Consent::Request(kind));
        }
    }

    fn take_back(&mut self, kind: PermissionKind) {
        let stored = self.privacy.center.revoke(kind);
        self.tell(stored.err().map(|NotWritten| TextKey::AnswerNotStored));
    }

    // ---- Window about permissions ----------------------------------------------------------

    fn open_consent(&mut self, consent: Consent) {
        if self.parts.system.elevated {
            self.tell(Some(TextKey::GrantElevated));
            return;
        }
        // The window of the first start stays until it is answered.
        if self.privacy.consent != Some(Consent::FirstRun) {
            self.close_requests();
            let asked: Vec<_> = match consent {
                Consent::Request(kind) => vec![kind],
                Consent::FirstRun | Consent::Review => self.privacy.open_kinds().collect(),
            };
            for kind in asked {
                self.privacy.center.open_request(kind);
            }
            self.privacy.consent = Some(consent);
            self.tell(None);
        }
        self.effects.push(Effect::RaiseConsent(true));
    }

    /// Requests that are open end without an answer; nothing changes.
    pub(super) fn close_requests(&mut self) {
        let kinds: Vec<_> = match self.privacy.consent.take() {
            Some(Consent::Request(kind)) => vec![kind],
            Some(Consent::Review) => self.privacy.open_kinds().collect(),
            Some(Consent::FirstRun) | None => Vec::new(),
        };
        for kind in kinds {
            self.privacy.center.cancel_request(kind);
        }
    }

    /// The window about permissions, `None` when closed. In the window of the first start
    /// nothing is checked: allowing is something the user does.
    pub fn consent_view(&self) -> Option<SheetView> {
        let consent = self.privacy.consent?;
        let language = self.language();
        let t = |key| text(key, language);
        let statuses = self.privacy.center.status();
        let details = |kind: PermissionKind| {
            let mut words = text::permission_details(&kind.descriptor(), language);
            let status = statuses.iter().find(|s| s.kind == kind);
            if let Some(StatusNote::OtherCopy(path)) = status.and_then(|s| s.note.as_ref()) {
                words = format!("{words}\n{}", text::other_copy_replaced(path, language));
            }
            SheetPart::Text(words)
        };
        let title_of = |kind: PermissionKind| kind.descriptor().title.get(words(language));
        if let Consent::Request(kind) = consent {
            return Some(SheetView {
                offers_update: false,
                title: t(TextKey::RequestTitle),
                parts: vec![SheetPart::Text(title_of(kind).to_owned()), details(kind)],
                buttons: vec![
                    (SheetButton::Allow, t(TextKey::SheetAllow)),
                    (SheetButton::Leave, t(TextKey::SheetCancel)),
                    (SheetButton::Policy, t(TextKey::PolicyOpen)),
                ],
            });
        }
        let first = consent == Consent::FirstRun;
        let paragraphs = WELCOME.iter().map(|p| p.get(words(language)).to_owned());
        let mut parts: Vec<_> = paragraphs.map(SheetPart::Text).collect();
        for status in &statuses {
            if self.privacy.center.is_locked(status.kind) {
                parts.push(SheetPart::Text(state_text(status, true, language)));
            } else {
                parts.push(SheetPart::Check {
                    label: format!("&{}", title_of(status.kind)),
                    on: status.on && !first,
                });
                parts.push(details(status.kind));
            }
        }
        let (title, leave) = if first {
            (TextKey::WelcomeTitle, TextKey::SheetSkip)
        } else {
            (TextKey::ReviewTitle, TextKey::SheetCancel)
        };
        Some(SheetView {
            offers_update: false,
            title: t(title),
            parts,
            buttons: vec![
                (SheetButton::Done, t(TextKey::SheetDone)),
                (SheetButton::Leave, t(leave)),
                (SheetButton::Policy, t(TextKey::PolicyOpen)),
            ],
        })
    }

    /// The user pressed a button of the window about permissions; `checks`: its check boxes
    /// from top to bottom.
    pub fn consent_used(&mut self, button: SheetButton, checks: &[bool]) {
        let Some(consent) = self.privacy.consent else {
            return;
        };
        match (button, consent) {
            (SheetButton::Policy, _) => self.open_policy(),
            (SheetButton::Leave, Consent::FirstRun) => self.finish_first_run(&[]),
            (SheetButton::Leave, _) => {
                self.close_requests();
                self.tell(None);
            }
            (SheetButton::Allow, Consent::Request(kind)) => {
                self.privacy.consent = None;
                let granted = self
                    .privacy
                    .center
                    .grant(kind, ConsentBasis::PermissionsPage);
                self.tell(granted.err().map(grant_problem));
            }
            (SheetButton::Done, Consent::FirstRun) => self.finish_first_run(checks),
            (SheetButton::Done, Consent::Review) => self.finish_review(checks),
            (SheetButton::Allow | SheetButton::Done | SheetButton::Skip, _) => {}
        }
    }

    fn finish_first_run(&mut self, checks: &[bool]) {
        self.privacy.consent = None;
        let kinds = self.privacy.open_kinds().zip(checks);
        let checked: Vec<_> = kinds.filter(|(_, on)| **on).map(|(kind, _)| kind).collect();
        let finished = self.privacy.center.finish_first_run(&checked);
        let problem = finished.err().map(|error| {
            if checked.is_empty() {
                TextKey::AnswerNotStored
            } else {
                grant_problem(error)
            }
        });
        self.tell(problem);
    }

    /// Makes the permissions what the check boxes say; what is so already is left alone.
    fn finish_review(&mut self, checks: &[bool]) {
        self.privacy.consent = None;
        let wanted: Vec<_> = self
            .privacy
            .open_kinds()
            .zip(checks.iter().copied())
            .collect();
        let mut problem = None;
        for (kind, on) in wanted {
            let status = self.privacy.center.status();
            let is_on = status.iter().any(|s| s.kind == kind && s.on);
            let news = match (is_on, on) {
                (false, true) => {
                    let basis = ConsentBasis::PermissionsPage;
                    let granted = self.privacy.center.grant(kind, basis);
                    granted.err().map(grant_problem)
                }
                (true, false) => {
                    let stored = self.privacy.center.revoke(kind);
                    stored.err().map(|NotWritten| TextKey::AnswerNotStored)
                }
                _ => {
                    self.privacy.center.cancel_request(kind);
                    None
                }
            };
            problem = problem.or(news);
        }
        self.tell(problem);
    }

    // ---- Policy ------------------------------------------------------------------------------

    fn open_policy(&mut self) {
        self.privacy.policy_open = true;
        self.effects.push(Effect::RaisePolicy);
    }

    /// The privacy policy, `None` when closed. It is part of the program: no network needed.
    pub fn policy_view(&self) -> Option<SheetView> {
        let language = self.language();
        self.privacy.policy_open.then(|| SheetView {
            offers_update: false,
            title: text(TextKey::PolicyTitle, language),
            parts: vec![SheetPart::Reader(policy_text(words(language)))],
            buttons: vec![(SheetButton::Leave, text(TextKey::Close, language))],
        })
    }

    /// The window with the policy was closed.
    pub fn policy_closed(&mut self) {
        self.privacy.policy_open = false;
    }

    // ---- Activity log --------------------------------------------------------------------------

    pub(super) fn clear_log(&mut self) {
        let cleared = self.privacy.center.clear_log();
        self.tell(cleared.err().map(|NotWritten| TextKey::LogNotCleared));
    }

    /// Hands the whole log, oldest first, to the host.
    fn export_log(&mut self) {
        if self.privacy.exporting {
            return;
        }
        if self.parts.system.elevated {
            self.tell(Some(TextKey::ExportElevated));
            return;
        }
        let language = self.language();
        let page = self.privacy.center.log_page(None, usize::MAX);
        let mut out = text::log_header(language).to_owned();
        for e in page.entries.iter().rev() {
            let what = e.event.describe(words(language));
            out.push_str(&format!("{}\t{}\t{what}\r\n", e.seq, e.at));
        }
        if page.unreadable > 0 {
            let line = text::log_unreadable(page.unreadable, language);
            out.push_str(&format!("{line}\r\n"));
        }
        self.privacy.exporting = true;
        self.effects.push(Effect::ExportLog(out));
    }

    /// Result of [`Effect::ExportLog`].
    pub fn log_exported(&mut self, result: Result<(), OpenFailure>) {
        self.privacy.exporting = false;
        match result {
            Ok(()) => self.tell(Some(TextKey::LogExported)),
            Err(OpenFailure::Cancelled) => {}
            Err(_) => self.tell(Some(TextKey::LogNotExported)),
        }
    }
}
