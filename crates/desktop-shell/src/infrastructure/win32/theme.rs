//! How the standard controls of a window look. Windows still runs them, so the keyboard and
//! screen readers work as everywhere; OKey only paints them: what is chosen stands out by its
//! color, bold text and a check mark.
//!
//! WHY a registry of its own and not the host: Windows can ask for painting at any moment,
//! also while the host is busy changing the very same control.

use std::cell::{OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ptr::{null, null_mut};
use std::rc::Rc;

use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    DT_CENTER, DT_END_ELLIPSIS, DT_HIDEPREFIX, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, HDC, HFONT,
    InvalidateRect, RDW_ALLCHILDREN, RDW_ERASE, RDW_FRAME, RDW_INVALIDATE, RedrawWindow,
};
use windows_sys::Win32::UI::Controls::{
    BST_CHECKED, BST_HOT, CDDS_PREPAINT, CDRF_DODEFAULT, CDRF_SKIPDEFAULT, DRAWITEMSTRUCT,
    NM_CUSTOMDRAW, NMCUSTOMDRAW, NMHDR, ODS_FOCUS, ODS_NOFOCUSRECT, ODS_SELECTED, ODT_LISTBOX,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BM_GETSTATE, IDC_HAND, LB_GETTEXT, LB_GETTEXTLEN, LoadCursorW, SetCursor, UISF_HIDEACCEL,
    UISF_HIDEFOCUS, WM_GETFONT, WM_QUERYUISTATE,
};

use super::controls::{Font, is_enabled, send, text_of};
use super::mark::draw_mark;
use super::own_message::read_own;
use super::paint::{
    Colors, Depth, Panel, draw_icon, draw_text, fill, frame, inset, is_high_contrast, panel,
    style_now, text_colors,
};
use super::pencil;
use super::surface::{self, Lift, Shape, Surface};

use crate::application::month_page::DayView;
use crate::domain::ui_style::UiStyle;

#[path = "theme_cards.rs"]
mod cards;
#[path = "theme_ground.rs"]
mod ground;
#[path = "theme_preview.rs"]
mod preview;

use self::cards::{
    CardFonts, ON_CARD, Today, draw_answer, draw_below_first, draw_day, draw_fact, draw_note,
    draw_over, draw_part_of_today, draw_remaining, draw_timed, draw_today,
};
pub(super) use self::cards::{CardPart, ROW_ICON_ROOM, TimedRow, TimerFace, TodayCard};
#[cfg(test)]
pub(super) use self::ground::GROUNDS;
pub(super) use self::ground::{FieldLook, Inside, draws_ground, frame_clicked};
use self::ground::{card, without_room};

/// Icons of the icon fonts of Windows, which are the same characters in both.
pub(super) mod icon {
    pub(in super::super) const ADD: char = '\u{E710}';
    pub(in super::super) const BACK: char = '\u{E72B}';
    pub(in super::super) const BOARD: char = '\u{E8A9}';
    pub(in super::super) const CALENDAR: char = '\u{E787}';
    pub(in super::super) const CHECK: char = '\u{E73E}';
    pub(in super::super) const CLOSE: char = '\u{E711}';
    pub(in super::super) const CHARACTERS: char = '\u{E8C1}';
    pub(in super::super) const COLLAPSE: char = '\u{E70D}';
    pub(in super::super) const DAILY: char = '\u{E823}';
    pub(in super::super) const DELETE: char = '\u{E74D}';
    pub(in super::super) const DOWNLOAD: char = '\u{E896}';
    pub(in super::super) const COPY: char = '\u{E8C8}';
    pub(in super::super) const EARLIER: char = '\u{E76B}';
    pub(in super::super) const EXPORT: char = '\u{EDE1}';
    pub(in super::super) const IMPORT: char = '\u{E8B5}';
    pub(in super::super) const KEYBOARD: char = '\u{E765}';
    pub(in super::super) const LATER: char = '\u{E76C}';
    pub(in super::super) const LOOKS: char = '\u{E771}';
    /// Of ordinary fonts, for a computer without icons: half light, half dark.
    pub(in super::super) const LOOKS_AS_TEXT: char = '\u{25D0}';
    pub(in super::super) const MACROS: char = '\u{E945}';
    pub(in super::super) const PASTE: char = '\u{E77F}';
    pub(in super::super) const PAUSE: char = '\u{E769}';
    pub(in super::super) const PLAY: char = '\u{E768}';
    pub(in super::super) const PRIVACY: char = '\u{EA18}';
    pub(in super::super) const RESET: char = '\u{E72C}';
    pub(in super::super) const SAVE: char = '\u{E74E}';
    pub(in super::super) const SETTINGS: char = '\u{E713}';
    pub(in super::super) const STOP: char = '\u{E71A}';
    pub(in super::super) const STOPWATCH: char = '\u{E916}';
    pub(in super::super) const SWITCH: char = '\u{E8AB}';
    pub(in super::super) const UPDATE: char = '\u{E895}';
    pub(in super::super) const WINDOWS: char = '\u{E7C4}';
}

