//! What the pencil draws, on pictures drawn into memory.

use super::*;
use crate::domain::ui_style::UiStyle;
use crate::infrastructure::win32::paint::Colors;
use crate::infrastructure::win32::surface::{Lift, Shape};
use crate::infrastructure::win32::test_picture::{Picture, drawn};

const REST: Lift = Lift {
    down: 1.0,
    blur: 2.0,
    strength: 0.3,
};

fn colors() -> Colors {
    Colors::of_style(UiStyle::Pencil)
}

/// A surface as a button has it at this DPI: with room for a shadow around it.
fn button(dpi: i32, fill: COLORREF) -> (RECT, Surface) {
    let at = |length: i32| length * dpi / 96;
    let rect = RECT {
        left: 0,
        top: 0,
        right: at(130),
        bottom: at(34),
    };
    let seen = RECT {
        left: at(2),
        top: at(1),
        right: rect.right - at(2),
        bottom: rect.bottom - at(3),
    };
    let surface = Surface {
        shape: Shape::of(seen, at(8)),
        fill,
        border: None,
        lift: Some(REST),
    };
    (rect, surface)
}

fn picture(dpi: i32, fill: COLORREF) -> Picture {
    let (rect, surface) = button(dpi, fill);
    drawn(rect.right, rect.bottom, |dc| {
        paint(dc, rect, colors().face, &[surface]);
    })
}

/// How dark a color is.
fn ink(color: COLORREF) -> u32 {
    765 - (color & 0xFF) - ((color >> 8) & 0xFF) - ((color >> 16) & 0xFF)
}

#[test]
fn the_same_thing_drawn_again_looks_the_same_wherever_it_is() {
    let first = picture(96, colors().paper);
    assert!(first == picture(96, colors().paper));
    let (rect, _) = button(96, 0);
    let moved = |by: i32| {
        drawn(rect.right + 40, rect.bottom, |dc| {
            let place = RECT {
                left: rect.left + by,
                right: rect.right + by,
                ..rect
            };
            let seen = RECT {
                left: 2 + by,
                top: 1,
                right: rect.right - 2 + by,
                bottom: rect.bottom - 3,
            };
            let surface = Surface {
                shape: Shape::of(seen, 8),
                fill: colors().paper,
                border: None,
                lift: Some(REST),
            };
            paint(dc, place, colors().face, &[surface]);
        })
    };
    let moved = moved(17);
    for (x, y) in [(3, 3), (60, 2), (64, 30), (127, 12), (2, 20)] {
        assert_eq!(first.at(x, y), moved.at(x + 17, y));
    }
}

#[test]
fn there_is_a_line_on_every_side_and_none_where_the_text_is() {
    for dpi in [96, 120, 144, 168, 192] {
        let at = |length: i32| length * dpi / 96;
        let paper = colors().paper;
        let all = picture(dpi, paper);
        let at_least = ink(paper) + 150;
        let (middle_x, middle_y) = (all.width / 2, all.height / 2);
        let dark = |mut points: Box<dyn Iterator<Item = (i32, i32)>>| {
            points.any(|(x, y)| ink(all.at(x, y)) > at_least)
        };
        assert!(dark(Box::new((0..at(5)).map(|y| (middle_x, y)))));
        assert!(dark(Box::new(
            (all.height - at(8)..all.height).map(|y| (middle_x, y))
        )));
        assert!(dark(Box::new((0..at(6)).map(|x| (x, middle_y)))));
        assert!(dark(Box::new(
            (all.width - at(6)..all.width).map(|x| (x, middle_y))
        )));
        let text = RECT {
            left: at(7),
            top: at(6),
            right: all.width - at(7),
            bottom: all.height - at(8),
        };
        assert_eq!(all.share(text, paper), 100, "clear at {dpi} dpi");
    }
}

