//! Fields of the settings window as standard controls: creation and values.

use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
use windows_sys::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, BS_AUTORADIOBUTTON, BS_PUSHBUTTON, BS_PUSHLIKE,
    CB_ADDSTRING, CB_RESETCONTENT, CB_SETCURSEL, CBS_DROPDOWNLIST, ES_AUTOHSCROLL, ES_READONLY,
    LB_ADDSTRING, LB_GETCURSEL, LB_RESETCONTENT, LB_SETCURSEL, LBS_NOINTEGRALHEIGHT, LBS_NOTIFY,
    WM_SETREDRAW, WS_GROUP, WS_TABSTOP, WS_VSCROLL,
};

use super::controls::{create, enable, send, send_text, set_text};
use super::group_box::create_group;
use super::theme::{ButtonLook, Look, TextLook, Theme, icon};
use crate::application::settings_form::{Control, Field, FieldId, style_at};

/// The controls of one field.
pub(super) struct FieldControl {
    /// Around the values when all of them are visible, for screen readers.
    pub(super) group: Option<HWND>,
    pub(super) label: Option<HWND>,
    /// The control itself; the first value when all of them are visible.
    pub(super) main: HWND,
    /// The other values.
    pub(super) rest: Vec<HWND>,
}

impl FieldControl {
    /// Every value of a choice that shows them all, or just the control.
    pub(super) fn values(&self) -> impl Iterator<Item = HWND> {
        std::iter::once(self.main).chain(self.rest.iter().copied())
    }

    /// Everything of the field that can be seen.
    pub(super) fn all(&self) -> impl Iterator<Item = HWND> {
        self.label.into_iter().chain(self.values())
    }

    /// Where Tab stops: on the value in effect.
    pub(super) fn stop(&self) -> HWND {
        let is_on = |w: &HWND| u32::try_from(send(*w, BM_GETCHECK, 0, 0)) == Ok(BST_CHECKED);
        let chosen = (!self.rest.is_empty()).then(|| self.values().find(is_on));
        chosen.flatten().unwrap_or(self.main)
    }
}

/// Most values that are shown side by side; their identifiers follow each other.
pub(super) const MAX_VALUES: usize = 10;

/// Identifiers of the controls of a field.
#[derive(Clone, Copy)]
pub(super) struct FieldIds {
    /// The control.
    pub(super) main: usize,
    /// The first of the values, when all of them are visible.
    pub(super) values: usize,
}

/// Picture on a button; the text says the same.
fn button_icon(id: FieldId) -> Option<char> {
    match id {
        FieldId::NoCapitalizeAdd | FieldId::GameExceptionAdd => Some(icon::ADD),
        FieldId::NoCapitalizeRemove
        | FieldId::GameExceptionRemove
        | FieldId::ForgetApp
        | FieldId::ForgetAllApps
        | FieldId::MacroDelete
        | FieldId::LogClear => Some(icon::DELETE),
        FieldId::MacroSave => Some(icon::SAVE),
        FieldId::MacroImport => Some(icon::IMPORT),
        FieldId::MacroExport | FieldId::LogExport => Some(icon::EXPORT),
        FieldId::PolicyOpen => Some(icon::PRIVACY),
        FieldId::UpdateDaily => Some(icon::DAILY),
        _ => None,
    }
}

/// Look of the button of a field.
pub(super) fn button_look(id: FieldId) -> ButtonLook {
    match id {
        FieldId::UpdateCheck => ButtonLook::Main(icon::UPDATE),
        _ => ButtonLook::Action(button_icon(id)),
    }
}

/// Look of the value number `index` of a choice that shows them all.
fn value_look(id: FieldId, index: usize) -> ButtonLook {
    match style_at(index) {
        Some(style) if id == FieldId::UiStyle => ButtonLook::Preview(style),
        _ => ButtonLook::Choice,
    }
}

/// Creates the values of a choice side by side. The arrow keys move between them, so the
/// group has to end where the next field starts (see `starts_group`).
#[allow(clippy::cast_sign_loss, reason = "style bits")]
fn create_values(
    window: HWND,
    (id, options): (FieldId, &[String]),
    first_id: usize,
    theme: &Theme,
) -> Vec<HWND> {
    let options = options.iter().take(MAX_VALUES);
    options
        .enumerate()
        .map(|(i, option)| {
            let group = if i == 0 { WS_GROUP } else { 0 };
            let style = WS_TABSTOP | (BS_AUTORADIOBUTTON | BS_PUSHLIKE) as u32 | group;
            let value = create(window, "BUTTON", option, style, first_id + i);
            theme.dress(value, Look::Button(value_look(id, i)));
            value
        })
        .collect()
}

