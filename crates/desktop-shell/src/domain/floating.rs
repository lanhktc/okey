//! The floating button: whether it shows and where (`FloatingButtonVisibilityPolicy`,
//! `ButtonPosition`). Lengths are pixels of the virtual desktop.

/// Side of the button at 96 DPI.
pub const BUTTON_SIDE: i32 = 44;
/// Height of the label under the button, at 96 DPI.
pub const LABEL_HEIGHT: i32 = 16;
/// How far the label reaches below the button, at 96 DPI. It covers only the edge of the disc,
/// so the sign in it keeps its size.
const LABEL_OVERHANG: i32 = 10;
/// Distance of the default place from the corner, at 96 DPI.
const MARGIN: i32 = 24;
/// Relative positions run from 0 to this value.
pub const SCALE: u16 = 10_000;

/// Options of the button, part of the user settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FloatingButtonOptions {
    /// On by default.
    pub enabled: bool,
    /// Where the user dragged it; `None`: the default place.
    pub position: Option<ButtonPosition>,
    /// `HIDE_HOTKEY` puts the button and the widget away and brings them back.
    pub hide_hotkey: bool,
}

impl Default for FloatingButtonOptions {
    fn default() -> Self {
        Self {
            enabled: true,
            position: None,
            hide_hotkey: true,
        }
    }
}

/// A place that survives another resolution or scale: a screen and a ratio inside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ButtonPosition {
    /// Number of the screen, in the order Windows lists them.
    pub screen: u16,
    /// 0 (left) to [`SCALE`] (right).
    pub x: u16,
    /// 0 (top) to [`SCALE`] (bottom).
    pub y: u16,
}

/// A screen: the area without the taskbar, and its scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Screen {
    /// Left edge.
    pub left: i32,
    /// Top edge.
    pub top: i32,
    /// Right edge.
    pub right: i32,
    /// Bottom edge.
    pub bottom: i32,
    /// 96 is 100 %.
    pub dpi: u32,
}

impl Screen {
    /// Pixels on this screen for a length given at 96 DPI.
    pub fn scale(&self, length: i32) -> i32 {
        let dpi = i32::try_from(self.dpi.clamp(48, 960)).unwrap_or(96);
        length * dpi / 96
    }

    /// Largest left and top edge the button may have here.
    fn room(&self) -> (i32, i32) {
        let side = self.scale(BUTTON_SIDE);
        (
            (self.right - side).max(self.left),
            (self.bottom - side).max(self.top),
        )
    }

    fn distance_to(&self, (x, y): (i32, i32)) -> i64 {
        let gap = |v: i32, low: i32, high: i32| {
            let (v, low, high) = (i64::from(v), i64::from(low), i64::from(high));
            (low - v).max(v - high).max(0)
        };
        gap(x, self.left, self.right) + gap(y, self.top, self.bottom)
    }
}

/// Upper left corner and side of the button in pixels. Always inside a screen: an unknown
/// screen falls back to the first one. `None` without any screen.
pub fn place_button(
    position: Option<ButtonPosition>,
    screens: &[Screen],
) -> Option<(i32, i32, i32)> {
    place_labelled(position, screens, false).map(|p| (p.x, p.y, p.side))
}

/// Where the button and its label are, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ButtonPlace {
    /// Left edge.
    pub x: i32,
    /// Top edge.
    pub y: i32,
    /// Side of the button.
    pub side: i32,
    /// Room below it for the label; 0 without one.
    pub overhang: i32,
    /// Scale of the screen it is on.
    pub dpi: u32,
}

impl ButtonPlace {
    /// Height of the button with its label.
    pub fn height(&self) -> i32 {
        self.side + self.overhang
    }
}

/// Like [`place_button`], with room for a label. The button stays where it is without a label,
/// unless the label would leave the screen at the lower edge.
pub fn place_labelled(
    position: Option<ButtonPosition>,
    screens: &[Screen],
    has_label: bool,
) -> Option<ButtonPlace> {
    let first = screens.first()?;
    let known = position.and_then(|p| Some((p, screens.get(usize::from(p.screen))?)));
    let (screen, x, y) = match known {
        Some((p, s)) => {
            let (max_x, max_y) = s.room();
            (s, along(p.x, s.left, max_x), along(p.y, s.top, max_y))
        }
        None => {
            let (max_x, max_y) = first.room();
            let margin = first.scale(MARGIN);
            (
                first,
                (max_x - margin).max(first.left),
                (max_y - margin).max(first.top),
            )
        }
    };
    let side = screen.scale(BUTTON_SIDE);
    let overhang = if has_label {
        screen.scale(LABEL_OVERHANG)
    } else {
        0
    };
    Some(ButtonPlace {
        x,
        y: y.min(screen.bottom - side - overhang).max(screen.top),
        side,
        overhang,
        dpi: screen.dpi,
    })
}

/// The value `ratio` of the way from `low` to `high`.
fn along(ratio: u16, low: i32, high: i32) -> i32 {
    let ratio = i64::from(ratio.min(SCALE));
    let scale = i64::from(SCALE);
    let offset = ((i64::from(high) - i64::from(low)) * ratio + scale / 2) / scale;
    low + i32::try_from(offset).unwrap_or(0)
}

/// How far `value` is on the way from `low` to `high`.
fn ratio(value: i32, low: i32, high: i32) -> u16 {
    if high <= low {
        return 0;
    }
    let span = i64::from(high) - i64::from(low);
    let done = (i64::from(value) - i64::from(low)).clamp(0, span);
    // Rounded, so that the same pixel comes back.
    u16::try_from((done * i64::from(SCALE) + span / 2) / span).unwrap_or(SCALE)
}