#[test]
fn what_is_chosen_is_hatched_and_its_text_can_be_read_on_every_pixel() {
    let all = picture(96, CHOSEN);
    let mut seen = std::collections::HashSet::new();
    for y in 8..24 {
        for x in 10..120 {
            seen.insert(all.at(x, y));
        }
    }
    assert!(seen.len() > 5, "strokes");
    let text = colors().on_chosen;
    for color in seen {
        assert!(contrast(text, color) >= 4.5, "{color:06x}");
    }
}

#[test]
fn a_check_box_is_not_hatched_and_keeps_its_middle_clear() {
    let rect = RECT {
        left: 0,
        top: 0,
        right: 16,
        bottom: 16,
    };
    let middle = inset(rect, 4);
    for fill in [CHOSEN, colors().paper] {
        let surface = Surface {
            shape: Shape::of(rect, 8),
            fill,
            border: Some((PEN, 1)),
            lift: None,
        };
        let picture = drawn(16, 16, |dc| paint(dc, rect, colors().face, &[surface]));
        assert_eq!(picture.share(middle, fill), 100);
        assert!((0..4).any(|x| ink(picture.at(x, 8)) > ink(fill) + 120));
    }
}

#[test]
fn a_broken_line_has_gaps() {
    let (rect, mut surface) = button(96, colors().paper);
    surface.lift = None;
    surface.border = Some((PEN, 1));
    let dashed = drawn(rect.right, rect.bottom, |dc| {
        paint_dashed(dc, rect, colors().paper, &surface);
    });
    let is_dark = |x: i32| (0..6).any(|y| ink(dashed.at(x, y)) > ink(colors().paper) + 120);
    let dark = (20..110).filter(|x| is_dark(*x)).count();
    assert!((25..75).contains(&dark), "{dark} of 90");
}

#[test]
fn something_too_small_for_lines_is_painted_too() {
    for (width, height) in [(0, 0), (1, 1), (3, 40), (40, 3)] {
        let rect = RECT {
            left: 0,
            top: 0,
            right: width,
            bottom: height,
        };
        let surface = Surface {
            shape: Shape::of(rect, 8),
            fill: CHOSEN,
            border: None,
            lift: Some(REST),
        };
        let picture = drawn(41, 41, |dc| paint(dc, rect, colors().face, &[surface]));
        assert_eq!(picture.at(40, 40), 0, "nothing outside");
    }
}

/// Contrast between two colors, from 1 to 21 (WCAG 2).
fn contrast(a: COLORREF, b: COLORREF) -> f64 {
    let light = |color: COLORREF| {
        let part = |shift: u32| {
            let v = f64::from((color >> shift) & 0xFF) / 255.0;
            if v <= 0.040_45 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * part(0) + 0.7152 * part(8) + 0.0722 * part(16)
    };
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[test]
fn every_text_can_be_read_on_what_is_behind_it() {
    let c = colors();
    let (notice, notice_ground) = c.notice;
    for (text, behind) in [
        (c.ink, c.face),
        (c.ink, c.paper),
        (c.ink, c.lit),
        (c.ink, c.track),
        (c.ink, notice_ground),
        (c.quiet, c.paper),
        (c.quiet, c.lit),
        (c.on_face, c.face),
        (c.on_face, c.track),
        (c.off, c.paper),
        (c.off, c.face),
        (c.accent, c.paper),
        (c.accent, c.lit),
        (c.accent, c.track),
        (c.on_chosen, c.chosen),
        (c.on_chosen, c.deep),
        (c.on_chosen, c.chosen_off),
        (c.sunday, c.paper),
        (c.sunday, c.lit),
        (notice, notice_ground),
    ] {
        let found = contrast(text, behind);
        assert!(found >= 4.5, "{text:06x} on {behind:06x}: {found:.2}");
    }
    for behind in [c.paper, c.face] {
        assert!(contrast(c.line, behind) >= 3.0 && contrast(c.soft, behind) >= 3.0);
    }
}