/// `BST_PUSHED`, with the type of the state it is part of.
const PUSHED: u32 = 0x0004;
/// `BST_FOCUS`.
const FOCUSED: u32 = 0x0008;

// Lengths at 96 DPI.
const ICON: i32 = 16;
const BIG_ICON: i32 = 32;
const BESIDE_ICON: i32 = 6;
const CHECK_BOX: i32 = 16;
const BESIDE_BOX: i32 = 8;
const PAD: i32 = 9;
/// Room of a button at each side, for lines past its corners.
pub(super) const BESIDE_BUTTON: i32 = 2;
const RADIUS: i32 = 8;
/// Of what is chosen, inside of something with [`RADIUS`].
const INNER_RADIUS: i32 = 6;

/// How a button is painted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ButtonLook {
    /// One of several values side by side, each a block of its own, or a switch.
    Choice,
    /// A way to type: the same, larger and as wide as there is room.
    Mode,
    /// Something that happens, perhaps with an icon.
    Action(Option<char>),
    /// The same with nothing but an icon; the text is for screen readers.
    Icon(char),
    /// A box to check, with its text.
    Check,
    /// Only an icon, on a white card.
    Flat(char),
    /// An icon and a text on a white card; `true` while what it opened is there.
    Tint(char, bool),
    /// A day of the calendar, see `show_day`.
    Day,
    /// A choice that starts something, in large letters.
    Big,
    /// The one thing to do on a page.
    Main(char),
    /// An empty place among the shortcuts that adds one. `over`: something is dragged over the
    /// board and would go here; `lit`: the board has another color then.
    Add { over: bool, lit: bool },
    /// A part of the card with the time, for the keyboard only.
    Part,
    /// A look of OKey: a picture of it above its name.
    Preview(UiStyle),
    /// The mark of GitHub and the first line of the text, on the ground. The rest of the text
    /// is for screen readers.
    Home,
}

/// How a text or an empty area is painted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TextLook {
    /// Name of what follows.
    Quiet,
    /// Text on the white board; `true`: a heading.
    OnBoard(bool),
    /// The same, for Sundays.
    Sunday,
}

/// How a control is painted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Look {
    Button(ButtonLook),
    Text(TextLook),
    /// An icon in its own place.
    Picture(char),
    /// The board, below the grid; `true` while something is dragged over it.
    Board(bool),
    /// A list of pages with these icons.
    Pages(&'static [char]),
    /// A list of things that are timed, see [`TimedRow`].
    Timed,
    /// Something in a frame of its own.
    Field(FieldLook),
    /// The time on a card, see `show_today`.
    Today,
    /// The answer of the date converter.
    Answer,
    /// A name and below it a value, as a block.
    Fact,
    /// Two lines about what will happen, or one about what is wrong.
    Note,
    /// The time left of a countdown; how much is over, in thousandths. `None`: a stopwatch,
    /// which has no end.
    Remaining(Option<u16>),
    /// A quiet line; the text has another one before it, which only screen readers get.
    BelowFirst,
    /// A countdown is over.
    Over,
}

struct Fonts {
    bold: Font,
    heading: Font,
    icons: Option<Font>,
    big_icons: Option<Font>,
    cards: OnceCell<CardFonts>,
}

impl Fonts {
    fn new(dpi: u32) -> Self {
        Self {
            bold: Font::bold(dpi, 100),
            heading: Font::bold(dpi, 125),
            icons: Font::icons(dpi, ICON),
            big_icons: Font::icons(dpi, BIG_ICON),
            cards: OnceCell::new(),
        }
    }

    fn cards(&self) -> &CardFonts {
        self.cards.get_or_init(|| CardFonts::new(self.bold.dpi()))
    }
}

struct Inner {
    fonts: RefCell<Fonts>,
    looks: RefCell<HashMap<HWND, Look>>,
    /// Frames the window draws around controls.
    frames: RefCell<HashMap<HWND, (RECT, FieldLook)>>,
    /// Controls that lie on a white card and not on the ground of the window.
    on_paper: RefCell<HashSet<HWND>>,
    today: RefCell<Option<Today>>,
    days: RefCell<HashMap<HWND, DayView>>,
}

thread_local! {
    static THEMES: RefCell<Vec<(HWND, Rc<Inner>)>> = const { RefCell::new(Vec::new()) };
}

/// The look of one window; withdrawn on drop.
pub(super) struct Theme {
    window: HWND,
    /// Font of everything that is not emphasized; lengths follow its DPI.
    pub(super) font: Font,
    inner: Rc<Inner>,
}

impl Theme {
    pub(super) fn new(window: HWND, dpi: u32) -> Self {
        let inner = Rc::new(Inner {
            fonts: RefCell::new(Fonts::new(dpi)),
            looks: RefCell::default(),
            frames: RefCell::default(),
            on_paper: RefCell::default(),
            today: RefCell::default(),
            days: RefCell::default(),
        });
        THEMES.with(|t| t.borrow_mut().push((window, Rc::clone(&inner))));
        Self {
            window,
            font: Font::new(dpi),
            inner,
        }
    }

