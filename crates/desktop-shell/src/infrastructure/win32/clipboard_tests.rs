//! What can be checked without the clipboard: it belongs to the person at this computer, and a
//! test must not read or replace what they copied.

use super::*;

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

#[test]
fn the_text_ends_where_it_says_or_where_the_block_ends() {
    let mut block = units("Tiếng Việt 😀");
    assert_eq!(text_of_units(&block, 100).unwrap(), "Tiếng Việt 😀");
    block.push(0);
    block.extend(units("what was there before"));
    assert_eq!(text_of_units(&block, 100).unwrap(), "Tiếng Việt 😀");
    for empty in [&[][..], &[0], &[0, 65]] {
        assert_eq!(text_of_units(empty, 100), Err(ClipboardProblem::NoText));
    }
    // Half a character of another application does no harm.
    assert_eq!(text_of_units(&[0x41, 0xD800], 100).unwrap(), "A\u{FFFD}");
}

#[test]
fn a_text_that_is_too_long_is_refused_as_a_whole() {
    // Characters are counted, not units: `😀` has two.
    assert!(text_of_units(&units("😀😀😀"), 3).is_ok());
    for (text, limit) in [("😀😀😀", 2), ("abcdefg", 3), ("abcd", 3)] {
        let result = text_of_units(&units(text), limit);
        assert_eq!(result, Err(ClipboardProblem::TooLong), "{text}");
    }
}

#[test]
fn the_block_for_the_clipboard_holds_the_text_with_its_end() {
    let block = block_of("chữ\r\n").unwrap();
    // SAFETY: allocated above with this many units, freed once.
    unsafe {
        let start = GlobalLock(block).cast::<u16>();
        let held = std::slice::from_raw_parts(start, 6);
        assert_eq!(held, wide("chữ\r\n"));
        GlobalUnlock(block);
        // The way back, from the same kind of block.
        assert_eq!(text_of_block(block, 100).as_deref(), Ok("chữ\r\n"));
        assert_eq!(text_of_block(block, 4), Err(ClipboardProblem::TooLong));
        assert_eq!(text_of_block(null_mut(), 4), Err(ClipboardProblem::NoText));
        assert!(GlobalFree(block).is_null());
    }
}
