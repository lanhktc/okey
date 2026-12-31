//! `ShellApp`: macros and the list of applications without automatic capitals.

use super::{Effect, FileState, Question, ShellApp};
use crate::application::errors::SaveError;
use crate::application::launching::OpenFailure;
use crate::application::macro_form::MacroForm;
use crate::application::ports::LoadNotice;
use crate::application::settings_form::{FieldId, FieldInput, Page, Put};
use crate::application::sheet::{SheetButton, SheetPart, SheetView};
use crate::application::text::{self, TextKey, text};
use crate::domain::macro_catalog::{
    Duplicates, ImportPlan, MacroCatalog, MacroEntry, MacroProblem,
};
use crate::domain::macro_file::{MacroFile, write_macro_file};
use crate::domain::settings::{SettingChange, app_from_text};

/// Macros shown in the list; the rest is found with the search box.
const SHOWN_MACROS: usize = 500;

/// A file that was read, waiting for the answer of the user (MacroImportSession).
struct Import {
    file: MacroFile,
    /// What the file would bring to the macros there are now.
    plan: ImportPlan,
}

/// Macros and what is being done with them. Texts stay here only while the page is open.
#[derive(Default)]
pub(super) struct MacroPart {
    pub(super) file: FileState,
    /// Read from the disk: the first time the macros are needed.
    loaded: bool,
    catalog: MacroCatalog,
    search: String,
    /// Texts put into the boxes, and what is in them now.
    key: Put,
    content: Put,
    typed_key: String,
    typed_content: String,
    /// Macros in the list, in its order.
    shown: Vec<MacroEntry>,
    more: usize,
    /// The entry the user picked in the list; the boxes were filled from it.
    picked: Option<MacroEntry>,
    note: Option<String>,
    /// Waits for the answer to a question.
    pending: Option<MacroEntry>,
    import: Option<Import>,
    busy: bool,
}

impl MacroPart {
    /// Fills the boxes.
    fn put(&mut self, key: &str, content: &str) {
        for (slot, text) in [(&mut self.key, key), (&mut self.content, content)] {
            slot.time = slot.time.wrapping_add(1);
            slot.text = text.to_owned();
        }
        self.typed_key = key.to_owned();
        self.typed_content = content.to_owned();
    }

    fn find(&mut self) {
        let mut found = self.catalog.search(&self.search);
        self.shown = found.by_ref().take(SHOWN_MACROS).cloned().collect();
        self.more = found.count();
        // Only what can be seen can be deleted.
        self.picked = self.picked.take().filter(|p| self.shown.contains(p));
    }

    /// Compares the open file with the macros there are now.
    fn plan_again(&mut self) {
        if let Some(import) = &mut self.import {
            import.plan = self.catalog.plan_import(import.file.entries.clone());
        }
        self.import.take_if(|i| i.plan.is_empty());
    }

    /// Nothing of the page stays in memory when it is left, except the macros themselves.
    fn leave(&mut self) {
        self.search = String::new();
        self.put("", "");
        self.shown = Vec::new();
        self.note = None;
        self.picked = None;
        self.pending = None;
    }
}

fn problem_text(problem: MacroProblem) -> TextKey {
    match problem {
        MacroProblem::NoKey => TextKey::MacroNoKey,
        MacroProblem::KeyNotTypable => TextKey::MacroKeyNotTypable,
        MacroProblem::KeyTooLong => TextKey::MacroKeyTooLong,
        MacroProblem::NoContent => TextKey::MacroNoContent,
        MacroProblem::SeveralLines => TextKey::MacroSeveralLines,
        MacroProblem::ContentTooLong => TextKey::MacroContentTooLong,
        MacroProblem::Full => TextKey::MacroFull,
    }
}

