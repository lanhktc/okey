//! Surfaces with smooth round corners and a soft shadow, drawn with nothing but the filling
//! functions of Windows.
//!
//! Every color follows from the distance to the edge of a round box, so corners and shadows are
//! smooth at every scale. Away from the corners the color only changes in one direction: there
//! whole lines are filled, which is most of the picture.

use windows_sys::Win32::Foundation::{COLORREF, RECT};
use windows_sys::Win32::Graphics::Gdi::{HDC, SetPixelV};

use super::paint::{fill, style_now};
use super::pencil;
use crate::domain::ui_style::UiStyle;

/// A box with round corners.
#[derive(Debug, Clone, Copy)]
pub(super) struct Shape {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
    radius: f32,
}

impl Shape {
    pub(super) fn of(rect: RECT, radius: i32) -> Self {
        let [left, top, right, bottom, radius] =
            [rect.left, rect.top, rect.right, rect.bottom, radius].map(real);
        Self {
            left,
            top,
            right,
            bottom,
            radius,
        }
    }

    /// The box in whole pixels, and its radius.
    #[allow(clippy::cast_possible_truncation, reason = "made of whole pixels")]
    pub(super) fn bounds(self) -> (RECT, f32) {
        let rect = RECT {
            left: self.left as i32,
            top: self.top as i32,
            right: self.right as i32,
            bottom: self.bottom as i32,
        };
        (rect, self.radius)
    }

    /// The same box smaller by `by` on every side; its corners keep their center.
    fn inside(self, by: f32) -> Self {
        Self {
            left: self.left + by,
            top: self.top + by,
            right: self.right - by,
            bottom: self.bottom - by,
            radius: (self.radius - by).max(0.0),
        }
    }

    fn lower(self, by: f32) -> Self {
        Self {
            top: self.top + by,
            bottom: self.bottom + by,
            ..self
        }
    }

    /// Distance of a point to the edge; negative inside.
    fn distance(self, x: f32, y: f32) -> f32 {
        let from_middle = |v: f32, low: f32, high: f32| {
            (v - f32::midpoint(low, high)).abs() - (high - low) / 2.0 + self.radius
        };
        let across = from_middle(x, self.left, self.right);
        let down = from_middle(y, self.top, self.bottom);
        let outside = across.max(0.0).hypot(down.max(0.0));
        outside + across.max(down).min(0.0) - self.radius
    }

    /// How much of the pixel with this middle lies inside, from 0 to 1.
    fn covers(self, x: f32, y: f32) -> f32 {
        (0.5 - self.distance(x, y)).clamp(0.0, 1.0)
    }
}

/// How a surface lies above what is below it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Lift {
    /// How far down the shadow falls.
    pub(super) down: f32,
    /// How far it fades out.
    pub(super) blur: f32,
    /// How dark it is, from 0 to 1.
    pub(super) strength: f32,
}

/// Something to paint.
#[derive(Debug, Clone, Copy)]
pub(super) struct Surface {
    pub(super) shape: Shape,
    pub(super) fill: COLORREF,
    /// Color and thickness of the edge.
    pub(super) border: Option<(COLORREF, i32)>,
    pub(super) lift: Option<Lift>,
}

/// Color of shadows: a dark blue, softer than black beside the blue of OKey.
const SHADOW: COLORREF = 0x0070_3F1F;

#[allow(clippy::cast_precision_loss, reason = "lengths on a screen")]
pub(super) fn real(length: i32) -> f32 {
    length as f32
}

/// `share` of `over` (0 to 1), the rest of `below`.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "parts of a color, between 0 and 255"
)]
pub(super) fn mix(below: COLORREF, over: COLORREF, share: f32) -> COLORREF {
    [0, 8, 16]
        .into_iter()
        .map(|shift| {
            let part = |color: COLORREF| ((color >> shift) & 0xFF) as f32;
            let mixed = part(below) + (part(over) - part(below)) * share;
            (mixed.round() as COLORREF).min(0xFF) << shift
        })
        .sum()
}

impl Surface {
    /// Color of a pixel when this surface lies over `below`.
    fn over(&self, below: COLORREF, x: f32, y: f32) -> COLORREF {
        let mut color = below;
        if let Some(lift) = self.lift {
            let distance = self.shape.lower(lift.down).distance(x, y);
            let near = ((lift.blur - distance) / (2.0 * lift.blur)).clamp(0.0, 1.0);
            // Fades in and out without an edge.
            let share = near * near * (3.0 - 2.0 * near);
            color = mix(color, SHADOW, share * lift.strength);
        }
        let mut inner = self.shape;
        if let Some((border, thickness)) = self.border {
            color = mix(color, border, self.shape.covers(x, y));
            inner = self.shape.inside(real(thickness));
        }
        mix(color, self.fill, inner.covers(x, y))
    }
}

/// Paints `rect`: the surfaces, one over the other, on `around`. `corner`: from the edge of
/// `rect` to where nothing is round any more. In the pencil style they are drawn by hand.
pub(super) fn paint(dc: HDC, rect: RECT, around: COLORREF, corner: i32, surfaces: &[Surface]) {
    match style_now() {
        UiStyle::Standard => paint_round(dc, rect, around, corner, surfaces),
        UiStyle::Pencil => pencil::paint(dc, rect, around, surfaces),
    }
}

