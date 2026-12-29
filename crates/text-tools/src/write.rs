//! `CharsetWriter`: precomposed Unicode → the character set asked for.

use typing_engine::OutputCharset;

use crate::convert::Converted;

/// `text` in `charset`. What the set does not have stays and is counted.
pub(crate) fn write(text: String, charset: OutputCharset) -> Converted {
    if charset == OutputCharset::UnicodePrecomposed {
        return Converted { text, kept: 0 };
    }
    let mut out = String::with_capacity(text.len());
    let mut kept = 0;
    for c in text.chars() {
        if let Some((first, second)) = charset.code_of(c) {
            out.push(first);
            out.extend(second);
        } else {
            out.push(c);
            kept += usize::from(!c.is_ascii());
        }
    }
    Converted { text: out, kept }
}