impl ShellApp {
    /// Reads the macros and hands them to the typing engine, once.
    ///
    /// WHY not at start: a long list takes longer than everything else at start together. Keys
    /// are received first; who does not use macros never pays for them.
    pub(super) fn load_macros(&mut self) {
        if std::mem::replace(&mut self.macros.loaded, true) {
            return;
        }
        let loaded = self.parts.macros.load();
        self.macros.catalog = loaded.value;
        self.send_macros();
        if let Some(notice) = loaded.notice {
            if matches!(notice, LoadNotice::NewerVersion | LoadNotice::Unreadable) {
                self.macros.file.error = Some(SaveError::ReadOnly);
            }
            let message = text::macro_load_notice(notice, self.language()).to_owned();
            self.effects.push(Effect::Notify(message));
        }
    }

    /// Start is over: looks whether anything can be stored, reads the macros when they are in
    /// use, and asks about a failure of the last run.
    pub fn started(&mut self) {
        self.can_write();
        if self.settings.input.typing.macros {
            self.load_macros();
        }
        self.look_for_crash();
    }

    /// Hands the macros over, once they have been read.
    pub(super) fn send_macros(&mut self) {
        if self.macros.loaded
            && let Some(input) = &mut self.input
        {
            let _stopped = input.replace_macros(self.macros.catalog.table());
        }
    }

    // ---- Page --------------------------------------------------------------------------------

    fn on_macro_page(&self) -> bool {
        let page = self.window.as_ref().map(|w| w.page);
        page == Some(Page::Macros)
    }

    /// Another page is shown, or the window was closed.
    pub(super) fn macro_page_shown(&mut self) {
        self.macros.leave();
        if self.on_macro_page() {
            self.load_macros();
            self.macros.find();
        }
    }

    /// Content of the page; empty for the others.
    pub(super) fn macro_form(&self, page: Page) -> MacroForm {
        if page != Page::Macros {
            return MacroForm::default();
        }
        let part = &self.macros;
        let mut lines: Vec<_> = part.shown.iter().map(text::macro_line).collect();
        if part.more > 0 {
            lines.push(text::macros_more(part.more, self.language()));
        }
        MacroForm {
            lines,
            key: part.key.clone(),
            content: part.content.clone(),
            note: part.note.clone(),
            picked: part.picked.is_some(),
            busy: part.busy || part.import.is_some(),
        }
    }

    /// Shows the result of an action: on the page when it is open, else as a notification.
    fn tell_about_macros(&mut self, message: String) {
        if self.on_macro_page() {
            self.macros.note = Some(message);
        } else {
            self.effects.push(Effect::Notify(message));
        }
    }

    /// Tells that a change was made; when it could not be written, the window says that
    /// instead.
    fn tell_macros_changed(&mut self, message: String) {
        if self.macros.file.error.is_some() {
            self.macros.note = None;
        } else {
            self.tell_about_macros(message);
        }
    }

    fn tell_macro_key(&mut self, key: TextKey) {
        let message = text(key, self.language()).to_owned();
        self.tell_about_macros(message);
    }

