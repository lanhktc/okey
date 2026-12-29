//! The ground of a window and the frames on it. Texts and lists have no edge of their own: the
//! window draws a round one around them, so they stay the standard controls of Windows.

use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{HDC, InvalidateRect, RectVisible};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect;

use super::{ButtonLook, Fonts, INNER_RADIUS, Look, RADIUS, Theme, inner_of};
use crate::infrastructure::win32::controls::{Area, Font, is_enabled, place};
use crate::infrastructure::win32::paint::{Colors, fill};
use crate::infrastructure::win32::surface::{self, Lift, Shape, Surface};

/// Room a control keeps around what is seen of it, for its shadow: at the sides, above, below.
const SHADOW_ROOM: (i32, i32, i32) = (2, 1, 3);

/// Frame around a text or a list. The control itself has none: the window draws it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum FieldLook {
    /// To type into.
    Input,
    /// To read and copy only.
    ReadOnly,
    /// A list: a surface with a shadow.
    Card,
    /// A white card with other controls on it, frames and all; `true` while something is
    /// dragged over it.
    Ground(bool),
}

impl FieldLook {
    fn is_ground(self) -> bool {
        matches!(self, Self::Ground(_))
    }
}

/// What is in a frame, which decides the room around it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum Inside {
    /// One line, in the middle.
    Line,
    /// Several lines.
    Text,
    /// Entries that go nearly to the edge.
    List,
}

