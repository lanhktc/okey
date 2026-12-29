//! The board of the widget: the grid of shortcuts with everything that lies on it — the hint
//! of an empty board, and what the user sees while something is dragged over it.

use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetCapture, ReleaseCapture, SetCapture};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    HWND_TOP, IDC_ARROW, IDC_NO, IsWindowVisible, KillTimer, LoadCursorW, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SetCursor, SetTimer, SetWindowPos, WS_CLIPSIBLINGS,
};

use super::controls::{Area, create, cursor, draw_as_a_whole, place, set_text, show};
use super::grid_drag::{Clock, Ghost, Glide, Places, held};
use super::launcher_grid::Grid;
use super::paint::Colors;
use super::theme::{Look, TextLook, Theme, icon};
use crate::application::widget::{ShortcutView, WidgetView};
use crate::domain::launcher::{ShortcutId, place_while_moving};

// Lengths at 96 DPI.
const ICON_SIDE: i32 = 32;
/// Room for the edge at its thickest: the grid stays where it is when a drag starts.
const EDGE: i32 = 3;
const HINT_ICON: i32 = 44;
const HINT_GAP: i32 = 6;

// Styles of STATIC.
const SS_CENTER: u32 = 0x0001;
const SS_OWNERDRAW: u32 = 0x000D;
/// `&` is shown as it is.
const SS_NOPREFIX: u32 = 0x0080;

/// Timer of the widget window for the next step of a movement.
pub(super) const TIMER_MOVE: usize = 1;
/// Windows makes about 15 of this: as often as it can.
const STEP_MS: u32 = 10;

/// A shortcut being moved, from the moment it is picked up until everything rests again.
struct Move {
    id: ShortcutId,
    from: usize,
    /// Where it goes: its place is empty now.
    to: usize,
    places: Places,
    /// Where each shortcut of the grid is on its way.
    glides: Vec<Glide>,
    /// The picture under the mouse, by its middle on the screen. Without a picture (not loaded
    /// yet) only the empty place shows.
    ghost: Option<Ghost>,
    picture: Glide,
    /// From the mouse to the middle of the picture.
    offset: (i32, i32),
    /// Released or cancelled: the picture glides into its place.
    released: bool,
    /// The widget is on the screen, so there is a real mouse behind it. Not in tests.
    is_real: bool,
    clock: Clock,
}

/// The controls of the board; destroyed with their window.
pub(super) struct Board {
    window: HWND,
    pub(super) grid: Grid,
    edge: HWND,
    new_place: HWND,
    hint_icon: HWND,
    hint_title: HWND,
    hint: HWND,
    area: Area,
    moving: Option<Move>,
    /// What to show after the movement: the grid is not touched while shortcuts glide.
    waiting: Option<Vec<ShortcutView>>,
    /// An item from another window is over the board.
    item_over: bool,
    is_empty: bool,
}

impl Board {
    /// Creates the board as part of `window`; the grid is control `id`.
    pub(super) fn new(window: HWND, id: usize, theme: &Theme) -> Self {
        let grid = Grid::new(window, id, theme.font.scale(ICON_SIDE));
        let text = |style| create(window, "STATIC", "", WS_CLIPSIBLINGS | style, 0);
        let line = SS_CENTER | SS_NOPREFIX;
        // Without a text: screen readers have nothing to read there.
        let this = Self {
            window,
            grid,
            edge: text(SS_OWNERDRAW),
            new_place: text(SS_OWNERDRAW),
            hint_icon: text(SS_OWNERDRAW),
            hint_title: text(line),
            hint: text(line),
            area: Area::default(),
            moving: None,
            waiting: None,
            item_over: false,
            is_empty: false,
        };
        for (control, look) in [
            (this.edge, Look::Board(false)),
            (this.new_place, Look::Picture(icon::ADD, true)),
            (this.hint_icon, Look::Picture(icon::BOARD, false)),
            (this.hint_title, Look::Text(TextLook::OnBoard(true))),
            (this.hint, Look::Text(TextLook::OnBoard(false))),
        ] {
            theme.dress(control, look);
        }
        // Above the grid; the edge stays below it.
        for control in [this.hint, this.hint_title, this.hint_icon, this.new_place] {
            let flags = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE;
            // SAFETY: valid windows; only their order changes.
            unsafe { SetWindowPos(control, HWND_TOP, 0, 0, 0, 0, flags) };
        }
        this
    }