    /// The user used a field of the page, or of the list of applications without automatic
    /// capitals; `false` when it is neither.
    pub(super) fn macro_field_used(&mut self, id: FieldId, input: &FieldInput) -> bool {
        match (id, input) {
            (FieldId::AutoCapitalize, FieldInput::Toggled(on)) => {
                self.change(SettingChange::AutoCapitalize(*on));
            }
            (FieldId::NoCapitalizeAdd, FieldInput::Pressed { text, .. }) => {
                let app = app_from_text(text);
                self.name_checked(app.is_some());
                if let Some(app) = app {
                    self.change(SettingChange::AddNoCapitalize(app));
                }
            }
            (FieldId::NoCapitalizeRemove, FieldInput::Pressed { list_index, .. }) => {
                let app = list_index.and_then(|i| self.settings.input.no_capitalize.get(i));
                if let Some(app) = app.cloned() {
                    self.change(SettingChange::RemoveNoCapitalize(app));
                }
            }
            (FieldId::MacrosOn, FieldInput::Toggled(on)) => {
                self.load_macros();
                self.change(SettingChange::Macros(*on));
            }
            (FieldId::MacrosInEnglish, FieldInput::Toggled(on)) => {
                self.change(SettingChange::MacrosInEnglish(*on));
            }
            (FieldId::MacroSearch, FieldInput::Typed(text)) => {
                self.macros.search.clone_from(text);
                self.macros.find();
            }
            (FieldId::MacroKey, FieldInput::Typed(text)) => self.macros.typed_key.clone_from(text),
            (FieldId::MacroContent, FieldInput::Typed(text)) => {
                self.macros.typed_content.clone_from(text);
            }
            (FieldId::MacroList, FieldInput::Selected(index)) => {
                if let Some(entry) = self.macros.shown.get(*index).cloned() {
                    self.macros.note = None;
                    self.macros.put(entry.key(), entry.content());
                    self.macros.picked = Some(entry);
                }
            }
            (FieldId::MacroSave, FieldInput::Pressed { .. }) => self.save_macro(),
            (FieldId::MacroDelete, FieldInput::Pressed { .. }) => self.ask_to_delete(),
            (FieldId::MacroImport, FieldInput::Pressed { .. }) => {
                self.file_dialog(Effect::PickMacroFile);
            }
            (FieldId::MacroExport, FieldInput::Pressed { .. }) => {
                let text = write_macro_file(&self.macros.catalog);
                self.file_dialog(Effect::ExportMacros(text));
            }
            _ => return false,
        }
        true
    }

    // ---- Changes -----------------------------------------------------------------------------

    fn save_macro(&mut self) {
        let part = &self.macros;
        let entry = match MacroEntry::new(&part.typed_key, &part.typed_content) {
            Ok(entry) => entry,
            Err(problem) => return self.tell_macro_key(problem_text(problem)),
        };
        match part.catalog.find(&entry) {
            Some(old) if *old != entry => {
                let question = text::replace_macro(old, self.language());
                self.macros.pending = Some(entry);
                self.ask(Question::ReplaceMacro, question);
            }
            _ => self.take_macro(entry),
        }
    }

    fn take_macro(&mut self, entry: MacroEntry) {
        match self.macros.catalog.with(entry) {
            Ok(next) => {
                self.keep_macros(next, false);
                self.macros.put("", "");
                self.macros.picked = None;
                let news = if self.settings.input.typing.macros {
                    TextKey::MacroSaved
                } else {
                    TextKey::MacroSavedOff
                };
                self.tell_macros_changed(text(news, self.language()).to_owned());
            }
            Err(problem) => self.tell_macro_key(problem_text(problem)),
        }
    }

    fn ask_to_delete(&mut self) {
        if let Some(entry) = self.macros.picked.clone() {
            let question = text::delete_macro(&entry, self.language());
            self.macros.pending = Some(entry);
            self.ask(Question::DeleteMacro, question);
        }
    }

    /// The user answered yes.
    pub(super) fn macro_confirmed(&mut self, question: Question) {
        let Some(entry) = self.macros.pending.take() else {
            return;
        };
        if question == Question::DeleteMacro {
            let next = self.macros.catalog.without(&entry);
            self.keep_macros(next, true);
            self.macros.put("", "");
            let deleted = text(TextKey::MacroDeleted, self.language());
            self.tell_macros_changed(deleted.to_owned());
        } else {
            self.take_macro(entry);
        }
    }

    /// Stores the macros and uses them from the next word on. `forget`:
    /// the user deleted something, so no older version of the file may keep it.
    fn keep_macros(&mut self, next: MacroCatalog, forget: bool) {
        self.macros.catalog = next;
        self.macros.file.forget |= forget;
        self.save_macros();
        self.send_macros();
        self.macros.find();
        self.macros.plan_again();
    }

