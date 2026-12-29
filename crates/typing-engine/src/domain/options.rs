//! Typing options — the `TypingOptions` value object and its parts.
//!
//! Validation (factory invariants) lives in the application layer.

/// Vietnamese or English typing mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum InputMode {
    /// Vietnamese transforms are active.
    #[default]
    Vietnamese,
    /// No Vietnamese transform; only macros when enabled for English mode.
    English,
}

/// Input method (kiểu gõ).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum InputMethod {
    /// Telex.
    #[default]
    Telex,
    /// VNI.
    Vni,
}

/// Tone placement style (kiểu đặt dấu).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum ToneStyle {
    /// Old style: `hòa`, `thúy`.
    #[default]
    Old,
    /// New style: `hoà`, `thuý`.
    New,
}

/// Output character set (bảng mã).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum OutputCharset {
    /// Precomposed Unicode (NFC).
    #[default]
    UnicodePrecomposed,
    /// TCVN3 (ABC), for fonts such as `.VnTime`.
    Tcvn3,
    /// VNI Windows, for fonts such as `VNI-Times`.
    VniWindows,
}

/// Every option of a typing session.
///
/// Defaults: Vietnamese mode, Telex, old tone style, spell check on, auto-restore on,
/// auto-capitalize off, macros off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TypingOptions {
    /// Vietnamese / English mode.
    pub mode: InputMode,
    /// Telex / VNI.
    pub input_method: InputMethod,
    /// Old / new tone placement.
    pub tone_style: ToneStyle,
    /// Only transform into valid Vietnamese syllables.
    pub spell_check: bool,
    /// Restore the raw keys of a non-Vietnamese word at the word boundary.
    pub auto_restore: bool,
    /// Capitalize the first letter of a sentence.
    pub auto_capitalize: bool,
    /// Expand macros at the word boundary.
    pub macros: bool,
    /// Also expand macros in English mode (requires `macros`).
    pub macros_in_english: bool,
    /// Output character set.
    pub output_charset: OutputCharset,
}

impl Default for TypingOptions {
    fn default() -> Self {
        Self {
            mode: InputMode::Vietnamese,
            input_method: InputMethod::Telex,
            tone_style: ToneStyle::Old,
            spell_check: true,
            auto_restore: true,
            auto_capitalize: false,
            macros: false,
            macros_in_english: false,
            output_charset: OutputCharset::UnicodePrecomposed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_capitalize_is_off_by_default() {
        let options = TypingOptions::default();
        assert!(!options.auto_capitalize);
        assert_eq!(options.mode, InputMode::Vietnamese);
        assert_eq!(options.output_charset, OutputCharset::UnicodePrecomposed);
    }
}