    pub(super) fn apply_font(&self, theme: &Theme) {
        for control in [self.grid.handle(), self.hint] {
            theme.font.apply(control);
        }
        theme.apply_heading(self.hint_title);
    }

    /// Shows the shortcuts, or how to add the first one.
    pub(super) fn show(&mut self, view: &WidgetView, theme: &Theme) {
        set_text(self.hint, view.hint.unwrap_or(""));
        let title = view.hint.map_or("", |_| view.labels.empty_title);
        set_text(self.hint_title, title);
        self.is_empty = view.hint.is_some();
        if let Some(id) = self.moving.as_ref().map(|m| m.id) {
            if view.shortcuts.iter().any(|s| s.id == id) {
                self.waiting = Some(view.shortcuts.clone());
                return;
            }
            // Deleted meanwhile.
            self.finish();
        }
        self.grid.show(&view.shortcuts);
        self.place_hint(theme);
        self.place_new(theme);
    }

    /// Puts the board into `area` of the window.
    pub(super) fn layout(&mut self, area: Area, theme: &Theme) {
        if self.area != area {
            self.finish();
        }
        self.area = area;
        theme.place_board(self.edge, area);
        place(self.grid.handle(), self.inside(theme));
        self.place_hint(theme);
        self.place_new(theme);
    }

    /// Shows the board, or hides it while something else is in its place.
    pub(super) fn set_shown(&mut self, shown: bool) {
        self.finish();
        for control in [
            self.edge,
            self.grid.handle(),
            self.hint_icon,
            self.hint_title,
            self.hint,
            self.new_place,
        ] {
            show(control, shown);
        }
    }

    /// Room inside the edge.
    fn inside(&self, theme: &Theme) -> Area {
        let edge = theme.font.scale(EDGE);
        Area {
            x: self.area.x + edge,
            y: self.area.y + edge,
            width: (self.area.width - 2 * edge).max(0),
            height: (self.area.height - 2 * edge).max(0),
        }
    }

    /// The hint in the middle of an empty board.
    fn place_hint(&self, theme: &Theme) {
        let controls = [self.hint_icon, self.hint_title, self.hint];
        if !self.is_empty {
            for control in controls {
                place(control, Area::default());
            }
            return;
        }
        let s = |length| theme.font.scale(length);
        let inside = self.inside(theme);
        let width = inside.width * 3 / 4;
        let text = super::controls::text_of(self.hint);
        let title = super::controls::text_of(self.hint_title);
        let heights = [
            s(HINT_ICON),
            theme.heading_height(&title, width),
            theme.font.wrapped_height(self.window, &text, width),
        ];
        let all = heights.iter().sum::<i32>() + 2 * s(HINT_GAP);
        let mut y = inside.y + ((inside.height - all) / 2).max(0);
        for (control, height) in controls.into_iter().zip(heights) {
            let x = inside.x + (inside.width - width) / 2;
            let area = Area {
                x,
                y,
                width,
                height,
            };
            place(control, area);
            y += height + s(HINT_GAP);
        }
    }

    /// Whether the user holds a shortcut.
    pub(super) fn is_dragging(&self) -> bool {
        self.moving.as_ref().is_some_and(|m| !m.released)
    }