    /// Decides how a control of the window looks; `true` when that is something new.
    pub(super) fn dress(&self, control: HWND, look: Look) -> bool {
        self.inner.looks.borrow_mut().insert(control, look) != Some(look)
    }

    /// Draws a control again that OKey paints.
    pub(super) fn redraw_control(&self, control: HWND) {
        // SAFETY: valid control.
        unsafe { InvalidateRect(control, null(), 0) };
    }

    /// Draws the whole window again, after its look changed.
    pub(super) fn redraw_all(&self) {
        let all = RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN;
        // SAFETY: valid window; without a rectangle or a region all of it is meant.
        unsafe { RedrawWindow(self.window, null(), null_mut(), all) };
    }

    /// A control lies on a white card.
    pub(super) fn put_on_paper(&self, control: HWND) {
        self.inner.on_paper.borrow_mut().insert(control);
    }

    /// Forgets a control that is being destroyed.
    pub(super) fn undress(&self, control: HWND) {
        self.inner.looks.borrow_mut().remove(&control);
        self.inner.on_paper.borrow_mut().remove(&control);
        self.inner.days.borrow_mut().remove(&control);
        self.remove_frame(control);
    }

    /// The window moved to a screen with another DPI. The controls still use the font this
    /// returns: it is kept until they have the new one.
    #[must_use]
    pub(super) fn use_dpi(&mut self, dpi: u32) -> OldFonts {
        let fonts = self.inner.fonts.replace(Fonts::new(dpi));
        // Shadows of the old scale reach further than those of a smaller new one.
        // SAFETY: valid window; everything is drawn again.
        unsafe { InvalidateRect(self.window, null(), 1) };
        OldFonts {
            _normal: std::mem::replace(&mut self.font, Font::new(dpi)),
            _others: fonts,
        }
    }

    /// Gives a heading its font.
    pub(super) fn apply_heading(&self, control: HWND) {
        self.inner.fonts.borrow().heading.apply(control);
    }

    /// Gives an emphasized text its font.
    pub(super) fn apply_bold(&self, control: HWND) {
        self.inner.fonts.borrow().bold.apply(control);
    }

    /// Width of a one-line label.
    pub(super) fn text_width(&self, text: &str) -> i32 {
        self.font.label_size(self.window, text).0
    }

    /// Height of a text wrapped at `width`.
    pub(super) fn wrapped_height(&self, text: &str, width: i32) -> i32 {
        self.font.wrapped_height(self.window, text, width)
    }

    /// Height of a heading wrapped at `width`.
    pub(super) fn heading_height(&self, text: &str, width: i32) -> i32 {
        let fonts = self.inner.fonts.borrow();
        fonts.heading.wrapped_height(self.window, text, width)
    }

    /// Width a button needs, the same whether it is on or off.
    pub(super) fn width(&self, text: &str, look: ButtonLook) -> i32 {
        let normal = &self.font;
        let fonts = self.inner.fonts.borrow();
        let s = |length| normal.scale(length);
        let icon = if fonts.icons.is_some() {
            s(ICON + BESIDE_ICON)
        } else {
            0
        };
        let (font, more) = match look {
            ButtonLook::Mode => {
                let own = &fonts.cards().mode_bold;
                let seen = own.label_size(self.window, text).0;
                return seen + icon + 2 * s(PAD);
            }
            ButtonLook::Choice | ButtonLook::Preview(_) => (&fonts.bold, icon + 2 * s(PAD)),
            ButtonLook::Action(Some(_)) | ButtonLook::Tint(..) => (normal, icon + 2 * s(PAD)),
            ButtonLook::Action(None) => (normal, 2 * s(PAD) + s(2)),
            ButtonLook::Main(_) => (&fonts.bold, icon + 2 * s(PAD)),
            ButtonLook::Big => (&fonts.heading, 2 * s(PAD)),
            ButtonLook::Check => (normal, s(CHECK_BOX + BESIDE_BOX + 4)),
            ButtonLook::Home => {
                let seen = fonts.bold.label_size(self.window, first_line(text)).0;
                return seen + s(ICON + BESIDE_ICON) + 2 * s(PAD);
            }
            ButtonLook::Flat(_)
            | ButtonLook::Icon(_)
            | ButtonLook::Day
            | ButtonLook::Part
            | ButtonLook::Add { .. } => {
                return s(ICON + 12);
            }
        };
        font.label_size(self.window, text).0 + more
    }
}

/// Fonts of the previous DPI.
pub(super) struct OldFonts {
    _normal: Font,
    _others: Fonts,
}

impl Drop for Theme {
    fn drop(&mut self) {
        let window = self.window;
        // While the thread ends the registry may already be gone.
        let _gone = THEMES.try_with(|t| t.borrow_mut().retain(|(w, _)| *w != window));
    }
}

/// What the theme of `window` paints with.
fn inner_of(window: HWND) -> Option<Rc<Inner>> {
    let find = |t: &RefCell<Vec<(HWND, Rc<Inner>)>>| {
        let themes = t.try_borrow().ok()?;
        let (_, inner) = themes.iter().find(|(w, _)| *w == window)?;
        Some(Rc::clone(inner))
    };
    THEMES.try_with(find).ok()?
}

