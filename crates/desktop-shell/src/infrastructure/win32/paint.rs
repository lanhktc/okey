//! Drawing with nothing but the drawing functions of Windows (GDI): boxes with smooth round
//! corners, texts, icons. No object is created, so nothing can be left behind.

use windows_sys::Win32::Foundation::{COLORREF, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    DC_BRUSH, DRAW_TEXT_FORMAT, DT_CENTER, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DrawTextW,
    FillRect, FrameRect, GetStockObject, GetSysColor, HBRUSH, HDC, HFONT, SelectObject, SetBkColor,
    SetBkMode, SetDCBrushColor, SetPixelV, SetTextColor, TRANSPARENT,
};
use windows_sys::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETHIGHCONTRAST, SystemParametersInfoW};

use std::cell::Cell;

use super::surface::Lift;
use super::{pencil, wide};
use crate::domain::ui_style::UiStyle;

thread_local! {
    /// The look the user chose, for every window of this thread.
    ///
    /// WHY not asked from the host: Windows can ask for painting while the host is busy.
    static STYLE: Cell<UiStyle> = const { Cell::new(UiStyle::Standard) };
}

/// From now on this thread paints in this style; `true` when that is another one than before.
/// What is on the screen has to be painted again by the caller.
pub(super) fn use_style(style: UiStyle) -> bool {
    STYLE.replace(style) != style
}

/// The style in effect: high contrast of Windows goes before what the user chose in OKey.
pub(super) fn style_now() -> UiStyle {
    if is_high_contrast() {
        UiStyle::Standard
    } else {
        STYLE.get()
    }
}

/// Points looked at in each direction of a pixel on a round corner.
const SAMPLES: i32 = 4;

/// A color from its parts.
pub(super) const fn rgb(red: u8, green: u8, blue: u8) -> COLORREF {
    // Widening only: `From` is not available in a constant.
    red as u32 | (green as u32) << 8 | (blue as u32) << 16
}

/// How a surface stands out from what is below it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Depth {
    /// By a color of its own; a card is white with a thin edge.
    Flat,
    /// By a pencil line.
    Drawn,
    /// By an edge as strong as text.
    Strong,
}

/// Colors of the interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Colors {
    /// Background of windows.
    pub(super) face: COLORREF,
    /// Background of lists and buttons.
    pub(super) paper: COLORREF,
    /// Background of a button under the mouse, and of the board while something is dragged.
    pub(super) lit: COLORREF,
    /// Text.
    pub(super) ink: COLORREF,
    /// Text of less weight on [`Self::paper`].
    pub(super) quiet: COLORREF,
    /// Text of less weight on [`Self::face`].
    pub(super) on_face: COLORREF,
    /// Text of what cannot be used now.
    pub(super) off: COLORREF,
    /// Edge of what is typed into or checked: it is all that tells the place, so it stands out.
    pub(super) line: COLORREF,
    /// Edge that only decorates.
    pub(super) soft: COLORREF,
    /// Background of a button on a card under the mouse, and of the bar of a countdown.
    pub(super) track: COLORREF,
    /// How surfaces stand out from what is below them.
    pub(super) depth: Depth,
    /// Background of a button: at rest, under the mouse, while pressed.
    pub(super) button: [COLORREF; 3],
    /// Edge around a part that is open, and around the chosen picture.
    pub(super) open_edge: COLORREF,
    /// Background of something on a card while it is pressed.
    pub(super) held: COLORREF,
    /// Icons and what stands out as text.
    pub(super) accent: COLORREF,
    /// Background of what is chosen.
    pub(super) chosen: COLORREF,
    /// The same under the mouse.
    pub(super) chosen_hot: COLORREF,
    /// Edge of a box that is checked.
    pub(super) chosen_edge: COLORREF,
    /// The same while pressed.
    pub(super) deep: COLORREF,
    /// The same when it cannot be used now.
    pub(super) chosen_off: COLORREF,
    /// Text on all of them.
    pub(super) on_chosen: COLORREF,
    /// Sundays.
    pub(super) sunday: COLORREF,
    /// Something the user should notice, and the ground below it.
    pub(super) notice: (COLORREF, COLORREF),
}

