//! # text-tools
//!
//! Plain-text conversion of OKey: between Unicode, TCVN3 and VNI Windows, removing Vietnamese
//! marks, capitals and small letters. Every conversion goes through precomposed Unicode.
//!
//! - No I/O, no clipboard, no OS call; nothing is kept after a call returns.
//! - The letters and the character sets are those of `typing-engine`: converted text has the
//!   same codes as typed text.
//! - Types that hold a text never print it through `Debug`.
//!
//! ```
//! use text_tools::{Conversion, SourceCharset, convert, guess};
//! use typing_engine::OutputCharset;
//!
//! let old = "Ti\u{D5}ng Vi\u{D6}t trong t\u{B5}i li\u{D6}u c\u{F2}";
//! assert_eq!(guess(old).charset, SourceCharset::Tcvn3);
//! let to_unicode = Conversion::new(SourceCharset::Tcvn3, OutputCharset::UnicodePrecomposed);
//! assert_eq!(convert(old, &to_unicode)?.text, "Tiếng Việt trong tài liệu cũ");
//! # Ok::<(), text_tools::TooLong>(())
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod convert;
mod guess;
mod letters;
mod read;
mod write;

pub use convert::{Conversion, Converted, MAX_CHARS, TooLong, convert};
pub use guess::{Guess, guess};
pub use letters::LetterChange;
pub use read::SourceCharset;
