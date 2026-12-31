//! Draws the tray icon into pixels. OKey draws its own simple shapes: no font, no image file,
//! no resemblance to the icon of another input method. Every
//! picture is an O with a sign inside: `V`, `E`, a bar or `!`.

use super::grain::speck;
use crate::domain::tray::{TaskbarTheme, TrayGlyph, TrayIcon};
use crate::domain::ui_style::UiStyle;

/// Samples per pixel along each axis (anti-aliasing).
const SAMPLES: u32 = 4;
/// Warning color, readable on light and dark.
const WARNING: u32 = 0x00E0_5A00;

/// Coordinates run from 0 to 16 whatever the pixel size.
type Point = (f32, f32);

/// Distance from `p` to the segment `a`–`b`.
fn distance(p: Point, a: Point, b: Point) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length = dx * dx + dy * dy;
    let t = if length > 0.0 {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

/// Whether `p` is on one of the strokes, `width` wide.
fn on_strokes(p: Point, strokes: &[(Point, Point)], width: f32) -> bool {
    strokes
        .iter()
        .any(|(a, b)| distance(p, *a, *b) <= width / 2.0)
}

/// Whether `p` is at most `radius` from the middle.
fn in_disc(p: Point, radius: f32) -> bool {
    (p.0 - 8.0).hypot(p.1 - 8.0) <= radius
}

/// Whether `p` is on the circle of `radius` around the middle, drawn `width` wide.
fn on_ring(p: Point, radius: f32, width: f32) -> bool {
    in_disc(p, radius + width / 2.0) && !in_disc(p, radius - width / 2.0)
}

const V: &[(Point, Point)] = &[((4.6, 4.8), (8.0, 12.0)), ((11.4, 4.8), (8.0, 12.0))];
const E: &[(Point, Point)] = &[
    ((6.3, 5.1), (6.3, 10.9)),
    ((6.3, 5.1), (10.2, 5.1)),
    ((6.3, 8.0), (9.7, 8.0)),
    ((6.3, 10.9), (10.2, 10.9)),
];
const BAR: &[(Point, Point)] = &[((5.0, 8.0), (11.0, 8.0))];
const EXCLAMATION: &[(Point, Point)] = &[((8.0, 3.8), (8.0, 8.8)), ((8.0, 11.9), (8.0, 11.9))];

/// Strokes of the sign in the picture, and their width.
fn sign(glyph: TrayGlyph) -> (&'static [(Point, Point)], f32) {
    match glyph {
        TrayGlyph::Vietnamese => (V, 2.1),
        TrayGlyph::English => (E, 1.4),
        TrayGlyph::Unsupported => (BAR, 2.2),
        TrayGlyph::Failed => (EXCLAMATION, 2.2),
    }
}

fn covered(glyph: TrayGlyph, p: Point) -> bool {
    let (strokes, width) = sign(glyph);
    let on_sign = on_strokes(p, strokes, width);
    match glyph {
        TrayGlyph::Vietnamese | TrayGlyph::Failed => in_disc(p, 7.5) && !on_sign,
        TrayGlyph::English => on_ring(p, 6.9, 1.2) || on_sign,
        TrayGlyph::Unsupported => on_ring(p, 6.3, 1.6) || on_sign,
    }
}

/// Share (0–255) of each pixel of a `size` × `size` picture where `inside` holds, top row
/// first.
#[allow(
    clippy::cast_precision_loss,
    reason = "picture sizes are at most a few hundred pixels"
)]
fn coverage(size: u32, inside: impl Fn(Point) -> bool) -> Vec<u32> {
    let step = 16.0 / (size.max(1) * SAMPLES) as f32;
    let at = |pixel: u32, sample: u32| ((pixel * SAMPLES + sample) as f32 + 0.5) * step;
    let mut out = Vec::new();
    for y in 0..size {
        for x in 0..size {
            let hits = (0..SAMPLES * SAMPLES)
                .filter(|s| inside((at(x, s % SAMPLES), at(y, s / SAMPLES))))
                .count();
            let hits = u32::try_from(hits).unwrap_or(0);
            out.push(hits * 255 / (SAMPLES * SAMPLES));
        }
    }
    out
}

/// Pixels of `icon` at `size` × `size`, top row first, `0xAARRGGBB` with straight alpha.
pub fn rasterize(icon: TrayIcon, size: u32) -> Vec<u32> {
    let color = match (icon.glyph, icon.theme) {
        (TrayGlyph::Failed, _) => WARNING,
        (_, TaskbarTheme::Dark) => 0x00FF_FFFF,
        (_, TaskbarTheme::Light) => 0x0020_2020,
    };
    coverage(size, |p| covered(icon.glyph, p))
        .into_iter()
        .map(|alpha| alpha << 24 | color)
        .collect()
}