impl Colors {
    /// `lift` in the look that draws a line around everything that lies above the rest.
    pub(super) fn lift(&self, lift: Lift) -> Option<Lift> {
        (self.depth == Depth::Drawn).then_some(lift)
    }

    /// Edge of a white card.
    pub(super) fn card_edge(&self) -> Option<COLORREF> {
        match self.depth {
            Depth::Flat => Some(self.soft),
            Depth::Drawn => None,
            Depth::Strong => Some(self.line),
        }
    }

    /// Edge of a colored block: only where colors are not enough.
    pub(super) fn block_edge(&self) -> Option<COLORREF> {
        (self.depth == Depth::Strong).then_some(self.line)
    }

    /// Colors in effect: those of the chosen look, or of the user when Windows shows high
    /// contrast.
    pub(super) fn now() -> Self {
        if is_high_contrast() {
            return Self::of(true);
        }
        Self::of_style(STYLE.get())
    }

    /// Colors of a look, also of one that is not in effect.
    pub(super) fn of_style(style: UiStyle) -> Self {
        match style {
            UiStyle::Standard => Self::of(false),
            UiStyle::Pencil => Self::of_the_pencil(),
        }
    }

    /// Light brown paper and a pencil; every text on it has a contrast of 4.5 or more.
    fn of_the_pencil() -> Self {
        let (ink, accent) = (rgb(0x2C, 0x22, 0x18), rgb(0x85, 0x55, 0x1B));
        let (paper, lit) = (rgb(0xFC, 0xF7, 0xEA), rgb(0xF8, 0xEE, 0xD6));
        let (quiet, red) = (rgb(0x64, 0x52, 0x3D), rgb(0xB0, 0x2A, 0x1C));
        Self {
            face: rgb(0xF2, 0xE8, 0xD3),
            paper,
            lit,
            ink,
            quiet,
            on_face: quiet,
            off: rgb(0x78, 0x66, 0x4F),
            line: pencil::PEN,
            soft: pencil::SOFT_PEN,
            track: rgb(0xEF, 0xDF, 0xBE),
            depth: Depth::Drawn,
            button: [paper, paper, lit],
            open_edge: accent,
            held: rgb(0xE6, 0xD2, 0xA8),
            accent,
            chosen: pencil::CHOSEN,
            chosen_hot: pencil::CHOSEN,
            chosen_edge: accent,
            deep: pencil::CHOSEN_DEEP,
            chosen_off: rgb(0xE9, 0xDC, 0xC0),
            on_chosen: ink,
            sunday: red,
            notice: (red, rgb(0xFB, 0xE9, 0xDC)),
        }
    }

    fn of(high_contrast: bool) -> Self {
        // SAFETY: plain values.
        let system = |index| unsafe { GetSysColor(index) };
        use windows_sys::Win32::Graphics::Gdi::{
            COLOR_BTNFACE, COLOR_BTNTEXT, COLOR_GRAYTEXT, COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT,
            COLOR_WINDOW, COLOR_WINDOWTEXT,
        };
        if high_contrast {
            let (paper, ink) = (system(COLOR_WINDOW), system(COLOR_WINDOWTEXT));
            let accent = system(COLOR_HIGHLIGHT);
            return Self {
                face: system(COLOR_BTNFACE),
                paper,
                lit: paper,
                ink,
                quiet: ink,
                on_face: system(COLOR_BTNTEXT),
                off: system(COLOR_GRAYTEXT),
                line: ink,
                soft: ink,
                track: paper,
                depth: Depth::Strong,
                button: [paper; 3],
                open_edge: accent,
                held: ink,
                accent,
                chosen: accent,
                chosen_hot: accent,
                chosen_edge: accent,
                deep: accent,
                chosen_off: system(COLOR_GRAYTEXT),
                on_chosen: system(COLOR_HIGHLIGHTTEXT),
                sunday: ink,
                notice: (ink, paper),
            };
        }
        Self {
            face: rgb(0xF4, 0xF7, 0xFB),
            paper: rgb(0xFF, 0xFF, 0xFF),
            lit: rgb(0xEA, 0xF1, 0xF8),
            ink: rgb(0x1F, 0x2A, 0x36),
            quiet: rgb(0x4F, 0x5E, 0x6D),
            on_face: rgb(0x4F, 0x5E, 0x6D),
            off: rgb(0x68, 0x76, 0x85),
            line: rgb(0x7B, 0x8A, 0x99),
            soft: rgb(0xD5, 0xE1, 0xEC),
            track: rgb(0xDC, 0xE7, 0xF2),
            depth: Depth::Flat,
            button: [
                rgb(0xE0, 0xEA, 0xF5),
                rgb(0xD0, 0xDF, 0xEF),
                rgb(0xC0, 0xD4, 0xE8),
            ],
            open_edge: rgb(0x5A, 0x8F, 0xC2),
            held: rgb(0xD0, 0xDF, 0xEF),
            accent: rgb(0x2B, 0x5F, 0x95),
            chosen: rgb(0xAA, 0xCB, 0xEC),
            chosen_hot: rgb(0x9C, 0xC2, 0xE8),
            chosen_edge: rgb(0x4A, 0x7F, 0xB4),
            deep: rgb(0x8D, 0xB8, 0xE3),
            chosen_off: rgb(0xD3, 0xDD, 0xE7),
            on_chosen: rgb(0x0F, 0x35, 0x57),
            sunday: rgb(0xB2, 0x3A, 0x3A),
            notice: (rgb(0xA8, 0x46, 0x08), rgb(0xFF, 0xF1, 0xE6)),
        }
    }
}

