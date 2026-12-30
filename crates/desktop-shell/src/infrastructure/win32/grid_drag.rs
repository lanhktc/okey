//! Moving a shortcut to another place with the mouse: its picture follows the mouse, and the
//! others glide aside to leave the place where it would go. What the user sees is what the
//! drop does.

use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemInformation::GetTickCount64;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, SPI_GETCLIENTAREAANIMATION, SW_SHOWNOACTIVATE, SWP_NOACTIVATE,
    SWP_NOSIZE, SWP_NOZORDER, SetWindowPos, ShowWindow, SystemParametersInfoW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

use super::controls::Area;
use super::layered::show_pixels;
use super::wide;

/// After this many milliseconds a movement has about a third of its way left.
const PACE_MS: f32 = 55.0;
/// Nearer than this, in pixels, it has arrived.
const ARRIVED: f32 = 0.5;
/// The longest step: after a pause the shortcuts still glide instead of jumping.
const LONGEST_STEP_MS: u64 = 48;

/// The places of the board while a shortcut is being moved: they stay, the shortcuts change
/// between them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Places {
    /// Upper left corners, as the grid counts them.
    pub(super) corners: Vec<(i32, i32)>,
    /// From a corner to the middle of the picture.
    pub(super) middle: (i32, i32),
    /// From one place to the next one, across and down.
    pub(super) spacing: (i32, i32),
}

impl Places {
    /// The place nearest to a picture whose middle is at `point`. The row counts first: the
    /// empty end of a row belongs to its last place.
    pub(super) fn nearest(&self, (x, y): (i32, i32)) -> Option<usize> {
        let distance = |corner: &(i32, i32)| {
            let above = corner.1 - y;
            let below = y - (corner.1 + self.spacing.1 - 1);
            let across = (corner.0 + self.middle.0 - x).abs();
            (above.max(below).max(0), across)
        };
        let all = self.corners.iter().enumerate();
        all.min_by_key(|(_, c)| distance(c)).map(|(i, _)| i)
    }

    /// Corner of a place.
    pub(super) fn corner(&self, index: usize) -> Option<(i32, i32)> {
        self.corners.get(index).copied()
    }
}

/// A position on its way to another one: fast at first, then gently slower.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Glide {
    at: (f32, f32),
    to: (i32, i32),
}

/// Positions on a screen are far below the largest number an `f32` holds exactly.
#[allow(clippy::cast_precision_loss, reason = "see above")]
fn exact(v: i32) -> f32 {
    v as f32
}

impl Glide {
    /// Rests at `place`.
    pub(super) fn resting(place: (i32, i32)) -> Self {
        Self {
            at: (exact(place.0), exact(place.1)),
            to: place,
        }
    }

    /// Goes to `place` from wherever it is now.
    pub(super) fn send_to(&mut self, place: (i32, i32)) {
        self.to = place;
    }

    /// Moves on by `share` of the remaining way; `false` when it was there already.
    pub(super) fn step(&mut self, share: f32) -> bool {
        let to = (exact(self.to.0), exact(self.to.1));
        if self.at == to {
            return false;
        }
        let left = (to.0 - self.at.0, to.1 - self.at.1);
        self.at = (self.at.0 + left.0 * share, self.at.1 + left.1 * share);
        let is_near = |from: f32, to: f32| (to - from).abs() < ARRIVED;
        if is_near(self.at.0, to.0) && is_near(self.at.1, to.1) {
            self.at = to;
        }
        true
    }

    /// Where it is, in whole pixels.
    pub(super) fn place(&self) -> (i32, i32) {
        #[allow(
            clippy::cast_possible_truncation,
            reason = "between two positions that are i32"
        )]
        let whole = |v: f32| v.round() as i32;
        (whole(self.at.0), whole(self.at.1))
    }
}

/// Time between two steps.
pub(super) struct Clock {
    last: u64,
    /// The user switched animations off in Windows: everything is at its place at once.
    is_still: bool,
}

