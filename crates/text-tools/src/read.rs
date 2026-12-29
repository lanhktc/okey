//! `CharsetReader`: a text in any character set → precomposed Unicode.

use typing_engine::OutputCharset;
use typing_engine::application::alphabet::{self, without_marks};

/// How the accented letters of the source text are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum SourceCharset {
    /// Unicode, with marks joined to their letters or loose.
    #[default]
    Unicode,
    /// TCVN3 (fonts such as `.VnTime`).
    Tcvn3,
    /// VNI Windows (fonts such as `VNI-Times`).
    VniWindows,
}

/// The second way VNI Windows writes `ỵ` and `Ỵ`: one character. OKey itself writes two; the
/// sources disagree, so both are read.
const VNI_SINGLE_Y_DOT: [(char, char); 2] = [('\u{EE}', 'ỵ'), ('\u{CE}', 'Ỵ')];

/// The codes of a legacy character set begin here; everything before is plain ASCII.
const FIRST_CODE: char = '\u{A1}';
/// They end here.
const LAST_CODE: char = '\u{FF}';

/// Whether `c` has the number of a code of the legacy character sets.
pub(crate) fn is_code(c: char) -> bool {
    (FIRST_CODE..=LAST_CODE).contains(&c)
}

/// The character set of the typing engine, turned around.
struct Codes {
    /// Letters of one character.
    singles: Vec<(char, char)>,
    /// Letters of a first character and a mark.
    pairs: Vec<((char, char), char)>,
}

impl Codes {
    fn of(charset: OutputCharset) -> Self {
        let (mut singles, mut pairs) = (Vec::new(), Vec::new());
        // Small letters come first: a code that TCVN3 uses for both cases is the small letter.
        for letter in alphabet::letters() {
            match charset.code_of(letter) {
                Some((first, Some(mark))) => pairs.push(((first, mark), letter)),
                Some((code, None)) if value(&singles, &code).is_none() => {
                    singles.push((code, letter));
                }
                _ => {}
            }
        }
        if charset == OutputCharset::VniWindows {
            singles.extend(VNI_SINGLE_Y_DOT);
        }
        Self { singles, pairs }
    }

    /// A letter and its mark first, then a letter alone; what is neither stays. Also the number of codes and
    /// letters the character set does not have.
    fn read(&self, text: &str) -> (String, usize) {
        let mut out = String::with_capacity(text.len());
        let mut unknown = 0;
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            // WHY: most characters are followed by no code; the list is not searched for them.
            let mark = chars.peek().copied().filter(|next| is_code(*next));
            let pair = mark.and_then(|mark| value(&self.pairs, &(c, mark)));
            if let Some(letter) = pair {
                chars.next();
                out.push(letter);
            } else if is_code(c) {
                let letter = value(&self.singles, &c);
                unknown += usize::from(letter.is_none());
                out.push(letter.unwrap_or(c));
            } else {
                // A letter with a number no legacy character set has: this is Unicode.
                unknown += usize::from(without_marks(c) != c);
                out.push(c);
            }
        }
        (out, unknown)
    }
}

/// What stands beside `key` in a short list.
fn value<K: PartialEq>(list: &[(K, char)], key: &K) -> Option<char> {
    list.iter().find_map(|(k, v)| (k == key).then_some(*v))
}

/// Reads one character set; made once, used for many texts.
pub(crate) struct Reader(Option<Codes>);

impl Reader {
    pub(crate) fn new(charset: SourceCharset) -> Self {
        Self(match charset {
            SourceCharset::Unicode => None,
            SourceCharset::Tcvn3 => Some(Codes::of(OutputCharset::Tcvn3)),
            SourceCharset::VniWindows => Some(Codes::of(OutputCharset::VniWindows)),
        })
    }

    pub(crate) fn read(&self, text: &str) -> String {
        match &self.0 {
            None => alphabet::compose(text),
            Some(codes) => codes.read(text).0,
        }
    }

    /// The same, or `None` when the text has something this character set does not have. It may
    /// be the number of a letter in Unicode, so it does not show in the result.
    pub(crate) fn read_exactly(&self, text: &str) -> Option<String> {
        match &self.0 {
            None => Some(alphabet::compose(text)),
            Some(codes) => {
                let (read, unknown) = codes.read(text);
                (unknown == 0).then_some(read)
            }
        }
    }
}