/// The look of `control`, a child of `window`, with what is needed to paint it.
fn dressed(window: HWND, control: HWND) -> Option<(Rc<Inner>, Look)> {
    let inner = inner_of(window)?;
    let look = inner.looks.try_borrow().ok()?.get(&control).copied()?;
    Some((inner, look))
}

/// State of a button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent facts reported by Windows"
)]
pub(super) struct ButtonState {
    pub(super) on: bool,
    pub(super) hot: bool,
    pub(super) pressed: bool,
    pub(super) disabled: bool,
    /// The keyboard is on it, and Windows shows where the keyboard is.
    pub(super) focus: bool,
    /// Access keys are not underlined until the user presses Alt.
    pub(super) hide_keys: bool,
}

impl ButtonState {
    fn of(control: HWND) -> Self {
        let bits = |message| u32::try_from(send(control, message, 0, 0)).unwrap_or(0);
        let (state, cues) = (bits(BM_GETSTATE), bits(WM_QUERYUISTATE));
        Self {
            on: state & BST_CHECKED != 0,
            hot: state & BST_HOT != 0,
            pressed: state & PUSHED != 0,
            disabled: !is_enabled(control),
            focus: state & FOCUSED != 0 && cues & UISF_HIDEFOCUS == 0,
            hide_keys: cues & UISF_HIDEACCEL != 0,
        }
    }
}

/// `WM_NOTIFY` of a window with a theme: a button is about to be painted. Any other
/// notification is `None`.
pub(super) fn paints(window: HWND, lparam: LPARAM) -> Option<LRESULT> {
    if read_own::<NMHDR>(lparam)?.code != NM_CUSTOMDRAW {
        return None;
    }
    let default = LRESULT::try_from(CDRF_DODEFAULT).unwrap_or(0);
    let request = read_own::<NMCUSTOMDRAW>(lparam)?;
    let control = request.hdr.hwndFrom;
    let Some((inner, Look::Button(look))) = dressed(window, control) else {
        return Some(default);
    };
    // Their texts are for screen readers: Windows would write them into the small place.
    let is_day = look == ButtonLook::Day;
    let is_part = look == ButtonLook::Part;
    let is_small = is_day
        || is_part
        || matches!(
            look,
            ButtonLook::Flat(_) | ButtonLook::Icon(_) | ButtonLook::Home | ButtonLook::Add { .. }
        );
    if !is_painted_here(request.dwDrawStage, !is_small && is_high_contrast()) {
        return Some(default);
    }
    let normal = send(control, WM_GETFONT, 0, 0) as HFONT;
    if is_day {
        if let Some(day) = inner.days.borrow().get(&control) {
            let state = ButtonState::of(control);
            draw_day(
                request.hdc,
                request.rc,
                (day, state),
                normal,
                &inner.fonts.borrow(),
            );
        }
        return LRESULT::try_from(CDRF_SKIPDEFAULT).ok();
    }
    if is_part {
        if let Some(today) = &*inner.today.borrow() {
            let focus = ButtonState::of(control).focus;
            draw_part_of_today(
                request.hdc,
                (control, focus),
                today,
                normal,
                &inner.fonts.borrow(),
            );
        }
        return LRESULT::try_from(CDRF_SKIPDEFAULT).ok();
    }
    let button = Button {
        look,
        state: ButtonState::of(control),
        text: text_of(control),
        normal,
        ground: if inner.on_paper.borrow().contains(&control) {
            Colors::now().paper
        } else {
            Colors::now().face
        },
    };
    button.paint(request.hdc, request.rc, &inner.fonts.borrow());
    LRESULT::try_from(CDRF_SKIPDEFAULT).ok()
}

/// `WM_SETCURSOR` of a window with a theme, which comes also for its controls: the mouse becomes
/// a hand on what a click presses. `false`: Windows decides.
pub(super) fn sets_cursor(window: HWND, control: WPARAM) -> bool {
    let control = control as HWND;
    let look = dressed(window, control).map(|(_, look)| look);
    let is_pressed =
        matches!(look, Some(Look::Button(_) | Look::Pages(_) | Look::Timed)) && is_enabled(control);
    if is_pressed {
        show_hand();
    }
    is_pressed
}

/// The mouse as a hand.
pub(super) fn show_hand() {
    // SAFETY: shared cursor of Windows.
    unsafe { SetCursor(LoadCursorW(null_mut(), IDC_HAND)) };
}

/// Whether OKey paints the button now. In high contrast the user needs exactly what Windows
/// draws.
fn is_painted_here(stage: u32, high_contrast: bool) -> bool {
    stage == CDDS_PREPAINT && !high_contrast
}

/// A button ready to be painted.
struct Button {
    look: ButtonLook,
    state: ButtonState,
    text: String,
    normal: HFONT,
    /// Color of what it lies on.
    ground: COLORREF,
}

