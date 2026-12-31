//! Surfaces drawn with a pencil: flat paper with four lines around it that are not quite
//! straight and run a little past the corners. What is chosen is hatched.
//!
//! Every color follows from the place inside of the surface: painting it again gives the same
//! picture, so nothing trembles under the mouse and nothing has to be kept. Only the pixels near
//! a line are calculated one by one; the rest is filled at once.
//!
//! AI-DLC: unit=desktop-shell story=US-desktop-shell-ui-style

use windows_sys::Win32::Foundation::{COLORREF, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, HDC, SetDIBitsToDevice,
};

use super::paint::{fill, inset, rgb};
use super::surface::{Surface, mix, real};
use crate::infrastructure::grain::{grain, speck};

/// The pencil.
pub(super) const PEN: COLORREF = rgb(0x57, 0x43, 0x2F);
/// The same pressed less: edges that only decorate.
pub(super) const SOFT_PEN: COLORREF = rgb(0x8C, 0x77, 0x5B);
/// Ground of what is chosen.
pub(super) const CHOSEN: COLORREF = rgb(0xEB, 0xCB, 0x92);
/// The same while pressed.
pub(super) const CHOSEN_DEEP: COLORREF = rgb(0xDD, 0xB6, 0x73);
/// Line around it.
const CHOSEN_EDGE: COLORREF = rgb(0x4E, 0x31, 0x10);
/// Strokes on it, and how much of them is seen: soft enough for the text on top.
const HATCH: COLORREF = rgb(0xB0, 0x7A, 0x2A);
const HATCH_STRENGTH: f32 = 0.34;

// Lengths at 96 DPI.
/// How far a line runs past a corner.
const PAST: f32 = 2.2;
/// How far its middle is from straight, at most.
const BOW: f32 = 0.7;
const WIDTH: f32 = 1.25;
/// From one stroke of the hatching to the next, across.
const HATCH_STEP: f32 = 4.0;
/// Smaller than this, a surface has no hatching, and its lines stay nearly within it: strokes
/// would be all that is seen of a check box.
const SMALL: f32 = 20.0;
/// Larger than this, other things lie on a surface.
const CARD: f32 = 60.0;
/// Radius of a round surface that gets a pencil of normal size: the larger the surface, the
/// heavier the pencil, at every scale.
const USUAL_RADIUS: f32 = 7.0;

/// One line of the pencil.
#[derive(Debug, Clone, Copy)]
struct Stroke {
    from: (f32, f32),
    length: f32,
    /// Across, or down.
    is_across: bool,
    bow: f32,
    /// Past the beginning and past the end.
    past: (f32, f32),
    width: f32,
    strength: f32,
}

impl Stroke {
    /// How much of the pixel with this middle it covers, from 0 to 1.
    fn covers(&self, x: f32, y: f32) -> f32 {
        let (x, y) = (x - self.from.0, y - self.from.1);
        let (along, beside) = if self.is_across { (x, y) } else { (y, x) };
        if beside.abs() > self.bow.abs() + self.width / 2.0 + 0.5 {
            return 0.0;
        }
        let to_end = (along + self.past.0).min(self.length + self.past.1 - along);
        let t = along / self.length.max(1.0);
        let middle = self.bow * 4.0 * t * (1.0 - t);
        let inside = self.width / 2.0 + 0.5 - (beside - middle).abs();
        inside.clamp(0.0, 1.0) * (to_end + 0.5).clamp(0.0, 1.0) * self.strength
    }
}

/// A surface ready to be drawn.
struct Drawn {
    area: RECT,
    fill: COLORREF,
    pen: COLORREF,
    /// None: only the flat ground.
    strokes: Vec<Stroke>,
    is_hatched: bool,
    scale: f32,
    seed: u32,
    /// Broken into short pieces.
    is_dashed: bool,
}

