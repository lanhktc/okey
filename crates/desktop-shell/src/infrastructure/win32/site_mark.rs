//! The picture of a web shortcut: the first letter of its host on a color. Drawn here, because
//! the picture of the page itself could only come from the network or from the files of the
//! browser.

use windows_sys::Win32::Foundation::{COLORREF, RECT};
use windows_sys::Win32::Graphics::Gdi::{DT_CENTER, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER};

use super::controls::Font;
use super::icon::Icon;
use super::layered::drawn_on_black;
use super::paint::{draw_text, fill, rgb};
use super::surface::{self, Shape, Surface};
use crate::domain::shortcut::{SITE_TONES, SiteMark};

const WHITE: COLORREF = 0x00FF_FFFF;
/// Side of the picture at 96 DPI.
const SIDE: i32 = 32;
/// The letter, in percent of the message font.
const LETTER: i32 = 165;

/// The colors, each dark enough for a white letter.
const TONES: [(u8, u8, u8); SITE_TONES as usize] = [
    (0x15, 0x65, 0xC0),
    (0x00, 0x69, 0x5C),
    (0x2E, 0x7D, 0x32),
    (0x6A, 0x1B, 0x9A),
    (0xAD, 0x14, 0x57),
    (0xBF, 0x36, 0x0C),
    (0x39, 0x49, 0xAB),
    (0x45, 0x5A, 0x64),
];

fn color_of(mark: SiteMark) -> COLORREF {
    let (r, g, b) = TONES
        .get(usize::from(mark.tone))
        .copied()
        .unwrap_or((0x45, 0x5A, 0x64));
    rgb(r, g, b)
}

/// `side` × `side` pixels, alpha in the highest byte.
fn pixels(mark: SiteMark, side: i32) -> Vec<u32> {
    let whole = RECT {
        left: 0,
        top: 0,
        right: side,
        bottom: side,
    };
    // As the pictures of programs, it does not fill its place.
    let free = (side / 16).max(1);
    let box_ = RECT {
        left: free,
        top: free,
        right: side - free,
        bottom: side - free,
    };
    let dpi = u32::try_from(side * 96 / SIDE).unwrap_or(96).max(1);
    let letter = Font::bold(dpi, LETTER);
    let colors = drawn_on_black((side, side), |dc| {
        fill(dc, whole, color_of(mark));
        let format = DT_SINGLELINE | DT_CENTER | DT_VCENTER | DT_NOPREFIX;
        let text = mark.letter.to_string();
        draw_text(dc, &text, whole, (letter.handle(), WHITE), format);
    });
    // The box in white on black is how much of it covers each pixel.
    let alpha = drawn_on_black((side, side), |dc| {
        let shape = Surface {
            shape: Shape::of(box_, side / 5),
            fill: WHITE,
            border: None,
            lift: None,
        };
        surface::paint(dc, whole, 0, side / 3, &[shape]);
    });
    colors
        .into_iter()
        .zip(alpha)
        .map(|(color, alpha)| (alpha & 0xFF) << 24 | color & 0x00FF_FFFF)
        .collect()
}

/// The picture as an icon of `side` pixels.
pub(super) fn icon_of(mark: SiteMark, side: i32) -> Option<Icon> {
    Icon::of(&pixels(mark, side), u32::try_from(side).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mark(letter: char, tone: u8) -> SiteMark {
        SiteMark { letter, tone }
    }

    #[test]
    fn a_white_letter_can_be_read_on_every_color() {
        let part = |v: u8| {
            let v = f64::from(v) / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        for (r, g, b) in TONES {
            let light = 0.2126 * part(r) + 0.7152 * part(g) + 0.0722 * part(b);
            let contrast = 1.05 / (light + 0.05);
            assert!(contrast >= 4.5, "{r:02x}{g:02x}{b:02x}: {contrast}");
        }
        let mut all = TONES.to_vec();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), usize::from(SITE_TONES));
    }

    #[test]
    fn the_letter_is_there_at_every_scale_and_the_corners_are_clear() {
        for side in [32, 40, 48, 64] {
            let picture = pixels(mark('W', 0), side);
            let count = usize::try_from(side * side).unwrap();
            assert_eq!(picture.len(), count);
            assert_eq!(picture[0] >> 24, 0, "a corner");
            let middle = count / 2 + usize::try_from(side / 2).unwrap();
            assert_eq!(picture[middle] >> 24, 0xFF);
            let white = picture.iter().filter(|p| **p == 0xFFFF_FFFF).count();
            let share = white * 100 / count;
            assert!((3..40).contains(&share), "{share}% at {side}");
            // The widest letter does not touch the edge of its box.
            let across = usize::try_from(side).unwrap();
            let beside = |row: &[u32]| [row[across / 8], row[across - 1 - across / 8]];
            let ground = picture.chunks(across).skip(across / 4).take(across / 2);
            assert!(ground.flat_map(beside).all(|p| p & 0xFFFF != 0xFFFF));
            assert!(icon_of(mark('W', 7), side).is_some());
        }
        assert_ne!(pixels(mark('A', 0), 32), pixels(mark('B', 0), 32));
        assert_ne!(pixels(mark('A', 0), 32), pixels(mark('A', 1), 32));
        assert!(icon_of(mark('A', 0), 0).is_none());
    }
}