impl Button {
    fn paint(&self, dc: HDC, rect: RECT, fonts: &Fonts) {
        let colors = Colors::now();
        let s = |length| fonts.bold.scale(length);
        if self.look == ButtonLook::Check {
            self.paint_check(dc, rect, fonts, colors);
            return;
        }
        if let ButtonLook::Flat(icon) | ButtonLook::Tint(icon, _) = self.look {
            self.paint_on_card(dc, rect, icon, fonts);
            return;
        }
        if let ButtonLook::Add { over, lit } = self.look {
            self.paint_add(dc, rect, (over, lit), fonts);
            return;
        }
        if self.look == ButtonLook::Home {
            self.paint_home(dc, rect, fonts);
            return;
        }
        if let ButtonLook::Preview(style) = self.look {
            self.paint_preview(dc, rect, style, fonts);
            return;
        }
        let state = self.state;
        let filled = state.on || matches!(self.look, ButtonLook::Main(_));
        let place = without_room(rect, s);
        let radius = s(RADIUS);
        let mut surfaces = Vec::with_capacity(2);
        let near = if state.hot {
            Lift::Raised
        } else {
            Lift::Resting
        };
        // Color, whether it lies above the rest, and the color of the text.
        let (back, lift, ink) = match (filled, state.disabled) {
            (true, true) => (colors.chosen_off, None, colors.on_chosen),
            (true, false) if state.pressed => (colors.deep, None, colors.on_chosen),
            (true, false) if state.hot => (colors.chosen_hot, Some(near), colors.on_chosen),
            (true, false) => (colors.chosen, Some(near), colors.on_chosen),
            (false, true) => (colors.face, None, colors.off),
            (false, false) if state.pressed => (colors.button[2], None, colors.ink),
            (false, false) if state.hot => (colors.button[1], Some(near), colors.ink),
            (false, false) => (colors.button[0], Some(near), colors.ink),
        };
        // Where its color does not make it a block, an edge does.
        let needs_edge = match colors.depth {
            Depth::Flat => state.disabled,
            Depth::Drawn => state.disabled || self.ground == colors.paper,
            Depth::Strong => true,
        };
        surfaces.push(Surface {
            shape: Shape::of(place, radius),
            fill: back,
            border: (!filled && needs_edge).then_some((colors.soft, s(1).max(1))),
            lift: lift.and_then(|l| colors.lift(l)),
        });
        if state.focus {
            let color = if filled { colors.on_chosen } else { colors.ink };
            surfaces.push(Surface {
                shape: Shape::of(inset(place, s(2)), radius - s(2)),
                fill: back,
                border: Some((color, s(1).max(1))),
                lift: None,
            });
        }
        surface::paint(dc, rect, self.ground, s(RADIUS + 6), &surfaces);
        if let ButtonLook::Icon(icon) = self.look {
            let (icon, font) = match &fonts.icons {
                Some(icons) => (icon, icons.handle()),
                None => (icon::LOOKS_AS_TEXT, fonts.heading.handle()),
            };
            draw_icon(dc, icon, place, (font, colors.accent));
            return;
        }
        let icon = match self.look {
            ButtonLook::Choice | ButtonLook::Mode => filled.then_some(super::theme::icon::CHECK),
            ButtonLook::Action(icon) => icon,
            ButtonLook::Main(icon) => Some(icon),
            ButtonLook::Check
            | ButtonLook::Flat(_)
            | ButtonLook::Tint(..)
            | ButtonLook::Day
            | ButtonLook::Part
            | ButtonLook::Home
            | ButtonLook::Add { .. }
            | ButtonLook::Preview(_)
            | ButtonLook::Icon(_)
            | ButtonLook::Big => None,
        };
        let icon = icon.zip(fonts.icons.as_ref());
        let icon_color = match (filled, state.disabled) {
            (true, _) => colors.on_chosen,
            (false, true) => colors.off,
            (false, false) => colors.accent,
        };
        let room = if icon.is_some() {
            s(ICON + BESIDE_ICON)
        } else {
            0
        };
        let is_big = self.look == ButtonLook::Big;
        let is_mode = self.look == ButtonLook::Mode;
        let font = match (is_big, is_mode, filled) {
            (true, ..) => fonts.heading.handle(),
            (_, true, true) => fonts.cards().mode_bold.handle(),
            (_, true, false) => fonts.cards().mode.handle(),
            (_, _, true) => fonts.bold.handle(),
            _ => self.normal,
        };
        let ink = if is_big { colors.accent } else { ink };
        let text_width = super::controls::text_width(dc, font, &self.text);
        let mut left = place.left + (place.right - place.left - room - text_width) / 2;
        if let Some((icon, icons)) = icon {
            let place = RECT {
                left,
                right: left + s(ICON),
                ..place
            };
            draw_icon(dc, icon, place, (icons.handle(), icon_color));
            left += room;
        }
        let place = RECT { left, ..place };
        draw_text(dc, &self.text, place, (font, ink), self.format());
    }