impl Drawn {
    /// `rect`: everything that may be painted, with room for lines past the corners.
    fn of(surface: &Surface, rect: RECT, is_dashed: bool) -> Self {
        let (whole, radius) = surface.shape.bounds();
        let scale = (radius / USUAL_RADIUS).max(1.0);
        let is_chosen = [CHOSEN, CHOSEN_DEEP].contains(&surface.fill);
        let edge = surface.border.filter(|(color, _)| *color != SOFT_PEN);
        let pen = match (edge, surface.lift, surface.border) {
            (Some((color, _)), ..) => Some(color),
            (None, Some(_), _) if is_chosen => Some(CHOSEN_EDGE),
            (None, Some(_), _) => Some(PEN),
            (None, None, soft) => soft.map(|(color, _)| color),
        };
        let step = whole_pixels(scale);
        let shorter = (whole.right - whole.left).min(whole.bottom - whole.top);
        let is_small = real(shorter) < SMALL * scale;
        // Without room outside, the lines cross inside.
        let is_tight = whole.left <= rect.left || whole.top <= rect.top;
        let area = match (pen.is_some(), is_tight && !is_small) {
            (false, _) => whole,
            (true, true) => inset(whole, 2 * step),
            // The last line of a card goes where a shadow would be: what lies on the card may
            // reach down to its edge.
            (true, false) if real(shorter) > CARD * scale => RECT {
                bottom: whole.bottom + step,
                ..inset(whole, step)
            },
            (true, false) => inset(whole, step),
        };
        let is_near = surface.lift.is_some_and(|l| l.strength > 0.4);
        let thick = surface.border.map_or(1.0, |(_, t)| real(t) / scale);
        let width = WIDTH * scale * thick.max(if is_near || is_chosen { 1.3 } else { 1.0 });
        // Things of the same size may look the same; the next ones differ.
        let (w, h) = (area.right - area.left, area.bottom - area.top);
        let seed = w.unsigned_abs() * 31 + h.unsigned_abs();
        let calm = if is_small { 0.3 } else { 1.0 };
        let strokes = pen.map_or_else(Vec::new, |_| {
            strokes_around(area, (scale, calm), width, seed)
        });
        Self {
            area,
            fill: surface.fill,
            pen: pen.unwrap_or(PEN),
            strokes,
            is_hatched: is_chosen && !is_small,
            scale,
            seed,
            is_dashed,
        }
    }

    /// Color of a pixel when this lies over `below`.
    fn over(&self, below: COLORREF, x: i32, y: i32) -> COLORREF {
        let a = self.area;
        let is_inside = (a.left..a.right).contains(&x) && (a.top..a.bottom).contains(&y);
        // From the corner: the same picture wherever the surface is.
        let (x, y) = (real(x - a.left) + 0.5, real(y - a.top) + 0.5);
        let mut color = if is_inside { self.fill } else { below };
        if is_inside && self.is_hatched {
            color = mix(color, HATCH, self.hatching(x, y) * HATCH_STRENGTH);
        }
        for stroke in &self.strokes {
            let cover = stroke.covers(x, y);
            if cover > 0.0 {
                let rough = grain(x * 0.8, y * 0.8, self.seed) * 0.55 + 0.6;
                let along = if stroke.is_across { x } else { y };
                let gap = self.is_dashed && (along / (5.0 * self.scale)) % 2.0 > 1.1;
                let share = if gap { 0.0 } else { cover * rough.min(1.0) };
                color = mix(color, self.pen, share);
            }
        }
        color
    }

    /// Strokes from the lower left to the upper right, from 0 to 1.
    #[allow(clippy::cast_possible_truncation, reason = "places on a screen")]
    fn hatching(&self, x: f32, y: f32) -> f32 {
        let step = HATCH_STEP * self.scale;
        let place = (x + y * 0.6) / step;
        let number = place.floor();
        let middle = 0.35 + speck(number as i32, 0, self.seed) * 0.3;
        let from_middle = (place - number - middle).abs() * step;
        let line = (0.85 * self.scale + 0.5 - from_middle).clamp(0.0, 1.0);
        line * (0.6 + 0.4 * grain(x * 0.5, y * 0.5, self.seed + 1))
    }

    /// Where pixels are calculated one by one.
    fn fine_parts(&self) -> Vec<RECT> {
        if self.is_hatched {
            let more = whole_pixels((PAST + 1.0) * self.scale);
            return vec![inset(self.area, -more)];
        }
        let widest = self.strokes.iter().map(|s| s.width).fold(0.0, f32::max);
        let near = whole_pixels(widest / 2.0 + (BOW + 1.0) * self.scale);
        let far = whole_pixels((PAST + 1.0) * self.scale);
        let a = self.area;
        let part = |left, top, right, bottom| RECT {
            left,
            top,
            right,
            bottom,
        };
        if self.strokes.is_empty() {
            return Vec::new();
        }
        vec![
            part(a.left - far, a.top - near, a.right + far, a.top + near),
            part(
                a.left - far,
                a.bottom - near,
                a.right + far,
                a.bottom + near,
            ),
            part(a.left - near, a.top - far, a.left + near, a.bottom + far),
            part(a.right - near, a.top - far, a.right + near, a.bottom + far),
        ]
    }
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "lengths of a few pixels on a screen"
)]
fn whole_pixels(length: f32) -> i32 {
    length.ceil() as i32
}

