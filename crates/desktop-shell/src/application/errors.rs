//! Errors of the application layer. None carries typed characters or file contents.

/// Settings could not be written. They stay in effect for this run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SaveError {
    /// The file on disk must not be overwritten (written by a newer OKey, or unreadable).
    #[error("the settings file is kept as it is: read-only mode")]
    ReadOnly,
    /// The folder cannot be written, the disk is full…
    #[error("the settings file could not be written")]
    Io,
}
