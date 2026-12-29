//! The page "Macros" of the settings window as data.

use std::fmt;

use typing_engine::TypingOptions;

use super::settings_form::{Control, Field, FieldId, Put, field};
use super::text::{TextKey, text};
use crate::domain::language::UiLanguage;

/// What the page shows. `Debug` hides the macros.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct MacroForm {
    /// Lines of the list.
    pub lines: Vec<String>,
    /// Text for the key box.
    pub key: Put,
    /// Text for the content box.
    pub content: Put,
    /// Result of the last action.
    pub note: Option<String>,
    /// An entry of the list was picked: it can be deleted.
    pub picked: bool,
    /// A dialog about a file is open, or the preview of an import.
    pub busy: bool,
}

impl fmt::Debug for MacroForm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MacroForm")
            .field("lines", &self.lines.len())
            .field("busy", &self.busy)
            .finish_non_exhaustive()
    }
}

/// The fields of the page.
pub fn macro_fields(form: &MacroForm, typing: &TypingOptions, language: UiLanguage) -> Vec<Field> {
    let t = |key| text(key, language);
    let check = |id, key, on| field(id, Control::Check { label: t(key), on });
    let button = |id, key| field(id, Control::Button { label: t(key) });
    let edit = |id, key, put: &Put| {
        let (label, put) = (t(key), put.clone());
        field(id, Control::Edit { label, put })
    };
    let mut out = Vec::new();
    out.extend(
        form.note
            .clone()
            .map(|text| field(FieldId::MacroNote, Control::Note { text })),
    );
    out.extend([
        check(FieldId::MacrosOn, TextKey::MacrosOn, typing.macros),
        check(
            FieldId::MacrosInEnglish,
            TextKey::MacrosInEnglish,
            typing.macros_in_english,
        )
        .enabled_if(typing.macros),
        edit(FieldId::MacroSearch, TextKey::MacroSearch, &Put::default()),
        field(
            FieldId::MacroList,
            Control::List {
                label: t(TextKey::MacroList),
                items: form.lines.clone(),
            },
        ),
        edit(FieldId::MacroKey, TextKey::MacroKey, &form.key),
        edit(FieldId::MacroContent, TextKey::MacroContent, &form.content),
        button(FieldId::MacroSave, TextKey::MacroSave),
        button(FieldId::MacroDelete, TextKey::MacroDelete)
            .beside_previous()
            .enabled_if(form.picked),
        button(FieldId::MacroImport, TextKey::MacroImport)
            .beside_previous()
            .enabled_if(!form.busy),
        button(FieldId::MacroExport, TextKey::MacroExport)
            .beside_previous()
            .enabled_if(!form.busy),
    ]);
    out
}