/// The position to remember for a button dropped with its corner at `corner`.
pub fn position_of(corner: (i32, i32), screens: &[Screen]) -> Option<ButtonPosition> {
    let (index, screen) = screens.iter().enumerate().min_by_key(|(_, s)| {
        let half = s.scale(BUTTON_SIDE) / 2;
        s.distance_to((corner.0.saturating_add(half), corner.1.saturating_add(half)))
    })?;
    let (max_x, max_y) = screen.room();
    Some(ButtonPosition {
        screen: u16::try_from(index).ok()?,
        x: ratio(corner.0, screen.left, max_x),
        y: ratio(corner.1, screen.top, max_y),
    })
}

/// Area of a window, or of a screen without its taskbar, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Block {
    /// Left edge.
    pub left: i32,
    /// Top edge.
    pub top: i32,
    /// Right edge.
    pub right: i32,
    /// Bottom edge.
    pub bottom: i32,
}

/// How far each of `blocks` (the widget and the button, or one of them) has to move, right and
/// down, to be inside `area` after a drag: the same way for all,
/// so that they stay side by side. Where they are too large for that together, each moves for
/// itself; what is larger than `area` alone begins at its upper left corner.
pub fn shifts_inside(blocks: &[Block], area: Block) -> Vec<(i32, i32)> {
    let across: Vec<_> = blocks.iter().map(|b| (b.left, b.right)).collect();
    let down: Vec<_> = blocks.iter().map(|b| (b.top, b.bottom)).collect();
    let across = shifts_along(&across, (area.left, area.right));
    let down = shifts_along(&down, (area.top, area.bottom));
    across.into_iter().zip(down).collect()
}

/// The same along one axis; every pair is where something begins and ends.
fn shifts_along(spans: &[(i32, i32)], (low, high): (i32, i32)) -> Vec<i32> {
    let back = |(from, to): (i32, i32)| {
        let over = to.saturating_sub(high).max(0);
        // Its beginning counts more than its end.
        let from = from.saturating_sub(over);
        low.saturating_sub(from).max(0).saturating_sub(over)
    };
    let from = spans.iter().map(|s| s.0).min().unwrap_or(low);
    let to = spans.iter().map(|s| s.1).max().unwrap_or(low);
    let fit_together = i64::from(to) - i64::from(from) <= i64::from(high) - i64::from(low);
    let together = back((from, to));
    spans
        .iter()
        .map(|s| if fit_together { together } else { back(*s) })
        .collect()
}

/// Whether the button shows: switched on and nothing covers the whole screen.
pub fn button_visible(options: FloatingButtonOptions, full_screen_app: bool) -> bool {
    options.enabled && !full_screen_app
}

#[cfg(test)]
mod tests {
    use super::*;

    const HD: Screen = Screen {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
        dpi: 96,
    };
    const LEFT_4K: Screen = Screen {
        left: -3840,
        top: -200,
        right: 0,
        bottom: 1900,
        dpi: 192,
    };

    fn inside(place: (i32, i32, i32), s: Screen) -> bool {
        let (x, y, side) = place;
        x >= s.left && y >= s.top && x + side <= s.right && y + side <= s.bottom
    }

    #[test]
    fn the_default_place_is_the_lower_right_corner_of_the_first_screen() {
        assert_eq!(place_button(None, &[HD, LEFT_4K]), Some((1852, 972, 44)));
        assert_eq!(place_button(None, &[]), None);
        assert_eq!(position_of((0, 0), &[]), None);
    }

    #[test]
    fn a_dragged_button_comes_back_to_the_same_pixel() {
        let screens = [HD, LEFT_4K];
        for corner in [
            (0, 0),
            (1876, 996),
            (333, 777),
            (-3840, -200),
            (-88, 1812),
            (-2000, 555),
        ] {
            let p = position_of(corner, &screens).unwrap();
            let (x, y, _) = place_button(Some(p), &screens).unwrap();
            assert!(
                (x - corner.0).abs() <= 1 && (y - corner.1).abs() <= 1,
                "{corner:?} → {x},{y}"
            );
        }
    }

    #[test]
    fn it_stays_visible_when_dropped_outside_or_when_the_screen_changes() {
        let screens = [HD, LEFT_4K];
        for corner in [(5000, 5000), (-9000, 0), (1919, 1039), (i32::MAX, i32::MIN)] {
            let p = position_of(corner, &screens).unwrap();
            let place = place_button(Some(p), &screens).unwrap();
            let screen = screens[usize::from(p.screen)];
            assert!(inside(place, screen), "{corner:?} → {place:?}");
        }
        let p = position_of((-88, 1812), &screens);
        // The second screen was unplugged; later the resolution of the first one shrinks.
        assert!(inside(place_button(p, &[HD]).unwrap(), HD));
        let small = Screen {
            right: 800,
            bottom: 560,
            dpi: 144,
            ..HD
        };
        let corner = position_of((1876, 996), &[HD]);
        assert_eq!(place_button(corner, &[small]), Some((734, 494, 66)));
        // A screen smaller than the button does not make the arithmetic fail.
        let tiny = Screen {
            right: 10,
            bottom: 10,
            ..HD
        };
        assert_eq!(place_button(corner, &[tiny]), Some((0, 0, 44)));
        assert_eq!(position_of((5, 5), &[tiny]).unwrap().x, 0);
    }

    #[test]
    fn it_shows_only_when_switched_on_and_nothing_is_full_screen() {
        let on = FloatingButtonOptions::default();
        let off = FloatingButtonOptions {
            enabled: false,
            ..on
        };
        assert!(button_visible(on, false));
        assert!(!button_visible(on, true) && !button_visible(off, false));
    }
}
