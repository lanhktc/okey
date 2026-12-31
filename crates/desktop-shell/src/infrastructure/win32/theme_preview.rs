//! The values of the choice between looks: a small widget as it looks in each, and its name.
//!
//! AI-DLC: unit=desktop-shell story=US-desktop-shell-ui-style

use windows_sys::Win32::Foundation::{COLORREF, RECT};
use windows_sys::Win32::Graphics::Gdi::{DT_SINGLELINE, DT_VCENTER, HDC};

use super::ground::{raised, resting, scale_of, without_shadow};
use super::{BESIDE_ICON, Button, Fonts, ICON, RADIUS, icon};
use crate::domain::ui_style::UiStyle;
use crate::infrastructure::win32::controls::text_width;
use crate::infrastructure::win32::paint::{Colors, draw_icon, draw_text, fill, frame, inset};
use crate::infrastructure::win32::pencil;
use crate::infrastructure::win32::surface::{self, Shape, Surface};

// Lengths at 96 DPI.
/// Room of the name below the picture.
const NAME: i32 = 30;
const AROUND_PICTURE: i32 = 11;
/// Between the parts of the small widget.
const GAP: i32 = 5;
const SMALL_BUTTON: i32 = 13;

impl Button {
    /// Paints this value: the picture of `style`, the name, and whether it is chosen.
    pub(super) fn paint_preview(&self, dc: HDC, rect: RECT, style: UiStyle, fonts: &Fonts) {
        let colors = Colors::now();
        let s = |length| fonts.bold.scale(length);
        let state = self.state;
        let scale = scale_of(&fonts.bold);
        let place = without_shadow(rect, s);
        let block = Surface {
            shape: Shape::of(place, s(RADIUS)),
            fill: if state.pressed {
                colors.lit
            } else {
                colors.paper
            },
            border: state.on.then_some((colors.accent, s(2))),
            lift: Some(if state.hot {
                raised(scale)
            } else {
                resting(scale)
            }),
        };
        surface::paint(dc, rect, self.ground, s(RADIUS + 6), &[block]);
        let picture = RECT {
            left: place.left + s(AROUND_PICTURE),
            top: place.top + s(AROUND_PICTURE),
            right: place.right - s(AROUND_PICTURE),
            bottom: place.bottom - s(NAME),
        };
        draw_small_widget(dc, picture, block.fill, style, s);
        let name = RECT {
            top: picture.bottom,
            bottom: place.bottom - s(2),
            ..place
        };
        self.draw_name(dc, name, fonts);
        if state.focus {
            frame(dc, inset(place, s(4)), colors.ink);
        }
    }

    /// The chosen one has a check mark and bold letters.
    fn draw_name(&self, dc: HDC, place: RECT, fonts: &Fonts) {
        let colors = Colors::now();
        let s = |length| fonts.bold.scale(length);
        let (font, ink) = if self.state.on {
            (fonts.bold.handle(), colors.accent)
        } else {
            (self.normal, colors.ink)
        };
        let check = fonts.icons.as_ref().filter(|_| self.state.on);
        let room = check.map_or(0, |_| s(ICON + BESIDE_ICON));
        let width = room + text_width(dc, font, &self.text);
        let left = place.left + (place.right - place.left - width) / 2;
        if let Some(icons) = check {
            let place = RECT {
                left,
                right: left + s(ICON),
                ..place
            };
            draw_icon(dc, icon::CHECK, place, (icons.handle(), ink));
        }
        let place = RECT {
            left: left + room,
            ..place
        };
        let format = DT_SINGLELINE | DT_VCENTER;
        draw_text(dc, &self.text, place, (font, ink), format);
    }
}

/// Three buttons, the first one chosen, and the board below them.
fn draw_small_widget(
    dc: HDC,
    rect: RECT,
    around: COLORREF,
    style: UiStyle,
    s: impl Fn(i32) -> i32,
) {
    let colors = Colors::of_style(style);
    let part = |rect, fill, around| {
        let surface = Surface {
            shape: Shape::of(rect, s(3)),
            fill,
            border: (style == UiStyle::Pencil).then_some((colors.line, s(1).max(1))),
            lift: None,
        };
        match style {
            UiStyle::Standard => surface::paint_round(dc, rect, around, s(5), &[surface]),
            UiStyle::Pencil => pencil::paint(dc, rect, around, &[surface]),
        }
    };
    match style {
        UiStyle::Standard => {
            let ground = Surface {
                shape: Shape::of(rect, s(4)),
                fill: colors.track,
                border: None,
                lift: None,
            };
            surface::paint_round(dc, rect, around, s(6), &[ground]);
        }
        UiStyle::Pencil => fill(dc, rect, colors.face),
    }
    let ground = match style {
        UiStyle::Standard => colors.track,
        UiStyle::Pencil => colors.face,
    };
    let inside = inset(rect, s(GAP));
    let width = (inside.right - inside.left - 2 * s(GAP - 1)) / 3;
    for (i, fill) in [colors.chosen, colors.paper, colors.paper]
        .into_iter()
        .enumerate()
    {
        let left = inside.left + i32::try_from(i).unwrap_or(0) * (width + s(GAP - 1));
        let button = RECT {
            left,
            right: left + width,
            bottom: inside.top + s(SMALL_BUTTON),
            ..inside
        };
        part(button, fill, ground);
    }
    let board = RECT {
        top: inside.top + s(SMALL_BUTTON + GAP - 1),
        ..inside
    };
    part(board, colors.paper, ground);
}
