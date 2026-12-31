//! Where the fields of the settings window go: below each other, or beside the previous one.

use super::controls::{Area, place};
use super::fields::{FieldControl, button_look};
use super::theme::{ButtonLook, FieldLook, Inside, Theme};
use crate::application::settings_form::{Control, Field, FieldId};

// Lengths at 96 DPI.
const GAP: i32 = 8;
/// Between the values of a choice.
const BETWEEN_VALUES: i32 = 6;
const LINE: i32 = 24;
/// Name above the values of a choice.
const NAME: i32 = 18;
const BUTTON: i32 = 28;
/// A value that is a picture with its name.
const PREVIEW: (i32, i32) = (136, 90);
const LIST_HEIGHT: i32 = 54;
const LOG_HEIGHT: i32 = 84;
const MACROS_HEIGHT: i32 = 170;
const LABEL_WIDTH: i32 = 190;
const DROP_HEIGHT: i32 = 260;

/// Where the next field goes.
pub(super) struct Row {
    pub(super) left: i32,
    pub(super) right: i32,
    pub(super) x: i32,
    pub(super) top: i32,
    pub(super) next: i32,
    /// The line starts with something lower than a button: buttons beside it start higher.
    pub(super) raise: i32,
}

/// Places the controls of one field and moves `row` on.
pub(super) fn place_field(theme: &Theme, control: &FieldControl, field: &Field, row: &mut Row) {
    let s = |length| theme.font.scale(length);
    let line = s(LINE);
    if field.inline {
        row.x += s(GAP);
    } else {
        row.top = row.next;
        row.x = row.left;
        let is_button = matches!(field.control, Control::Button { .. });
        row.raise = if is_button { 0 } else { s(BUTTON - LINE) / 2 };
    }
    let width = row.right - row.x;
    let at = |x, y, width, height| Area {
        x,
        y,
        width,
        height,
    };
    let text = |label: &str| theme.text_width(label);
    // Labels sit on the text line of the control beside them.
    let text_top = row.top + s(4);
    let used = match &field.control {
        Control::Choice { label, options, .. } if field.shows_all_options() => {
            let (mut x, mut end) = (row.x, row.x);
            let is_preview = field.id == FieldId::UiStyle;
            let height = s(if is_preview { PREVIEW.1 } else { BUTTON });
            for (value, option) in control.values().zip(options) {
                let needed = theme.width(option, ButtonLook::Choice);
                let width = if is_preview {
                    needed.max(s(PREVIEW.0))
                } else {
                    needed
                };
                theme.place_button(value, at(x, row.top + s(NAME), width, height));
                end = x + width;
                x = end + s(BETWEEN_VALUES);
            }
            if let Some(l) = control.label {
                place(l, at(row.x, row.top, text(label) + s(6), s(NAME - 1)));
            }
            if let Some(group) = control.group {
                let area = at(row.x, row.top, end - row.x, s(NAME) + height);
                theme.place_button(group, area);
            }
            (end - row.x, s(NAME) + height)
        }
        Control::Choice { label, .. } => {
            let label_width = if field.inline {
                text(label) + s(6)
            } else {
                text(label).max(s(LABEL_WIDTH)) + s(6)
            };
            let box_width = if field.inline {
                s(80)
            } else {
                (width - label_width).min(s(230))
            };
            if let Some(l) = control.label {
                place(l, at(row.x, text_top, label_width, line));
            }
            // The height of a combo box includes its open list.
            place(
                control.main,
                at(row.x + label_width, row.top, box_width, s(DROP_HEIGHT)),
            );
            (label_width + box_width, line)
        }
        Control::Check { label, .. } => {
            let needed = theme.width(label, ButtonLook::Check);
            place(control.main, at(row.x, row.top, needed.min(width), line));
            (needed, line)
        }
        Control::Button { label } => {
            let look = button_look(field.id);
            let needed = theme.width(label, look);
            let area = at(row.x, row.top - row.raise, needed, s(BUTTON));
            theme.place_button(control.main, area);
            (needed, s(BUTTON) - row.raise)
        }
        Control::Edit { label, .. } => {
            let label_width = text(label) + s(6);
            let is_wide = matches!(field.id, FieldId::MacroSearch | FieldId::MacroContent);
            let box_width = if is_wide { width - label_width } else { s(120) };
            if let Some(l) = control.label {
                place(l, at(row.x, text_top, label_width, line));
            }
            theme.place_field(
                control.main,
                at(row.x + label_width, row.top, box_width, line),
                FieldLook::Input,
                Inside::Line,
            );
            (label_width + box_width, line)
        }
        Control::List { .. } | Control::ReadOnly { .. } => {
            let height = match &field.control {
                Control::List { .. } if field.id == FieldId::ActivityLog => s(LOG_HEIGHT),
                Control::List { .. } if field.id == FieldId::MacroList => s(MACROS_HEIGHT),
                Control::List { .. } => s(LIST_HEIGHT),
                _ => line,
            };
            if let Some(l) = control.label {
                place(l, at(row.x, row.top, width, line - s(4)));
            }
            let (look, inside) = match &field.control {
                Control::List { .. } => (FieldLook::Card, Inside::List),
                _ => (FieldLook::ReadOnly, Inside::Line),
            };
            let area = at(row.x, row.top + line - s(4), width, height);
            theme.place_field(control.main, area, look, inside);
            (width, line - s(4) + height)
        }
        Control::Note { text } => {
            let height = theme.wrapped_height(text, width);
            place(control.main, at(row.x, row.top, width, height));
            (width, height)
        }
    };
    row.x += used.0;
    row.next = row.next.max(row.top + used.1 + s(GAP) - s(2));
}
