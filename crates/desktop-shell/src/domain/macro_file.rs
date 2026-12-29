//! Macro files the user picks: read line by line, a bad line never stops the rest. The file of OKey has a key, a tab and the content per line.

use super::macro_catalog::{MAX_MACROS, MacroCatalog, MacroEntry};

/// Most macros taken from a file; the rest could not be kept anyway.
const MAX_TAKEN: usize = 2 * MAX_MACROS;

/// Content of a macro file.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MacroFile {
    /// Macros that can be used.
    pub entries: Vec<MacroEntry>,
    /// Lines that are none.
    pub skipped: usize,
    /// Macros after the most that are taken.
    pub too_many: usize,
}

impl MacroFile {
    /// Takes in a line; `None` for one in another character set.
    fn read_line(&mut self, line: Option<&str>) {
        let line = line.map(|l| l.trim_end_matches('\r'));
        if line.is_some_and(|l| l.trim().is_empty()) {
            return;
        }
        let parts = line.and_then(|l| l.split_once('\t'));
        match parts.map(|(key, content)| MacroEntry::unchecked(key, content)) {
            Some(Ok(_)) if self.entries.len() >= MAX_TAKEN => self.too_many += 1,
            Some(Ok(entry)) => self.entries.push(entry),
            Some(Err(_)) | None => self.skipped += 1,
        }
    }

    fn read_units(&mut self, bytes: &[u8], of: fn([u8; 2]) -> u16) {
        let (pairs, _odd_byte) = bytes.as_chunks::<2>();
        for line in pairs.split(|p| of(*p) == u16::from(b'\n')) {
            let units = line.iter().map(|p| of(*p));
            let text: Option<String> = char::decode_utf16(units).map(Result::ok).collect();
            self.read_line(text.as_deref());
        }
    }
}

/// Reads a macro file: UTF-8, or UTF-16 with its mark. Works through the file once, whatever
/// is in it.
pub fn read_macro_file(bytes: &[u8]) -> MacroFile {
    let mut file = MacroFile::default();
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        file.read_units(rest, u16::from_le_bytes);
    } else if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        file.read_units(rest, u16::from_be_bytes);
    } else {
        let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
        for line in bytes.split(|b| *b == b'\n') {
            file.read_line(std::str::from_utf8(line).ok());
        }
    }
    let before = file.entries.len();
    file.entries = MacroEntry::only_valid(std::mem::take(&mut file.entries));
    file.skipped += before - file.entries.len();
    file
}

/// Text of the file OKey writes; [`read_macro_file`] reads it back.
pub fn write_macro_file(catalog: &MacroCatalog) -> String {
    let entries = catalog.entries().iter();
    entries
        .map(|e| format!("{}\t{}\r\n", e.key(), e.content()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf_16_files_are_read_in_both_byte_orders() {
        let text = "vn\tViệt Nam\r\nxx";
        let units = || text.encode_utf16();
        let little: Vec<u8> = units().flat_map(u16::to_le_bytes).collect();
        let big: Vec<u8> = units().flat_map(u16::to_be_bytes).collect();
        for bytes in [
            [&[0xFF, 0xFE], &little[..]].concat(),
            [&[0xFE, 0xFF], &big[..]].concat(),
        ] {
            let file = read_macro_file(&bytes);
            assert_eq!(file.entries, [MacroEntry::new("vn", "Việt Nam").unwrap()]);
            assert_eq!(file.skipped, 1);
        }
    }

    #[test]
    fn a_file_of_nothing_but_short_lines_is_read_quickly_and_not_kept_whole() {
        let lines = "a\tb\n".repeat(200_000);
        let file = read_macro_file(lines.as_bytes());
        assert_eq!((file.entries.len(), file.too_many), (MAX_TAKEN, 180_000));
        assert_eq!(
            read_macro_file(&vec![b'\n'; 1_000_000]),
            MacroFile::default()
        );
    }
}