/// `over` drawn on `under` with `alpha` (0–255), per color channel.
fn blend(under: u32, over: u32, alpha: u32) -> u32 {
    [16, 8, 0]
        .into_iter()
        .map(|shift| {
            let (u, o) = ((under >> shift) & 0xFF, (over >> shift) & 0xFF);
            ((u * (255 - alpha) + o * alpha + 127) / 255) << shift
        })
        .sum()
}

/// Pixels of the floating button at `size` × `size`, top row first, `0xAARRGGBB` with
/// **premultiplied** alpha (what a layered window takes). The signs are the same in every style.
pub fn rasterize_button(glyph: TrayGlyph, size: u32, style: UiStyle) -> Vec<u32> {
    match style {
        UiStyle::Standard => solid_button(glyph, size),
        UiStyle::Pencil => drawn_button(glyph, size),
    }
}

/// On one of two turns of a pencil around the disc, neither of them quite round.
fn on_turn(p: Point, second: bool) -> bool {
    let angle = (p.1 - 8.0).atan2(p.0 - 8.0);
    let (radius, width) = if second {
        (7.15 + 0.22 * (3.0 * angle + 4.0).sin(), 0.3)
    } else {
        (7.2 + 0.14 * (2.0 * angle + 1.0).sin(), 0.62)
    };
    on_ring(p, radius, width)
}

/// A disc of paper, or colored, with a line drawn around it. The disc is full in Vietnamese and
/// empty in English, as in the tray.
fn drawn_button(glyph: TrayGlyph, size: u32) -> Vec<u32> {
    let (tile, ink) = match glyph {
        TrayGlyph::Vietnamese => (0x00EB_CB92, 0x004E_3110),
        TrayGlyph::English | TrayGlyph::Unsupported => (0x00FC_F7EA, 0x004A_3B2B),
        TrayGlyph::Failed => (0x00B0_2A1C, 0x00FC_F7EA),
    };
    let pen = if glyph == TrayGlyph::Failed {
        0x006B_1509
    } else {
        0x004E_3110
    };
    let (strokes, width) = sign(glyph);
    let disc = coverage(size, |p| in_disc(p, 7.1));
    let turns = [false, true].map(|second| coverage(size, |p| on_turn(p, second)));
    let letter = coverage(size, |p| on_strokes(p, strokes, width));
    let side = i32::try_from(size.max(1)).unwrap_or(1);
    let mut out = Vec::with_capacity(disc.len());
    for ((at, disc), letter) in (0..).zip(disc).zip(letter) {
        let index = usize::try_from(at).unwrap_or(0);
        let [first, second] = [&turns[0], &turns[1]].map(|t| t.get(index).copied().unwrap_or(0));
        let (x, y) = (at % side, at / side);
        // Thin places in the line, where the paper shows through.
        let is_thin = speck(x, y, 5) < 0.3;
        let line = (first * if is_thin { 3 } else { 4 } / 4).max(second / 2);
        let color = blend(blend(tile, pen, line), ink, letter);
        let alpha = disc.max(line);
        out.push(alpha << 24 | blend(0, color, alpha));
    }
    out
}