/// Creates the standard controls of one field. `starts_group`: the arrow keys do not move here
/// from the field before.
#[allow(clippy::cast_sign_loss, reason = "style bits")]
pub(super) fn create_field(
    window: HWND,
    field: &Field,
    ids: FieldIds,
    theme: &Theme,
    starts_group: bool,
) -> FieldControl {
    let id = ids.main;
    let group = if starts_group { WS_GROUP } else { 0 };
    let label = |text: &str| {
        let label = create(window, "STATIC", text, group, 0);
        theme.dress(label, Look::Text(TextLook::Quiet));
        Some(label)
    };
    let mut rest = Vec::new();
    let mut group_box = None;
    let (label, main) = match &field.control {
        Control::Choice {
            label: l, options, ..
        } if field.shows_all_options() => {
            group_box = Some(create_group(window, l));
            let label = label(l);
            let mut values =
                create_values(window, (field.id, options), ids.values, theme).into_iter();
            // Without values there is nothing to choose, and nothing to see.
            let first = values.next().unwrap_or(null_mut());
            rest = values.collect();
            (label, first)
        }
        Control::Choice { label: l, .. } => (
            label(l),
            create(
                window,
                "COMBOBOX",
                "",
                WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32,
                id,
            ),
        ),
        Control::Check { label: l, .. } => (
            None,
            create(
                window,
                "BUTTON",
                l,
                WS_TABSTOP | BS_AUTOCHECKBOX as u32 | group,
                id,
            ),
        ),
        Control::List { label: l, .. } => (
            label(l),
            create(
                window,
                "LISTBOX",
                "",
                WS_TABSTOP | WS_VSCROLL | (LBS_NOTIFY | LBS_NOINTEGRALHEIGHT) as u32,
                id,
            ),
        ),
        Control::Button { label: l } => (
            None,
            create(
                window,
                "BUTTON",
                l,
                WS_TABSTOP | BS_PUSHBUTTON as u32 | group,
                id,
            ),
        ),
        Control::Edit { label: l, .. } => (
            label(l),
            create(window, "EDIT", "", WS_TABSTOP | ES_AUTOHSCROLL as u32, id),
        ),
        Control::ReadOnly { label: l, .. } => (
            label(l),
            create(
                window,
                "EDIT",
                "",
                WS_TABSTOP | (ES_AUTOHSCROLL | ES_READONLY) as u32,
                id,
            ),
        ),
        // SS_NOPREFIX: a name with `&` is shown as it is.
        Control::Note { .. } => (None, create(window, "STATIC", "", 0x0080 | group, id)),
    };
    let look = match &field.control {
        Control::Check { .. } => Some(Look::Button(ButtonLook::Check)),
        Control::Button { .. } => Some(Look::Button(button_look(field.id))),
        Control::Note { .. } if field.id == FieldId::TypingOptions => {
            Some(Look::Text(TextLook::Quiet))
        }
        _ => None,
    };
    if let Some(look) = look {
        theme.dress(main, look);
    }
    let control = FieldControl {
        group: group_box,
        label,
        main,
        rest,
    };
    fill(&control, field);
    if let Control::Edit { put, .. } = &field.control {
        set_text(main, &put.text);
    }
    control
}

/// Index of the selected entry of a list or combo box.
pub(super) fn selected(window: HWND, message: u32) -> Option<usize> {
    usize::try_from(send(window, message, 0, 0)).ok()
}

/// Replaces the entries of a list box; `None`: no entry is selected.
pub(super) fn fill_list<S: AsRef<str>>(window: HWND, items: &[S], selected: Option<usize>) {
    // Drawn once, at the end.
    send(window, WM_SETREDRAW, 0, 0);
    send(window, LB_RESETCONTENT, 0, 0);
    for item in items {
        send_text(window, LB_ADDSTRING, item.as_ref());
    }
    // -1 is "none" for Windows.
    send(window, LB_SETCURSEL, selected.unwrap_or(usize::MAX), 0);
    send(window, WM_SETREDRAW, 1, 0);
    // SAFETY: plain values; the whole control is drawn again.
    unsafe { InvalidateRect(window, null(), 1) };
}

/// Whether a new text was put into a box between two states of a field.
pub(super) fn is_put(old: &Field, new: &Field) -> bool {
    match (&old.control, &new.control) {
        (Control::Edit { put: old, .. }, Control::Edit { put: new, .. }) => old.time != new.time,
        _ => false,
    }
}

/// Puts the values of `field` into its control.
pub(super) fn fill(control: &FieldControl, field: &Field) {
    let window = control.main;
    match &field.control {
        Control::Choice { selected, .. } if field.shows_all_options() => {
            for (i, value) in control.values().enumerate() {
                let state = if i == *selected {
                    BST_CHECKED
                } else {
                    BST_UNCHECKED
                };
                send(value, BM_SETCHECK, state as usize, 0);
            }
        }
        Control::Choice {
            options, selected, ..
        } => {
            send(window, CB_RESETCONTENT, 0, 0);
            for option in options {
                send_text(window, CB_ADDSTRING, option);
            }
            send(window, CB_SETCURSEL, *selected, 0);
        }
        Control::Check { on, .. } => {
            let state = if *on { BST_CHECKED } else { BST_UNCHECKED };
            send(window, BM_SETCHECK, state as usize, 0);
        }
        Control::List { items, .. } => {
            // Keep a selection near the previous one, so several can be deleted in a row.
            let previous = selected(window, LB_GETCURSEL).unwrap_or(0);
            let near = previous.min(items.len().saturating_sub(1));
            // Picking an entry of a live list does something: only the user picks.
            fill_list(window, items, (!field.id.is_live()).then_some(near));
        }
        Control::ReadOnly { text, .. } | Control::Note { text } => set_text(window, text),
        // Only a new text is put in, see `put`.
        Control::Button { .. } | Control::Edit { .. } => {}
    }
    control.values().for_each(|w| enable(w, field.enabled));
}