/// Whether the user asked Windows for high contrast.
pub(super) fn is_high_contrast() -> bool {
    let size = u32::try_from(size_of::<HIGHCONTRASTW>()).unwrap_or(0);
    let mut state = HIGHCONTRASTW {
        cbSize: size,
        ..HIGHCONTRASTW::default()
    };
    // SAFETY: `state` is valid for writes with `cbSize` set. On failure it stays "off".
    unsafe { SystemParametersInfoW(SPI_GETHIGHCONTRAST, size, (&raw mut state).cast(), 0) };
    state.dwFlags & HCF_HIGHCONTRASTON != 0
}

/// A brush of this color: the one Windows keeps for the device context, never deleted.
pub(super) fn brush(dc: HDC, color: COLORREF) -> HBRUSH {
    // SAFETY: plain values; a stock object.
    unsafe {
        SetDCBrushColor(dc, color);
        GetStockObject(DC_BRUSH)
    }
}

/// Fills a rectangle.
pub(super) fn fill(dc: HDC, rect: RECT, color: COLORREF) {
    // SAFETY: `rect` is read during the call.
    unsafe { FillRect(dc, &rect, brush(dc, color)) };
}

/// Draws a thin line along the inside of a rectangle.
pub(super) fn frame(dc: HDC, rect: RECT, color: COLORREF) {
    // SAFETY: `rect` is read during the call.
    unsafe { FrameRect(dc, &rect, brush(dc, color)) };
}

/// `rect` made smaller by `by` on every side.
pub(super) fn inset(rect: RECT, by: i32) -> RECT {
    RECT {
        left: rect.left + by,
        top: rect.top + by,
        right: rect.right - by,
        bottom: rect.bottom - by,
    }
}

/// A box with a border.
#[derive(Debug, Clone, Copy)]
pub(super) struct Panel {
    pub(super) fill: COLORREF,
    pub(super) border: COLORREF,
    /// What lies around it, seen beside the round corners.
    pub(super) around: COLORREF,
    pub(super) thickness: i32,
    pub(super) radius: i32,
    /// Whether the corners on the left and on the right are round.
    pub(super) round: (bool, bool),
}

/// Draws a box. The corners are smooth: each of their pixels is a mix of the colors it covers.
pub(super) fn panel(dc: HDC, rect: RECT, look: Panel) {
    fill(dc, rect, look.border);
    fill(dc, inset(rect, look.thickness), look.fill);
    for row in 0..look.radius {
        for column in 0..look.radius {
            let color = corner(column, row, look);
            let (right, bottom) = (rect.right - 1 - column, rect.bottom - 1 - row);
            let sides = [(look.round.0, rect.left + column), (look.round.1, right)];
            for (_, x) in sides.into_iter().filter(|(round, _)| *round) {
                // SAFETY: plain values; points outside are ignored.
                unsafe {
                    SetPixelV(dc, x, rect.top + row, color);
                    SetPixelV(dc, x, bottom, color);
                }
            }
        }
    }
}