    /// The user picks up a shortcut; the button went down at the point `at` of the grid.
    pub(super) fn drag_starts(&mut self, id: ShortcutId, at: (i32, i32)) {
        // The one before may still be on its way.
        self.finish();
        let start = self.grid.index_of(id).and_then(|from| {
            let places = self.grid.places(from)?;
            Some((from, places.corner(from)?, places))
        });
        let Some((from, corner, places)) = start else {
            return;
        };
        let middle = (corner.0 + places.middle.0, corner.1 + places.middle.1);
        let middle = self.grid.on_screen(middle);
        let pressed = self.grid.inside_on_screen(at);
        // SAFETY: plain value. Hidden in tests, and then the picture is hidden too.
        let visible = unsafe { IsWindowVisible(self.window) } != 0;
        let picture = self.grid.picture(id);
        let glides = places.corners.iter().map(|c| Glide::resting(*c));
        self.moving = Some(Move {
            id,
            from,
            to: from,
            glides: glides.collect(),
            ghost: picture.and_then(|(p, side)| Ghost::new(&p, side, middle, visible)),
            picture: Glide::resting(middle),
            offset: (middle.0 - pressed.0, middle.1 - pressed.1),
            released: false,
            is_real: visible,
            clock: Clock::start(),
            places,
        });
        self.grid.start_moving(id);
        // WHY: as a whole the widget takes up to 12 ms to draw, and the next step of the
        // movement is due after 10.
        draw_as_a_whole(self.window, false);
        // SAFETY: window of this thread; the timer is delivered as a message to it.
        unsafe {
            SetCapture(self.window);
            SetTimer(self.window, TIMER_MOVE, STEP_MS, None);
        }
        if visible {
            // The mouse has moved on since then.
            self.drag_moves(cursor());
        }
    }

    /// The mouse is at `point` (on the screen) while the user holds a shortcut.
    pub(super) fn drag_moves(&mut self, point: POINT) {
        let Some(moving) = self.moving.as_mut().filter(|m| !m.released) else {
            return;
        };
        let middle = held(point, moving.offset);
        moving.picture = Glide::resting(middle);
        if let Some(ghost) = &moving.ghost {
            ghost.put(middle);
        }
        // The mouse decides whether it is over the board, the picture where it goes.
        let (_, inside) = self.grid.counted((point.x, point.y));
        let (middle, _) = self.grid.counted(middle);
        let nearest = moving.places.nearest(middle).filter(|_| inside);
        moving.go_to(nearest.unwrap_or(moving.from));
        let shape = if inside { IDC_ARROW } else { IDC_NO };
        // SAFETY: shared cursors of Windows; the mouse belongs to this window while dragging.
        unsafe { SetCursor(LoadCursorW(null_mut(), shape)) };
    }

    /// The shortcut was released at `point`; returns what to move where. `None`: it stays.
    pub(super) fn drag_ends(&mut self, point: POINT) -> Option<(ShortcutId, usize)> {
        self.drag_moves(point);
        let moving = self.moving.as_ref().filter(|m| !m.released)?;
        let (id, from, to) = (moving.id, moving.from, moving.to);
        self.release(to);
        (to != from).then_some((id, to))
    }

    /// Ends the drag without moving anything: everything glides back.
    pub(super) fn cancel_drag(&mut self) {
        let held = self.moving.as_ref().filter(|m| !m.released);
        if let Some(from) = held.map(|m| m.from) {
            self.release(from);
        }
    }

    /// Lets go of the shortcut, which glides to the place number `to`.
    fn release(&mut self, to: usize) {
        if let Some(moving) = &mut self.moving {
            moving.go_to(to);
            moving.released = true;
            if let Some(corner) = moving.places.corner(to) {
                let middle = moving.places.middle;
                let middle = (corner.0 + middle.0, corner.1 + middle.1);
                moving.picture.send_to(self.grid.on_screen(middle));
            }
        }
        self.let_go_of_the_mouse();
    }

    fn has_the_mouse(&self) -> bool {
        // SAFETY: no arguments.
        unsafe { GetCapture() == self.window }
    }