impl Clock {
    pub(super) fn start() -> Self {
        let mut animations = 1_i32;
        // SAFETY: `animations` is a BOOL, valid for writes; on failure it stays "on".
        unsafe {
            SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                (&raw mut animations).cast(),
                0,
            )
        };
        Self {
            last: now(),
            // Tests look at what happens on the way.
            is_still: animations == 0 && !cfg!(test),
        }
    }

    /// Share of the remaining way to go now.
    pub(super) fn share(&mut self) -> f32 {
        let time = now();
        let passed = time.saturating_sub(std::mem::replace(&mut self.last, time));
        share_after(passed, self.is_still)
    }
}

fn now() -> u64 {
    // SAFETY: no arguments.
    unsafe { GetTickCount64() }
}

fn share_after(passed_ms: u64, is_still: bool) -> f32 {
    if is_still {
        return 1.0;
    }
    let passed = u16::try_from(passed_ms.min(LONGEST_STEP_MS)).unwrap_or(0);
    1.0 - (-f32::from(passed) / PACE_MS).exp()
}

/// The place after the last shortcut, for shortcuts with these bounds: a square of `side`,
/// in an empty grid `top` below its edge. `None` when it is not visible.
pub(super) fn next_place(
    area: RECT,
    items: &[RECT],
    spacing: (i32, i32),
    (side, top): (i32, i32),
) -> Option<Area> {
    let middle = |r: &RECT| i32::midpoint(r.left, r.right);
    let (x, top) = match (items.first(), items.last()) {
        (Some(first), Some(last)) => {
            let x = middle(last) + spacing.0;
            if x + spacing.0 / 2 > area.right {
                (middle(first), last.top + spacing.1)
            } else {
                (x, last.top)
            }
        }
        _ => (spacing.0 / 2, top),
    };
    let side = side.min(spacing.0);
    // The grid does not scroll far enough for the last few pixels: then it lies a little higher.
    let below = (top + side - area.bottom).max(0);
    let place = Area {
        x: x - side / 2,
        y: top - below,
        width: side,
        height: side,
    };
    (top - below >= area.top && below <= side / 4).then_some(place)
}

/// The picture of the shortcut under the mouse: a small window that lets the mouse through and
/// never takes the keyboard; destroyed on drop.
pub(super) struct Ghost {
    window: HWND,
    side: i32,
}

impl Ghost {
    /// Creates the picture; `visible`: tests never show it.
    pub(super) fn new(
        pixels: &[u32],
        side: i32,
        middle: (i32, i32),
        visible: bool,
    ) -> Option<Self> {
        let class = wide("STATIC");
        // SAFETY: NUL-terminated class name that outlives the call.
        let window = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_NOACTIVATE
                    | WS_EX_TOOLWINDOW
                    | WS_EX_TOPMOST,
                class.as_ptr(),
                null(),
                WS_POPUP,
                0,
                0,
                side,
                side,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            )
        };
        if window.is_null() {
            return None;
        }
        let this = Self { window, side };
        show_pixels(window, pixels, side);
        this.put(middle);
        if visible {
            // SAFETY: valid window; it is shown without being activated.
            unsafe { ShowWindow(window, SW_SHOWNOACTIVATE) };
        }
        Some(this)
    }

    /// Puts the middle of the picture at a point of the screen.
    pub(super) fn put(&self, middle: (i32, i32)) {
        let flags = SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER;
        let (x, y) = (middle.0 - self.side / 2, middle.1 - self.side / 2);
        // SAFETY: valid window of this thread.
        unsafe { SetWindowPos(self.window, null_mut(), x, y, 0, 0, flags) };
    }

    #[cfg(test)]
    pub(super) fn handle(&self) -> HWND {
        self.window
    }
}

impl Drop for Ghost {
    fn drop(&mut self) {
        // SAFETY: created by `new` on this thread, destroyed once.
        unsafe { DestroyWindow(self.window) };
    }
}