/// The lines around `area`, each drawn twice; places count from its upper left corner.
/// `calm`: less than 1 for lines that are straighter and end closer to the corners.
fn strokes_around(area: RECT, (scale, calm): (f32, f32), width: f32, seed: u32) -> Vec<Stroke> {
    let (bow, past) = (BOW * scale * calm, PAST * scale * calm);
    let right = real(area.right - area.left);
    let bottom = real(area.bottom - area.top);
    let sides = [
        ((0.0, 0.0), right, true),
        ((0.0, bottom), right, true),
        ((0.0, 0.0), bottom, false),
        ((right, 0.0), bottom, false),
    ];
    let mut strokes = Vec::with_capacity(8);
    for (pass, share, strength) in [(0, 1.0, 1.0), (1, 0.6, 0.45)] {
        for (side, (from, length, is_across)) in (0..).zip(sides) {
            let any = |what| speck(what, side + pass * 4, seed);
            strokes.push(Stroke {
                from,
                length,
                is_across,
                bow: (any(0) * 2.0 - 1.0) * bow,
                past: (past * (0.4 + 0.6 * any(1)), past * (0.4 + 0.6 * any(2))),
                width: width * share,
                strength,
            });
        }
    }
    strokes
}

/// Paints `rect`: the surfaces, one over the other, on `around`.
pub(super) fn paint(dc: HDC, rect: RECT, around: COLORREF, surfaces: &[Surface]) {
    let drawn: Vec<_> = surfaces.iter().map(|s| Drawn::of(s, rect, false)).collect();
    paint_drawn(dc, rect, around, &drawn);
}

/// The same for one surface with a broken line around it.
pub(super) fn paint_dashed(dc: HDC, rect: RECT, around: COLORREF, surface: &Surface) {
    paint_drawn(dc, rect, around, &[Drawn::of(surface, rect, true)]);
}

fn paint_drawn(dc: HDC, rect: RECT, around: COLORREF, drawn: &[Drawn]) {
    let within = |part: RECT| RECT {
        left: part.left.max(rect.left),
        top: part.top.max(rect.top),
        right: part.right.min(rect.right),
        bottom: part.bottom.min(rect.bottom),
    };
    if rect.right <= rect.left || rect.bottom <= rect.top {
        return;
    }
    fill(dc, rect, around);
    for one in drawn {
        let area = within(one.area);
        if area.right > area.left && area.bottom > area.top {
            fill(dc, area, one.fill);
        }
    }
    for part in drawn.iter().flat_map(Drawn::fine_parts).map(within) {
        put(dc, part, |x, y| {
            drawn.iter().fold(around, |below, d| d.over(below, x, y))
        });
    }
}

/// Gives every pixel of `part` its color, all in one call: one call for each takes many times
/// as long. The memory is only needed for that call.
fn put(dc: HDC, part: RECT, color: impl Fn(i32, i32) -> COLORREF) {
    let (width, height) = (part.right - part.left, part.bottom - part.top);
    let (Ok(across), Ok(down)) = (u32::try_from(width), u32::try_from(height)) else {
        return;
    };
    if across == 0 || down == 0 {
        return;
    }
    let mut pixels = Vec::with_capacity(across as usize * down as usize);
    for y in part.top..part.bottom {
        for x in part.left..part.right {
            // Pictures in memory have red and blue the other way round.
            pixels.push(color(x, y).swap_bytes() >> 8);
        }
    }
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: u32::try_from(size_of::<BITMAPINFOHEADER>()).unwrap_or(0),
            biWidth: width,
            // Negative: the first row is the upper one.
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..BITMAPINFOHEADER::default()
        },
        ..BITMAPINFO::default()
    };
    // SAFETY: `pixels` holds exactly `across` × `down` pixels of 32 bits, as `info` says, and
    // both are only read during the call.
    unsafe {
        SetDIBitsToDevice(
            dc,
            part.left,
            part.top,
            across,
            down,
            0,
            0,
            0,
            down,
            pixels.as_ptr().cast(),
            &info,
            DIB_RGB_COLORS,
        )
    };
}

#[cfg(test)]
#[path = "pencil_tests.rs"]
mod tests;