    /// Small buttons on a white card.
    fn paint_on_card(&self, dc: HDC, rect: RECT, icon: char, fonts: &Fonts) {
        let colors = Colors::now();
        let s = |length| fonts.bold.scale(length);
        let state = self.state;
        let (rest, is_open, has_text) = match self.look {
            ButtonLook::Tint(_, is_open) => (colors.lit, is_open, true),
            _ => (self.ground, false, fonts.icons.is_none()),
        };
        let back = match (state.pressed, state.hot) {
            (true, _) => colors.held,
            (false, true) => colors.track,
            (false, false) => rest,
        };
        let place = without_room(rect, s);
        let edge = if state.focus {
            Some((colors.ink, s(1).max(1)))
        } else {
            let open = is_open.then_some(colors.open_edge);
            open.or(colors.block_edge()).map(|e| (e, s(1).max(1)))
        };
        let surface = Surface {
            shape: Shape::of(place, s(ON_CARD)),
            fill: back,
            border: edge,
            lift: None,
        };
        surface::paint(dc, rect, self.ground, s(RADIUS + 6), &[surface]);
        let icons = fonts.icons.as_ref();
        if !has_text {
            if let Some(icons) = icons {
                draw_icon(dc, icon, place, (icons.handle(), colors.accent));
            }
            return;
        }
        let mut left = place.left + s(PAD);
        if let Some(icons) = icons {
            let place = RECT {
                left,
                right: left + s(ICON),
                ..place
            };
            draw_icon(dc, icon, place, (icons.handle(), colors.accent));
            left += s(ICON + BESIDE_ICON);
        }
        let text = RECT { left, ..place };
        let ink = (self.normal, colors.accent);
        draw_text(dc, &self.text, text, ink, self.format() | DT_END_ELLIPSIS);
    }

    /// An empty place: a broken edge with a plus. Under the mouse, with the keyboard, or when
    /// something would go there, the edge is whole.
    fn paint_add(&self, dc: HDC, rect: RECT, (over, lit): (bool, bool), fonts: &Fonts) {
        let colors = Colors::now();
        let s = |length| fonts.bold.scale(length);
        let around = if lit { colors.lit } else { colors.paper };
        let state = self.state;
        let is_near = over || state.hot || state.pressed || state.focus;
        let back = match (over, state.pressed, state.hot) {
            (true, ..) => colors.paper,
            (_, true, _) => colors.held,
            (_, _, true) => colors.lit,
            _ => around,
        };
        let line = s(if over { 2 } else { 1 }).max(1);
        let edge = if is_near { colors.accent } else { colors.line };
        let place = Surface {
            shape: Shape::of(rect, s(RADIUS)),
            fill: back,
            border: Some((edge, line)),
            lift: None,
        };
        let is_drawn = style_now() == UiStyle::Pencil;
        if is_drawn && !is_near {
            pencil::paint_dashed(dc, rect, around, &place);
        } else {
            surface::paint(dc, rect, around, s(RADIUS + 2), &[place]);
        }
        if !is_near && !is_drawn {
            // Gaps in the straight parts of the edge.
            let (gap, step, corner) = (s(3).max(1), s(7).max(2), s(RADIUS));
            let step = usize::try_from(step).unwrap_or(2);
            for x in (rect.left + corner..rect.right - corner - gap + 1).step_by(step) {
                for top in [rect.top, rect.bottom - line] {
                    let hole = RECT {
                        left: x,
                        top,
                        right: x + gap,
                        bottom: top + line,
                    };
                    fill(dc, hole, back);
                }
            }
            for y in (rect.top + corner..rect.bottom - corner - gap + 1).step_by(step) {
                for left in [rect.left, rect.right - line] {
                    let hole = RECT {
                        left,
                        top: y,
                        right: left + line,
                        bottom: y + gap,
                    };
                    fill(dc, hole, back);
                }
            }
        }
        if let Some(icons) = &fonts.icons {
            draw_icon(dc, icon::ADD, rect, (icons.handle(), colors.accent));
        } else {
            draw_text(
                dc,
                "+",
                rect,
                (fonts.heading.handle(), colors.accent),
                DT_SINGLELINE | DT_VCENTER | DT_CENTER | DT_NOPREFIX,
            );
        }
    }

    /// The mark in the color of the text: it is not to be colored.
    fn paint_home(&self, dc: HDC, rect: RECT, fonts: &Fonts) {
        let colors = Colors::now();
        let s = |length| fonts.bold.scale(length);
        let state = self.state;
        let back = match (state.pressed, state.hot) {
            (true, _) => colors.held,
            (false, true) => colors.track,
            (false, false) => self.ground,
        };
        let place = without_room(rect, s);
        let is_marked = state.focus || (state.hot && colors.depth == Depth::Strong);
        let surface = Surface {
            shape: Shape::of(place, s(ON_CARD)),
            fill: back,
            border: is_marked.then_some((colors.ink, s(1).max(1))),
            lift: None,
        };
        surface::paint(dc, rect, self.ground, s(RADIUS + 6), &[surface]);
        let text = first_line(&self.text);
        let width = super::controls::text_width(dc, fonts.bold.handle(), text);
        let (before, between) = room_of_home(rect.right - rect.left, width, s);
        let left = rect.left + before;
        let mark = RECT {
            left,
            right: left + s(ICON),
            ..place
        };
        draw_mark(dc, mark, s(ICON), colors.on_face);
        let left = mark.right + between;
        let ink = (fonts.bold.handle(), colors.on_face);
        let words = RECT {
            left,
            right: rect.right,
            ..place
        };
        draw_text(dc, text, words, ink, self.format());
    }