    fn save_macros(&mut self) {
        if self.removed {
            return;
        }
        let (store, catalog) = (&mut self.parts.macros, &self.macros.catalog);
        let result = if self.macros.file.forget {
            store.forget(catalog)
        } else {
            store.save(catalog)
        };
        let news = self.macros.file.attempted(result);
        self.tell_save_problem(news);
    }

    pub(super) fn save_pending_macros(&mut self) {
        if self.macros.file.pending {
            self.save_macros();
        }
    }

    // ---- Files -------------------------------------------------------------------------------

    /// Asks the host for a file dialog, one at a time.
    fn file_dialog(&mut self, effect: Effect) {
        if self.macros.busy {
            return;
        }
        if self.parts.system.elevated {
            return self.tell_macro_key(TextKey::ExportElevated);
        }
        self.macros.busy = true;
        self.macros.note = None;
        self.effects.push(effect);
    }

    /// Result of [`Effect::ExportMacros`].
    pub fn macros_exported(&mut self, result: Result<(), OpenFailure>) {
        self.macros.busy = false;
        match result {
            Ok(()) => self.tell_macro_key(TextKey::MacrosExported),
            Err(OpenFailure::Cancelled) => {}
            Err(_) => self.tell_macro_key(TextKey::MacrosNotExported),
        }
    }

    /// Result of [`Effect::PickMacroFile`]: what is in the file the user picked. Nothing is
    /// taken over before the user confirms the preview.
    pub fn macro_file_read(&mut self, result: Result<MacroFile, OpenFailure>) {
        self.macros.busy = false;
        if self.removed {
            return;
        }
        let file = match result {
            Ok(file) => file,
            Err(OpenFailure::Cancelled) => return,
            Err(_) => return self.tell_macro_key(TextKey::MacroFileUnreadable),
        };
        let plan = self.macros.catalog.plan_import(file.entries.clone());
        if plan.is_empty() {
            let left_out = file.skipped + plan.repeated;
            let is_full = plan.no_room > 0;
            let message = text::import_nothing(left_out, is_full, self.language());
            return self.tell_about_macros(message);
        }
        self.macros.import = Some(Import { file, plan });
        self.effects.push(Effect::RaiseImport);
    }

    /// Closes the preview of an import without adding anything.
    pub(super) fn close_import(&mut self) {
        self.macros.import = None;
    }

    /// The preview of an import, `None` when there is none.
    pub fn import_view(&self) -> Option<SheetView> {
        let Import { file, plan } = self.macros.import.as_ref()?;
        let language = self.language();
        let summary = text::import_summary(plan, file.skipped, file.too_many, language);
        let mut parts = vec![SheetPart::Text(summary)];
        if plan.same_key_count() > 0 {
            parts.push(SheetPart::Check {
                label: text::import_replace(plan.same_key_count(), language),
                on: false,
            });
        }
        Some(SheetView {
            offers_update: false,
            title: text(TextKey::ImportTitle, language),
            parts,
            buttons: vec![
                (SheetButton::Done, text(TextKey::ImportStart, language)),
                (SheetButton::Leave, text(TextKey::SheetCancel, language)),
            ],
        })
    }

    /// The user pressed a button of the preview; `checks`: its check boxes.
    pub fn import_used(&mut self, button: SheetButton, checks: &[bool]) {
        let Some(import) = self.macros.import.take() else {
            return;
        };
        if button != SheetButton::Done {
            return;
        }
        let replace = checks.first() == Some(&true);
        let duplicates = if replace {
            Duplicates::Replace
        } else {
            Duplicates::Keep
        };
        let plan = &import.plan;
        let replaced = if replace { plan.same_key_count() } else { 0 };
        let next = self.macros.catalog.import(plan, duplicates);
        self.keep_macros(next, false);
        let message = text::import_done(plan.new_count(), replaced, self.language());
        self.tell_macros_changed(message);
    }
}