/// [`paint`] in the standard style.
pub(super) fn paint_round(
    dc: HDC,
    rect: RECT,
    around: COLORREF,
    corner: i32,
    surfaces: &[Surface],
) {
    let color = |x: i32, y: i32| {
        let (x, y) = (real(x) + 0.5, real(y) + 0.5);
        surfaces.iter().fold(around, |below, s| s.over(below, x, y))
    };
    let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
    if width <= 0 || height <= 0 {
        return;
    }
    let (wide, high) = (corner.min(width / 2), corner.min(height / 2));
    // What is not a corner: lines across at the top and the bottom, lines down at the sides,
    // and the middle.
    let inner = RECT {
        left: rect.left + wide,
        top: rect.top + high,
        right: rect.right - wide,
        bottom: rect.bottom - high,
    };
    let middle = (
        i32::midpoint(rect.left, rect.right),
        i32::midpoint(rect.top, rect.bottom),
    );
    if inner.right > inner.left {
        for y in (rect.top..inner.top).chain(inner.bottom..rect.bottom) {
            let line = RECT {
                top: y,
                bottom: y + 1,
                ..inner
            };
            fill(dc, line, color(middle.0, y));
        }
    }
    if inner.bottom > inner.top {
        for x in (rect.left..inner.left).chain(inner.right..rect.right) {
            let line = RECT {
                left: x,
                right: x + 1,
                ..inner
            };
            fill(dc, line, color(x, middle.1));
        }
        if inner.right > inner.left {
            fill(dc, inner, color(middle.0, middle.1));
        }
    }
    for y in (rect.top..inner.top).chain(inner.bottom..rect.bottom) {
        for x in (rect.left..inner.left).chain(inner.right..rect.right) {
            // SAFETY: plain values; points outside are ignored.
            unsafe { SetPixelV(dc, x, y, color(x, y)) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::win32::test_picture::drawn;

    const WHITE: COLORREF = 0x00FF_FFFF;
    const FACE: COLORREF = 0x00FA_F5F1;

    fn card(lift: Option<Lift>) -> Surface {
        let rect = RECT {
            left: 4,
            top: 4,
            right: 60,
            bottom: 36,
        };
        Surface {
            shape: Shape::of(rect, 8),
            fill: WHITE,
            border: None,
            lift,
        }
    }

    const SOFT: Lift = Lift {
        down: 1.0,
        blur: 3.0,
        strength: 0.3,
    };

    /// Lightness of a gray-like color.
    fn light(color: COLORREF) -> u32 {
        (color & 0xFF) + ((color >> 8) & 0xFF) + ((color >> 16) & 0xFF)
    }

    #[test]
    fn a_corner_is_round_and_smooth_and_the_middle_is_plain() {
        let whole = RECT {
            left: 0,
            top: 0,
            right: 64,
            bottom: 40,
        };
        let picture = drawn(64, 40, |dc| paint(dc, whole, FACE, 12, &[card(None)]));
        assert_eq!(picture.at(4, 4), FACE, "nothing in the very corner");
        assert_eq!(picture.at(30, 20), WHITE);
        assert_eq!((picture.at(30, 4), picture.at(30, 3)), (WHITE, FACE));
        let mixed = (4..12).filter(|x| ![WHITE, FACE].contains(&picture.at(*x, 6)));
        assert!(mixed.count() > 0, "no stairs");
        // The same on all four corners.
        for (x, y) in [(6, 6), (57, 6), (6, 33), (57, 33)] {
            assert_eq!(picture.at(x, y), picture.at(6, 6));
        }
    }

    #[test]
    fn a_shadow_falls_down_and_fades_out() {
        let whole = RECT {
            left: 0,
            top: 0,
            right: 64,
            bottom: 40,
        };
        let picture = drawn(64, 40, |dc| paint(dc, whole, FACE, 14, &[card(Some(SOFT))]));
        let below: Vec<u32> = (36..40).map(|y| light(picture.at(30, y))).collect();
        assert!(below.is_sorted() && below[0] < below[3], "{below:?}");
        assert!(light(picture.at(30, 36)) < light(picture.at(30, 3)));
        assert_eq!(picture.at(30, 20), WHITE, "not on the surface itself");
        assert!(
            light(picture.at(0, 0)) > light(FACE) - 12,
            "hardly at the edge"
        );
    }

    #[test]
    fn something_too_small_for_its_corners_is_painted_too() {
        for (width, height) in [(0, 0), (1, 1), (5, 40), (40, 5)] {
            let rect = RECT {
                left: 0,
                top: 0,
                right: width,
                bottom: height,
            };
            let picture = drawn(41, 41, |dc| paint(dc, rect, FACE, 12, &[card(Some(SOFT))]));
            if width > 0 {
                assert_ne!(picture.at(width - 1, height - 1), 0);
            }
            assert_eq!(picture.at(40, 40), 0, "nothing outside");
        }
    }
}