    fn paint_check(&self, dc: HDC, rect: RECT, fonts: &Fonts, colors: Colors) {
        let s = |length| fonts.bold.scale(length);
        let state = self.state;
        fill(dc, rect, self.ground);
        let top = rect.top + (rect.bottom - rect.top - s(CHECK_BOX)) / 2;
        let square = RECT {
            left: rect.left,
            top,
            right: rect.left + s(CHECK_BOX),
            bottom: top + s(CHECK_BOX),
        };
        let (chosen, edge) = if state.disabled {
            (colors.chosen_off, colors.off)
        } else if state.on {
            (colors.chosen, colors.chosen_edge)
        } else {
            (colors.chosen, colors.accent)
        };
        let (back, border) = match (state.on, state.hot) {
            (true, _) => (chosen, edge),
            (false, true) => (colors.lit, edge),
            (false, false) => (colors.paper, colors.line),
        };
        match style_now() {
            UiStyle::Standard => {
                let look = Panel {
                    fill: back,
                    border,
                    around: self.ground,
                    thickness: s(1).max(1),
                    radius: s(4),
                    round: (true, true),
                };
                panel(dc, square, look);
            }
            UiStyle::Pencil => {
                let look = Surface {
                    shape: Shape::of(square, s(RADIUS)),
                    fill: back,
                    border: Some((border, s(1).max(1))),
                    lift: None,
                };
                pencil::paint(dc, square, self.ground, &[look]);
            }
        }
        if state.on {
            match &fonts.icons {
                // Smaller than the box around it.
                Some(icons) => {
                    draw_icon(dc, icon::CHECK, square, (icons.handle(), colors.on_chosen));
                }
                None => fill(dc, inset(square, s(4)), colors.on_chosen),
            }
        }
        let ink = if state.disabled {
            colors.off
        } else {
            colors.ink
        };
        let text = RECT {
            left: square.right + s(BESIDE_BOX),
            ..rect
        };
        draw_text(dc, &self.text, text, (self.normal, ink), self.format());
        if state.focus {
            let around = RECT {
                left: square.right + s(BESIDE_BOX) - s(4),
                ..rect
            };
            frame(dc, around, colors.ink);
        }
    }

    fn format(&self) -> u32 {
        let hidden = if self.state.hide_keys {
            DT_HIDEPREFIX
        } else {
            0
        };
        DT_SINGLELINE | DT_VCENTER | hidden
    }
}

/// Where the mark starts on a [`ButtonLook::Home`] of the width `whole`, and the room between it
/// and a text of the width `text`. Both are always there: a long text only takes the room around
/// them, first beside them and then between them.
fn room_of_home(whole: i32, text: i32, s: impl Fn(i32) -> i32) -> (i32, i32) {
    let (usual, both) = (s(BESIDE_BUTTON + PAD), s(ICON + BESIDE_ICON) + text);
    if usual + both + s(BESIDE_BUTTON) <= whole {
        return (usual, s(BESIDE_ICON));
    }
    let missing = (both - whole).max(0);
    let between = (s(BESIDE_ICON) - missing).max(s(2));
    ((whole - both).max(0) / 2, between)
}

/// What is seen of a text that says more to screen readers.
fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or("")
}

/// `WM_DRAWITEM` of a window with a theme; `false` when it is about something else.
pub(super) fn draws_item(window: HWND, lparam: LPARAM) -> bool {
    let Some(request) = read_own::<DRAWITEMSTRUCT>(lparam) else {
        return false;
    };
    let Some((inner, look)) = dressed(window, request.hwndItem) else {
        return false;
    };
    let fonts = inner.fonts.borrow();
    match look {
        Look::Pages(icons) if request.CtlType == ODT_LISTBOX => {
            draw_page(&request, icons, &fonts);
        }
        Look::Timed if request.CtlType == ODT_LISTBOX => draw_timed(&request, &fonts),
        Look::Picture(icon) => {
            draw_picture(request.hDC, request.rcItem, icon, &fonts);
        }
        Look::Board(lit) => draw_board(request.hDC, request.rcItem, lit, &fonts),
        Look::Today
        | Look::Answer
        | Look::Fact
        | Look::Note
        | Look::Remaining(_)
        | Look::BelowFirst
        | Look::Over => {
            let (dc, rect, control) = (request.hDC, request.rcItem, request.hwndItem);
            let normal = send(control, WM_GETFONT, 0, 0) as HFONT;
            match (look, &*inner.today.borrow()) {
                (Look::Today, Some(today)) => draw_today(dc, rect, today, normal, &fonts),
                (Look::Fact, _) => draw_fact(dc, rect, &text_of(control), &fonts),
                (Look::Answer, _) => draw_answer(dc, rect, &text_of(control), normal, &fonts),
                (Look::Note, _) => draw_note(dc, rect, &text_of(control), normal, &fonts),
                (Look::Remaining(done), _) => {
                    draw_remaining(dc, rect, (&text_of(control), done), normal, &fonts);
                }
                (Look::BelowFirst, _) => draw_below_first(dc, rect, &text_of(control), normal),
                (Look::Over, _) => draw_over(dc, rect, &text_of(control), normal, &fonts),
                _ => {}
            }
        }
        _ => return false,
    }
    true
}