/// The middle of the shortcut a user holds stays as far from the mouse as it was.
pub(super) fn held(pointer: POINT, offset: (i32, i32)) -> (i32, i32) {
    (pointer.x + offset.0, pointer.y + offset.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Seven places in rows of five.
    fn places() -> Places {
        Places {
            corners: (0..7)
                .map(|i| ((i % 5) * 80 + 24, (i / 5) * 70 + 5))
                .collect(),
            middle: (16, 16),
            spacing: (80, 70),
        }
    }

    #[test]
    fn a_shortcut_goes_to_the_nearest_place() {
        let at = |x, y| places().nearest((x, y));
        assert_eq!(at(40, 21), Some(0));
        assert_eq!(at(79, 30), Some(0), "still nearer to the first");
        assert_eq!(at(81, 30), Some(1));
        assert_eq!(at(390, 30), Some(4), "end of the first row");
        assert_eq!(at(395, 120), Some(6), "empty end of the last row");
        assert_eq!(at(40, 290), Some(5), "below the last row");
        assert_eq!(at(-50, -50), Some(0));
        let none = Places {
            corners: Vec::new(),
            ..places()
        };
        assert_eq!(none.nearest((0, 0)), None);
        assert_eq!(
            (none.corner(0), places().corner(6)),
            (None, Some((104, 75)))
        );
    }

    #[test]
    fn a_movement_starts_fast_gets_slower_and_arrives() {
        let mut glide = Glide::resting((0, 100));
        assert!(!glide.step(0.5), "rests");
        glide.send_to((80, 100));
        let mut before = 0;
        let mut length = i32::MAX;
        let mut steps = 0;
        while glide.step(share_after(16, false)) {
            let (x, y) = glide.place();
            assert!(y == 100 && x >= before && x <= 80, "never back or too far");
            assert!(x - before <= length, "never faster");
            (length, before) = (x - before + 1, x);
            steps += 1;
        }
        assert_eq!(glide.place(), (80, 100));
        assert!((5..30).contains(&steps), "neither a jump nor slow: {steps}");
        // Turned around on the way: goes on from where it is.
        glide.send_to((0, 100));
        glide.step(0.5);
        glide.send_to((80, 100));
        glide.step(0.5);
        assert_eq!(glide.place(), (60, 100));
    }

    #[test]
    fn without_animations_everything_is_there_at_once() {
        assert!((share_after(0, true) - 1.0).abs() < f32::EPSILON);
        let mut glide = Glide::resting((0, 0));
        glide.send_to((300, 40));
        assert!(glide.step(share_after(0, true)));
        assert_eq!(glide.place(), (300, 40));
        assert!(share_after(0, false) < 0.01);
        assert!((share_after(48, false) - share_after(5_000, false)).abs() < f32::EPSILON);
        let share = Clock::start().share();
        assert!((0.0..=1.0).contains(&share));
    }

    #[test]
    fn a_new_shortcut_is_announced_in_the_next_free_place() {
        let area = RECT {
            left: 0,
            top: 0,
            right: 400,
            bottom: 300,
        };
        let item = |i: i32| RECT {
            left: (i % 5) * 80 + 20,
            top: (i / 5) * 70 + 5,
            right: (i % 5) * 80 + 60,
            bottom: (i / 5) * 70 + 55,
        };
        let place = |count: i32, area| {
            let items: Vec<_> = (0..count).map(item).collect();
            next_place(area, &items, (80, 70), (50, 4)).map(|a| (a.x, a.y, a.width, a.height))
        };
        assert_eq!(place(2, area), Some((175, 5, 50, 50)));
        assert_eq!(place(5, area), Some((15, 75, 50, 50)), "next row");
        let low = RECT {
            bottom: 100,
            ..area
        };
        assert_eq!(place(5, low), None, "not visible");
        let nearly = RECT {
            bottom: 120,
            ..area
        };
        assert_eq!(place(5, nearly), Some((15, 70, 50, 50)), "a little higher");
        assert_eq!(place(0, area), Some((15, 4, 50, 50)), "the first one");
    }
}
