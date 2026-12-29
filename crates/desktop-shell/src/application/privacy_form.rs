//! The page "Permissions & privacy" of the settings window as data.

use privacy_permissions::application::center::{PermissionStatus, StatusNote};
use privacy_permissions::domain::language::Language;
use privacy_permissions::domain::log::LogGroup;
use privacy_permissions::domain::permission::PermissionKind;
use privacy_permissions::domain::policy::ABSENT;

use super::settings_form::{Control, Field, FieldId, field};
use super::text::{TextKey, other_copy, other_copy_replaced, permission_state, text};
use crate::domain::language::UiLanguage;

/// What the page shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PrivacyForm {
    /// Permissions as they are on this computer.
    pub permissions: Vec<PermissionStatus>,
    /// Permissions the administrator decided about.
    pub locked: Vec<bool>,
    /// Lines of the activity log, newest first.
    pub log: Vec<String>,
    /// Group shown; `None`: all.
    pub group: Option<LogGroup>,
    /// Result of the last action.
    pub note: Option<&'static str>,
    /// The log is being saved to a file.
    pub exporting: bool,
}

/// Language of the texts that come from the privacy unit.
pub fn words(language: UiLanguage) -> Language {
    match language {
        UiLanguage::Vietnamese => Language::Vietnamese,
        UiLanguage::English => Language::English,
    }
}

/// The group at `index` of the filter; the outer `None`: no such entry.
pub fn group_at(index: usize) -> Option<Option<LogGroup>> {
    match index.checked_sub(1) {
        None => Some(None),
        Some(i) => LogGroup::ALL.get(i).map(|g| Some(*g)),
    }
}

/// State of a permission in words, with what the user should know about it. When the
/// administrator decided, nothing the user cannot do is suggested.
pub fn state_text(status: &PermissionStatus, locked: bool, language: UiLanguage) -> String {
    let t = |key| text(key, language).to_owned();
    let title = status.kind.descriptor().title.get(words(language));
    let state = permission_state(title, status.on, language);
    let mut lines = vec![state];
    if locked {
        lines.push(t(TextKey::StateByAdministrator));
    }
    lines.extend(match &status.note {
        Some(StatusNote::OtherCopy(path)) if locked => Some(other_copy(path, language)),
        Some(StatusNote::OtherCopy(path)) => Some(other_copy_replaced(path, language)),
        Some(StatusNote::SwitchedOffInWindows) => Some(t(TextKey::StateSwitchedOff)),
        Some(StatusNote::Unclear) => Some(t(TextKey::StateUnclear)),
        Some(StatusNote::MissingHere) if !locked => Some(t(TextKey::StateMissingHere)),
        Some(StatusNote::StillThere) if !locked => Some(t(TextKey::StateStillThere)),
        _ => None,
    });
    lines.join("\n")
}

/// Label of the one button of a permission. The same words have another access key for each
/// permission: both buttons are on the page.
fn action_label(status: &PermissionStatus) -> TextKey {
    if status.kind == PermissionKind::AutoUpdateCheck {
        return if status.on {
            TextKey::PermissionRevokeChecks
        } else {
            TextKey::PermissionGrantChecks
        };
    }
    match (status.on, &status.note) {
        (true, _) => TextKey::PermissionRevoke,
        (false, Some(StatusNote::StillThere)) => TextKey::PermissionRetry,
        (false, _) => TextKey::PermissionGrant,
    }
}

/// The fields of the page.
pub fn privacy_fields(form: &PrivacyForm, language: UiLanguage) -> Vec<Field> {
    let t = |key| text(key, language);
    let note = |id, text| field(id, Control::Note { text });
    let button = |id, key| field(id, Control::Button { label: t(key) });
    let mut out = Vec::new();
    out.extend(form.note.map(|n| note(FieldId::PrivacyNote, n.to_owned())));
    for (status, locked) in form.permissions.iter().zip(&form.locked) {
        out.push(note(
            FieldId::PermissionState(status.kind),
            state_text(status, *locked, language),
        ));
        out.push(
            button(FieldId::PermissionAction(status.kind), action_label(status))
                .enabled_if(!locked),
        );
    }
    out.push(
        button(FieldId::PermissionReview, TextKey::PermissionReview)
            .beside_previous()
            .enabled_if(form.locked.contains(&false)),
    );
    out.push(button(FieldId::PolicyOpen, TextKey::PolicyOpen).beside_previous());
    let absent = ABSENT.iter().map(|a| a.get(words(language)));
    let absent: Vec<_> = std::iter::once(t(TextKey::AbsentIntro).to_owned())
        .chain(absent.map(|a| format!("•  {a}")))
        .collect();
    out.push(note(FieldId::AbsentNote, absent.join("\n")));
    let groups = LogGroup::ALL.iter();
    out.extend([
        field(
            FieldId::LogGroup,
            Control::Choice {
                label: t(TextKey::LogShow),
                options: std::iter::once(t(TextKey::LogAll))
                    .chain(groups.map(|g| g.title().get(words(language))))
                    .map(str::to_owned)
                    .collect(),
                selected: LogGroup::ALL
                    .iter()
                    .position(|g| Some(*g) == form.group)
                    .map_or(0, |i| i + 1),
            },
        ),
        field(
            FieldId::ActivityLog,
            Control::List {
                label: t(TextKey::ActivityLog),
                items: form.log.clone(),
            },
        ),
        button(FieldId::LogExport, TextKey::LogExport).enabled_if(!form.exporting),
        button(FieldId::LogClear, TextKey::LogClear).beside_previous(),
        button(FieldId::RemoveOpen, TextKey::RemoveOpen),
    ]);
    out
}