/// Color of the pixel `column`, `row` of the upper left corner.
fn corner(column: i32, row: i32, look: Panel) -> COLORREF {
    // In units of half a sample, so that the middle of every sample is a whole number.
    let unit = 2 * SAMPLES;
    let square = |v: i32| i64::from(v) * i64::from(v);
    let outer = square(look.radius * unit);
    let inner = square((look.radius - look.thickness).max(0) * unit);
    let mut sums = [0_u32; 3];
    for y in 0..SAMPLES {
        for x in 0..SAMPLES {
            let from_center =
                |pixel: i32, sample: i32| (look.radius - pixel) * unit - (2 * sample + 1);
            let distance = square(from_center(column, x)) + square(from_center(row, y));
            let color = if distance > outer {
                look.around
            } else if distance > inner {
                look.border
            } else {
                look.fill
            };
            for (sum, shift) in sums.iter_mut().zip([0, 8, 16]) {
                *sum += (color >> shift) & 0xFF;
            }
        }
    }
    let count = SAMPLES.unsigned_abs() * SAMPLES.unsigned_abs();
    let [red, green, blue] = sums.map(|sum| (sum + count / 2) / count);
    red | green << 8 | blue << 16
}

/// A text as `DrawTextW` takes it, with its length.
///
/// WHY the terminator, which is not counted: Windows reads one character of an empty text too,
/// and the memory of an empty vector is not even there.
pub(super) fn for_drawing(text: &str) -> (Vec<u16>, i32) {
    let text = wide(text);
    let length = i32::try_from(text.len() - 1).unwrap_or(0);
    (text, length)
}

/// Draws a text inside `rect`.
pub(super) fn draw_text(
    dc: HDC,
    text: &str,
    mut rect: RECT,
    (font, color): (HFONT, COLORREF),
    format: DRAW_TEXT_FORMAT,
) {
    let (mut text, length) = for_drawing(text);
    // SAFETY: `text` is valid for its length and `rect` for the call; without DT_MODIFYSTRING
    // the text is only read. The previous font is selected again.
    unsafe {
        let previous = SelectObject(dc, font);
        SetTextColor(dc, color);
        SetBkMode(dc, TRANSPARENT.cast_signed());
        DrawTextW(dc, text.as_mut_ptr(), length, &mut rect, format);
        SelectObject(dc, previous);
    }
}

/// Draws an icon in the middle of `rect`.
pub(super) fn draw_icon(dc: HDC, icon: char, rect: RECT, font: (HFONT, COLORREF)) {
    let format = DT_SINGLELINE | DT_CENTER | DT_VCENTER | DT_NOPREFIX;
    draw_text(dc, icon.encode_utf8(&mut [0; 4]), rect, font, format);
}

/// Colors for the next text a standard control draws; returns the brush for its background.
pub(super) fn text_colors(dc: HDC, text: COLORREF, background: COLORREF) -> HBRUSH {
    // SAFETY: plain values.
    unsafe {
        SetTextColor(dc, text);
        SetBkColor(dc, background);
    }
    brush(dc, background)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn high_contrast_uses_only_the_colors_of_the_user() {
        // SAFETY: plain values.
        let system: Vec<_> = (0..31).map(|i| unsafe { GetSysColor(i) }).collect();
        let c = Colors::of(true);
        for color in [
            c.face,
            c.paper,
            c.lit,
            c.ink,
            c.quiet,
            c.on_face,
            c.off,
            c.line,
            c.soft,
            c.track,
            c.held,
            c.button[0],
            c.open_edge,
            c.chosen_hot,
            c.chosen_edge,
            c.accent,
            c.chosen,
            c.chosen_off,
            c.deep,
            c.on_chosen,
        ] {
            assert!(system.contains(&color), "{color:06x}");
        }
        assert_eq!(c.line, c.ink, "borders as strong as text");
        assert!(
            c.soft == c.ink && c.depth == Depth::Strong,
            "an edge around everything"
        );
    }

    #[test]
    fn a_text_is_never_without_memory() {
        let (units, length) = for_drawing("");
        assert_eq!((units.as_slice(), length), ([0].as_slice(), 0));
        assert_eq!(for_drawing("Ấ&").1, 2);
    }
}