/// A white sign on a solid disc with a light edge, so it stands out on any background.
fn solid_button(glyph: TrayGlyph, size: u32) -> Vec<u32> {
    let tile_color = match glyph {
        TrayGlyph::Vietnamese => 0x004A_84C0,
        TrayGlyph::English | TrayGlyph::Unsupported => 0x0066_727F,
        TrayGlyph::Failed => 0x00C2_4A00,
    };
    let (strokes, width) = sign(glyph);
    let shape = coverage(size, |p| in_disc(p, 7.8));
    let tile = coverage(size, |p| in_disc(p, 7.2));
    let letter = coverage(size, |p| on_strokes(p, strokes, width));
    shape
        .into_iter()
        .zip(tile)
        .zip(letter)
        .map(|((alpha, tile), letter)| {
            let color = blend(blend(0x00FF_FFFF, tile_color, tile), 0x00FF_FFFF, letter);
            alpha << 24 | blend(0, color, alpha)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const GLYPHS: [TrayGlyph; 4] = [
        TrayGlyph::Vietnamese,
        TrayGlyph::English,
        TrayGlyph::Unsupported,
        TrayGlyph::Failed,
    ];

    fn alphas(glyph: TrayGlyph, theme: TaskbarTheme, size: u32) -> Vec<u32> {
        rasterize(TrayIcon { glyph, theme }, size)
            .into_iter()
            .map(|p| p >> 24)
            .collect()
    }

    #[test]
    fn the_four_pictures_differ_in_shape_at_every_usual_size() {
        for size in [16, 20, 24, 32, 48] {
            let shapes = GLYPHS.map(|g| alphas(g, TaskbarTheme::Dark, size));
            for (i, a) in shapes.iter().enumerate() {
                assert_eq!(a.len(), usize::try_from(size * size).unwrap());
                for b in shapes.iter().skip(i + 1) {
                    let different = a.iter().zip(b).filter(|(x, y)| x.abs_diff(**y) > 128);
                    assert!(
                        different.count() * 20 > a.len(),
                        "too similar at {size} pixels"
                    );
                }
            }
        }
    }

    #[test]
    fn a_window_without_typing_is_not_mistaken_for_english() {
        let english = alphas(TrayGlyph::English, TaskbarTheme::Dark, 16);
        let unsupported = alphas(TrayGlyph::Unsupported, TaskbarTheme::Dark, 16);
        let different = english
            .iter()
            .zip(&unsupported)
            .filter(|(x, y)| x.abs_diff(**y) > 128)
            .count();
        assert!(different * 100 >= 15 * english.len(), "only {different}");
    }

    #[test]
    fn every_picture_is_round() {
        // Inside the old rounded square, outside the O.
        let near_corner = 32 * 3 + 3;
        for glyph in GLYPHS {
            assert_eq!(alphas(glyph, TaskbarTheme::Light, 32)[near_corner], 0);
            assert_eq!(
                rasterize_button(glyph, 32, UiStyle::Standard)[near_corner],
                0
            );
        }
    }

    #[test]
    fn the_color_stands_out_from_the_taskbar() {
        let color = |theme| {
            rasterize(
                TrayIcon {
                    glyph: TrayGlyph::Vietnamese,
                    theme,
                },
                16,
            )
            .into_iter()
            .find(|p| p >> 24 == 255)
            .map(|p| p & 0x00FF_FFFF)
        };
        assert_eq!(color(TaskbarTheme::Dark), Some(0x00FF_FFFF));
        assert_eq!(color(TaskbarTheme::Light), Some(0x0020_2020));
        assert!(
            rasterize(
                TrayIcon {
                    glyph: TrayGlyph::English,
                    theme: TaskbarTheme::Dark
                },
                0
            )
            .is_empty()
        );
    }

    #[test]
    fn corners_are_transparent() {
        for glyph in GLYPHS {
            assert_eq!(alphas(glyph, TaskbarTheme::Light, 16).first(), Some(&0));
        }
    }

    #[test]
    fn the_drawn_button_keeps_the_signs_and_tells_the_states_apart() {
        let pictures = GLYPHS.map(|g| rasterize_button(g, 44, UiStyle::Pencil));
        for (i, pixels) in pictures.iter().enumerate() {
            assert_eq!(pixels.first(), Some(&0), "transparent corner");
            assert_eq!(pixels[44 * 22 + 5] >> 24, 255);
            for p in pixels {
                let alpha = p >> 24;
                assert!([16, 8, 0].iter().all(|s| (p >> s) & 0xFF <= alpha));
            }
            assert!(!pictures.iter().skip(i + 1).any(|other| other == pixels));
            assert_ne!(*pixels, rasterize_button(GLYPHS[i], 44, UiStyle::Standard));
        }
        // Not only by their colors: V and E differ in how much is dark, too.
        let light = |p: &&u32| **p == 0xFFFC_F7EA;
        let paper = |i: usize| pictures[i].iter().filter(light).count();
        assert!(paper(0) == 0 && paper(1) > 700, "full and empty");
    }

    #[test]
    fn the_floating_button_is_opaque_inside_and_premultiplied_at_the_edge() {
        for glyph in GLYPHS {
            let pixels = rasterize_button(glyph, 44, UiStyle::Standard);
            assert_eq!(pixels.len(), 44 * 44);
            assert_eq!(pixels.first(), Some(&0), "transparent corner");
            assert_eq!(pixels[44 * 22 + 5] >> 24, 255);
            for p in &pixels {
                let alpha = p >> 24;
                assert!([16, 8, 0].iter().all(|s| (p >> s) & 0xFF <= alpha));
            }
            // The sign is white, whatever the background.
            assert!(pixels.iter().filter(|p| **p == 0xFFFF_FFFF).count() > 40);
        }
        assert_ne!(
            rasterize_button(TrayGlyph::Vietnamese, 44, UiStyle::Standard),
            rasterize_button(TrayGlyph::English, 44, UiStyle::Standard)
        );
    }
}
