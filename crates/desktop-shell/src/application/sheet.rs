//! Small windows as data: texts, check boxes and a row of buttons. The window of the first
//! start, the request for a permission and the privacy policy all look like this.

/// A part of a sheet, from top to bottom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SheetPart {
    /// Plain text.
    Text(String),
    /// A check box; its label carries the access key (`&`).
    Check {
        /// Label.
        label: String,
        /// State when the sheet opens.
        on: bool,
    },
    /// A long text to scroll through; it takes the room that is left.
    Reader(String),
}

/// A button of a sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SheetButton {
    /// Take over what is checked.
    Done,
    /// Do the one thing this window asks about: allow a permission, remove OKey. Never what
    /// Enter does outside of the button.
    Allow,
    /// Leave without allowing anything; also Esc and closing the window.
    Leave,
    /// Read the privacy policy.
    Policy,
    /// Do not offer this version again; do not keep this report.
    Skip,
}

/// A small window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetView {
    /// Window title.
    pub title: &'static str,
    /// Content.
    pub parts: Vec<SheetPart>,
    /// Buttons from left to right, with their labels.
    pub buttons: Vec<(SheetButton, &'static str)>,
    /// The first button downloads the new version this window tells about, and stands out.
    /// WHY never elsewhere: OKey does not push the user towards one answer to a question.
    pub offers_update: bool,
}