/// Text of an entry of a list box.
fn entry_text(list: HWND, index: usize) -> String {
    let length = send(list, LB_GETTEXTLEN, index, 0);
    let Ok(length) = usize::try_from(length) else {
        return String::new();
    };
    let mut text = vec![0_u16; length + 1];
    // Room for the length just reported, with its terminator.
    let read = send(list, LB_GETTEXT, index, text.as_mut_ptr() as LPARAM);
    text.truncate(usize::try_from(read).unwrap_or(0));
    String::from_utf16_lossy(&text)
}

fn draw_page(request: &DRAWITEMSTRUCT, icons: &[char], fonts: &Fonts) {
    let colors = Colors::now();
    let s = |length| fonts.bold.scale(length);
    let (dc, rect) = (request.hDC, request.rcItem);
    fill(dc, rect, colors.paper);
    // -1: an empty list that has the keyboard.
    let Some(index) = usize::try_from(request.itemID.cast_signed()).ok() else {
        return;
    };
    let is_open = request.itemState & ODS_SELECTED != 0;
    let place = inset(rect, s(2));
    let (font, ink, tint) = if is_open {
        let entry = Surface {
            shape: Shape::of(place, s(INNER_RADIUS)),
            fill: colors.chosen,
            border: None,
            lift: colors.lift(Lift::Resting),
        };
        surface::paint(dc, rect, colors.paper, s(RADIUS + 4), &[entry]);
        (fonts.bold.handle(), colors.on_chosen, colors.on_chosen)
    } else {
        let normal = send(request.hwndItem, WM_GETFONT, 0, 0) as HFONT;
        (normal, colors.ink, colors.accent)
    };
    let mut left = place.left + s(8);
    if let Some((icon, font)) = icons.get(index).zip(fonts.icons.as_ref()) {
        let place = RECT {
            left,
            right: left + s(ICON),
            ..place
        };
        draw_icon(dc, *icon, place, (font.handle(), tint));
        left += s(ICON) + s(8);
    }
    let text = RECT { left, ..place };
    let format = DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS;
    let name = entry_text(request.hwndItem, index);
    draw_text(dc, &name, text, (font, ink), format);
    let has_keyboard = request.itemState & ODS_FOCUS != 0;
    if has_keyboard && request.itemState & ODS_NOFOCUSRECT == 0 {
        frame(dc, inset(place, s(2)), ink);
    }
}

fn draw_board(dc: HDC, rect: RECT, lit: bool, fonts: &Fonts) {
    let colors = Colors::now();
    let s = |length| fonts.bold.scale(length);
    let seen = without_room(rect, s);
    let mut surface = card(seen, colors, fonts);
    if lit {
        // As wide as the room around the grid, which has another color now.
        surface.border = Some((colors.accent, s(3)));
    }
    surface::paint(dc, rect, colors.face, s(RADIUS + 6), &[surface]);
}

fn draw_picture(dc: HDC, rect: RECT, icon: char, fonts: &Fonts) {
    let colors = Colors::now();
    fill(dc, rect, colors.paper);
    if let Some(font) = &fonts.big_icons {
        draw_icon(dc, icon, rect, (font.handle(), colors.accent));
    }
}

/// `WM_CTLCOLORSTATIC` of a window with a theme: also texts without a look lie on its ground.
/// `None` when Windows decides.
pub(super) fn colors_text(window: HWND, dc: WPARAM, control: LPARAM) -> Option<LRESULT> {
    let inner = inner_of(window)?;
    let look = inner
        .looks
        .try_borrow()
        .ok()?
        .get(&(control as HWND))
        .copied();
    let colors = Colors::now();
    let (text, background) = match look {
        Some(Look::Text(TextLook::Quiet)) => (colors.on_face, colors.face),
        Some(Look::Text(TextLook::OnBoard(true))) => (colors.ink, colors.paper),
        Some(Look::Text(TextLook::OnBoard(false))) => (colors.quiet, colors.paper),
        Some(Look::Text(TextLook::Sunday)) => (colors.sunday, colors.paper),
        // Windows asks for a box that is switched off like this, too.
        Some(Look::Field(FieldLook::Input)) => (colors.off, colors.paper),
        _ => (colors.ink, colors.face),
    };
    Some(text_colors(dc as HDC, text, background) as LRESULT)
}

/// `WM_CTLCOLOREDIT` and `WM_CTLCOLORLISTBOX` of a window with a theme: what is typed or listed
/// lies on the paper around it. `None`: Windows decides, as always in the standard look.
pub(super) fn colors_field(window: HWND, dc: WPARAM) -> Option<LRESULT> {
    inner_of(window).filter(|_| style_now() == UiStyle::Pencil)?;
    let colors = Colors::now();
    Some(text_colors(dc as HDC, colors.ink, colors.paper) as LRESULT)
}

#[cfg(test)]
#[path = "theme_tests.rs"]
mod tests;