    /// Something else may have the mouse already: that is not taken away.
    fn let_go_of_the_mouse(&self) {
        if self.has_the_mouse() {
            // SAFETY: no arguments.
            unsafe { ReleaseCapture() };
        }
    }

    /// The next step of a movement.
    pub(super) fn step(&mut self) {
        let is_held = self
            .moving
            .as_ref()
            .is_some_and(|m| m.is_real && !m.released);
        if is_held && !self.has_the_mouse() {
            // Taken away while the message about it could not be handled.
            self.cancel_drag();
        }
        let Some(moving) = &mut self.moving else {
            return;
        };
        let share = moving.clock.share();
        let mut is_moving = false;
        for (i, glide) in moving.glides.iter_mut().enumerate() {
            let before = glide.place();
            is_moving |= glide.step(share);
            if glide.place() != before {
                self.grid.move_to(i, glide.place());
            }
        }
        if moving.released {
            is_moving |= moving.picture.step(share);
            if let Some(ghost) = &moving.ghost {
                ghost.put(moving.picture.place());
            }
        }
        if moving.released && !is_moving {
            self.finish();
        }
    }

    /// Everything at its place at once. The picture under the mouse goes last, when the grid
    /// shows the shortcut again.
    pub(super) fn finish(&mut self) {
        let Some(moving) = self.moving.take() else {
            return;
        };
        // SAFETY: plain values; the timer belongs to this window.
        unsafe { KillTimer(self.window, TIMER_MOVE) };
        self.let_go_of_the_mouse();
        let waiting = self.waiting.take();
        self.grid.stop_moving(&moving.places, waiting.as_deref());
        draw_as_a_whole(self.window, true);
    }

    /// An item from another window comes over the widget, or leaves it.
    pub(super) fn item_over(&mut self, over: bool, theme: &Theme) {
        if self.item_over == over {
            return;
        }
        self.finish();
        self.item_over = over;
        theme.dress(self.edge, Look::Board(over));
        self.color();
        self.place_new(theme);
        // SAFETY: plain values; the edge is drawn again in its new color.
        unsafe { InvalidateRect(self.edge, null(), 1) };
    }

    /// Shows where an item from another window would go, or nothing.
    fn place_new(&self, theme: &Theme) {
        let inside = self.inside(theme);
        let free = self.grid.next_place().filter(|_| self.item_over);
        let area = free.map(|a| Area {
            x: inside.x + a.x,
            y: inside.y + a.y,
            ..a
        });
        place(self.new_place, area.unwrap_or_default());
    }

    /// Colors the grid; also after the user changed the colors of Windows.
    pub(super) fn color(&self) {
        let colors = Colors::now();
        let is_plain = self.is_empty || !self.item_over;
        self.grid
            .color(if is_plain { colors.paper } else { colors.lit });
    }

    /// As if the user had picked up the shortcut in its middle.
    #[cfg(test)]
    pub(super) fn hold_in_the_middle(&mut self) {
        if let Some(moving) = &mut self.moving {
            moving.offset = (0, 0);
        }
    }

    #[cfg(test)]
    pub(super) fn parts(&self) -> Parts {
        let moving = self.moving.as_ref();
        Parts {
            new_place: self.new_place,
            hint: self.hint,
            is_moving: moving.is_some(),
            ghost: moving.and_then(|m| Some(m.ghost.as_ref()?.handle())),
        }
    }
}

impl Move {
    /// Makes the place number `to` the empty one: the other shortcuts glide aside.
    fn go_to(&mut self, to: usize) {
        self.to = to;
        for (i, glide) in self.glides.iter_mut().enumerate() {
            let place = place_while_moving(i, self.from, to);
            if let Some(corner) = self.places.corner(place) {
                glide.send_to(corner);
            }
        }
    }
}

/// What tests look at.
#[cfg(test)]
pub(super) struct Parts {
    pub(super) new_place: HWND,
    pub(super) hint: HWND,
    pub(super) is_moving: bool,
    pub(super) ghost: Option<HWND>,
}