#[cfg(test)]
thread_local! {
    /// How often a ground was drawn on this thread.
    pub(in super::super) static GROUNDS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

impl Theme {
    /// Draws the ground again where a frame is or was.
    fn redraw(&self, frame: RECT) {
        let area = with_shadow(frame, (true, true), |l| self.font.scale(l));
        // SAFETY: valid window; `area` is read during the call.
        unsafe { InvalidateRect(self.window, &area, 1) };
    }

    /// Puts a button where it is seen at `area`; the control is larger by its shadow.
    pub(in super::super) fn place_button(&self, control: HWND, area: Area, look: ButtonLook) {
        let area = with_shadow(rect_of(area), look.ends(), |l| self.font.scale(l));
        place(control, area_of(area));
    }

    /// The same for the board, and for a group around buttons.
    pub(in super::super) fn place_board(&self, control: HWND, area: Area) {
        let area = with_shadow(rect_of(area), (true, true), |l| self.font.scale(l));
        place(control, area_of(area));
    }

    /// Puts a text or a list into a frame at `area`.
    pub(in super::super) fn place_field(
        &self,
        control: HWND,
        area: Area,
        look: FieldLook,
        inside: Inside,
    ) {
        let s = |length| self.font.scale(length);
        let (left, right, above) = match inside {
            Inside::Line => {
                let line = self.font.label_size(self.window, &'0'.to_string()).1;
                (s(7), s(5), ((area.height - line) / 2).max(s(1)))
            }
            Inside::Text => (s(7), s(3), s(5)),
            Inside::List => (s(3), s(3), s(3)),
        };
        place(
            control,
            Area {
                x: area.x + left,
                y: area.y + above,
                width: (area.width - left - right).max(0),
                height: (area.height - 2 * above).max(0),
            },
        );
        self.inner
            .looks
            .borrow_mut()
            .entry(control)
            .or_insert(Look::Field(look));
        self.set_frame(control, rect_of(area), look);
    }

    /// Draws a white card at `area`; the group `control` lies around what is on it.
    pub(in super::super) fn place_ground(&self, control: HWND, area: Area, lit: bool) {
        place(control, area);
        self.set_frame(control, rect_of(area), FieldLook::Ground(lit));
    }

    fn set_frame(&self, control: HWND, frame: RECT, look: FieldLook) {
        let mut frames = self.inner.frames.borrow_mut();
        let old = frames.insert(control, (frame, look));
        drop(frames);
        let is_same = old.is_some_and(|(o, l)| l == look && area_of(o) == area_of(frame));
        if !is_same {
            if let Some((old, _)) = old {
                self.redraw(old);
            }
            self.redraw(frame);
        }
    }

    /// Forgets the frame of a control that is being destroyed or hidden.
    pub(in super::super) fn remove_frame(&self, control: HWND) {
        let frame = self.inner.frames.borrow_mut().remove(&control);
        if let Some((frame, _)) = frame {
            self.redraw(frame);
        }
    }
}

fn rect_of(area: Area) -> RECT {
    RECT {
        left: area.x,
        top: area.y,
        right: area.x + area.width,
        bottom: area.y + area.height,
    }
}

fn area_of(rect: RECT) -> Area {
    Area {
        x: rect.left,
        y: rect.top,
        width: rect.right - rect.left,
        height: rect.bottom - rect.top,
    }
}

/// What is seen at `rect` together with its shadow, on the sides where it ends.
fn with_shadow(rect: RECT, ends: (bool, bool), s: impl Fn(i32) -> i32) -> RECT {
    let (side, above, below) = SHADOW_ROOM;
    RECT {
        left: rect.left - if ends.0 { s(side) } else { 0 },
        top: rect.top - s(above),
        right: rect.right + if ends.1 { s(side) } else { 0 },
        bottom: rect.bottom + s(below),
    }
}

/// The way back.
pub(super) fn without_shadow(rect: RECT, ends: (bool, bool), s: impl Fn(i32) -> i32) -> RECT {
    let (side, above, below) = SHADOW_ROOM;
    RECT {
        left: rect.left + if ends.0 { s(side) } else { 0 },
        top: rect.top + s(above),
        right: rect.right - if ends.1 { s(side) } else { 0 },
        bottom: rect.bottom - s(below),
    }
}

/// Shadow of a surface at rest, scaled by `scale`. It ends inside of [`SHADOW_ROOM`].
pub(super) fn resting(scale: f32) -> Lift {
    Lift {
        down: scale,
        blur: 2.0 * scale,
        strength: 0.30,
    }
}

/// Under the mouse it seems to come nearer.
pub(super) fn raised(scale: f32) -> Lift {
    Lift {
        strength: 0.55,
        ..resting(scale)
    }
}

/// Pixels for one length at 96 DPI.
#[allow(clippy::cast_precision_loss, reason = "a small number")]
pub(super) fn scale_of(font: &Font) -> f32 {
    font.dpi() as f32 / 96.0
}

/// A white surface: with a shadow, or in high contrast with an edge.
pub(super) fn card(rect: RECT, colors: Colors, fonts: &Fonts, lift: Lift) -> Surface {
    let s = |length| fonts.bold.scale(length);
    Surface {
        shape: Shape::of(rect, s(RADIUS)),
        fill: colors.paper,
        border: (!colors.shadows).then_some((colors.line, s(1).max(1))),
        lift: colors.shadows.then_some(lift),
    }
}

/// `WM_ERASEBKGND` of a window with a theme: its ground, and the frames of what lies on it.
/// `false`: Windows does it.
pub(in super::super) fn draws_ground(window: HWND, dc: WPARAM) -> bool {
    let Some(inner) = inner_of(window) else {
        return false;
    };
    #[cfg(test)]
    GROUNDS.set(GROUNDS.get() + 1);
    let (dc, colors) = (dc as HDC, Colors::now());
    let mut client = RECT::default();
    // SAFETY: `client` is valid for writes.
    unsafe { GetClientRect(window, &mut client) };
    fill(dc, client, colors.face);
    let (fonts, frames) = (inner.fonts.borrow(), inner.frames.borrow());
    let s = |length| fonts.bold.scale(length);
    // First the cards, then what lies on them.
    let on_paper = inner.on_paper.borrow();
    let mut all: Vec<_> = frames.iter().collect();
    all.sort_by_key(|(_, (_, look))| !look.is_ground());
    for (control, (rect, look)) in all {
        let edge = |color, inside| Surface {
            shape: Shape::of(*rect, s(INNER_RADIUS)),
            fill: inside,
            border: Some((color, s(1).max(1))),
            lift: None,
        };
        let surface = match look {
            FieldLook::Input => edge(colors.line, colors.paper),
            FieldLook::ReadOnly => edge(colors.soft, colors.face),
            FieldLook::Card | FieldLook::Ground(false) => {
                card(*rect, colors, &fonts, resting(scale_of(&fonts.bold)))
            }
            FieldLook::Ground(true) => Surface {
                border: Some((colors.accent, s(3))),
                ..card(*rect, colors, &fonts, resting(scale_of(&fonts.bold)))
            },
        };
        let whole = with_shadow(*rect, (true, true), s);
        // WHY: a button that is painted asks for the ground below it, and a frame elsewhere
        // costs thousands of pixels each time.
        // SAFETY: valid device context; `whole` is read during the call.
        if unsafe { RectVisible(dc, &whole) } == 0 {
            continue;
        }
        let is_on_card = !look.is_ground() && on_paper.contains(control);
        let around = if is_on_card {
            colors.paper
        } else {
            colors.face
        };
        surface::paint(dc, whole, around, s(RADIUS + 6), &[surface]);
    }
    true
}

/// `WM_LBUTTONDOWN` of a window with a theme: a click between a frame and what is in it means
/// what is in it. `false`: the click was somewhere else.
pub(in super::super) fn frame_clicked(window: HWND, point: LPARAM) -> bool {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "two signed 16-bit coordinates, as documented"
    )]
    let (x, y) = (i32::from(point as i16), i32::from((point >> 16) as i16));
    let clicked = inner_of(window).and_then(|inner| {
        let frames = inner.frames.borrow();
        let is_here = |r: &RECT| (r.left..r.right).contains(&x) && (r.top..r.bottom).contains(&y);
        let mut here = frames
            .iter()
            .filter(|(_, (rect, look))| !look.is_ground() && is_here(rect));
        here.next().map(|(control, _)| *control)
    });
    // Not while the frames are in use: the keyboard moving on sends messages.
    let clicked = clicked.filter(|c| is_enabled(*c));
    if let Some(control) = clicked {
        // SAFETY: control of a window of this thread; a stale one only makes the call fail.
        unsafe { SetFocus(control) };
    }
    clicked.is_some()
}
