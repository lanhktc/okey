//! A page in the widget, in the place of the typing options and the shortcuts: what every
//! page has. The controls exist only while the page is open; a page decides nothing itself.

use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BS_PUSHBUTTON, DestroyWindow, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos, WS_TABSTOP,
};

use super::controls::{Area, create, is_enabled, place, set_text, text_of};
use super::group_box::{create_group, name_group};
use super::theme::{ButtonLook, Look, TextLook, Theme, icon};
use super::widget_dates::DatePanel;
use super::widget_month::MonthPanel;
use super::widget_timer::TimerPanel;
use crate::application::settings_form::plain;
use crate::application::widget::{PageView, WidgetInput};
use crate::domain::language::UiLanguage;

/// The same on every page.
pub(super) const ID_BACK: usize = 28;
pub(super) const ID_TODAY: usize = 27;

// Styles of STATIC: `&` is shown as it is; one line in the middle.
pub(super) const SS_NOPREFIX: u32 = 0x0080;
pub(super) const SS_MIDDLE: u32 = 0x0200;
/// Painted by OKey.
pub(super) const SS_OWNERDRAW: u32 = 0x000D;

// Lengths at 96 DPI.
pub(super) const PAD: i32 = 12;
pub(super) const LINE: i32 = 28;
const GAP: i32 = 6;

const BACK: ButtonLook = ButtonLook::Flat(icon::BACK);
pub(super) const TODAY: ButtonLook = ButtonLook::Action(Some(icon::CALENDAR));

/// Controls of a page, in the order of the Tab key.
pub(super) struct PageFrame {
    window: HWND,
    group: HWND,
    back: HWND,
    title: HWND,
    pub(super) today: HWND,
    controls: Vec<HWND>,
    /// Where the keyboard was when the user went to another window.
    left: Option<HWND>,
    area: Area,
    /// An item from another window is over the widget.
    item_over: bool,
}

impl PageFrame {
    pub(super) fn new(window: HWND, theme: &Theme) -> Self {
        let mut this = Self {
            window,
            group: create_group(window, ""),
            back: std::ptr::null_mut(),
            title: std::ptr::null_mut(),
            today: std::ptr::null_mut(),
            controls: Vec::new(),
            left: None,
            area: Area::default(),
            item_over: false,
        };
        this.controls.push(this.group);
        this.back = this.button("", BS_PUSHBUTTON, ID_BACK, BACK, theme);
        let heading = Look::Text(TextLook::OnBoard(true));
        this.title = this.text("", SS_NOPREFIX | SS_MIDDLE, heading, theme);
        this
    }

    /// The way back to today; the page says where it comes in the order.
    pub(super) fn add_today(&mut self, theme: &Theme) {
        self.today = self.button("", BS_PUSHBUTTON, ID_TODAY, TODAY, theme);
    }

    /// Adds a control of the page.
    pub(super) fn add(&mut self, control: HWND) -> HWND {
        self.controls.push(control);
        control
    }

    pub(super) fn text(&mut self, text: &str, style: u32, look: Look, theme: &Theme) -> HWND {
        let control = create(self.window, "STATIC", text, style, 0);
        theme.dress(control, look);
        self.add(control)
    }

    #[allow(clippy::cast_sign_loss, reason = "style bits")]
    pub(super) fn button(
        &mut self,
        text: &str,
        style: i32,
        id: usize,
        look: ButtonLook,
        theme: &Theme,
    ) -> HWND {
        let style = style as u32 | WS_TABSTOP;
        let control = create(self.window, "BUTTON", text, style, id);
        theme.dress(control, Look::Button(look));
        self.add(control)
    }

    /// All controls are there: puts them behind `before` in the order of the Tab key.
    pub(super) fn complete(&self, before: HWND, theme: &Theme) {
        let mut before = before;
        for control in &self.controls {
            theme.put_on_paper(*control);
            let flags = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE;
            // SAFETY: valid windows; only their order changes.
            unsafe { SetWindowPos(*control, before, 0, 0, 0, 0, flags) };
            before = *control;
        }
        self.apply_font(theme);
    }

    pub(super) fn apply_font(&self, theme: &Theme) {
        for control in &self.controls {
            theme.font.apply(*control);
        }
        theme.apply_heading(self.title);
    }

    pub(super) fn name(&self, page: &str, title: &str, [back, today]: [&str; 2]) {
        name_group(self.group, page);
        set_text(self.title, &plain(title));
        set_text(self.back, back);
        set_text(self.today, today);
    }

    /// Puts the card at `area`, and the head of the page on it with some buttons on the right.
    /// Returns where the rest begins.
    pub(super) fn layout(
        &mut self,
        area: Area,
        buttons: &[(HWND, ButtonLook)],
        theme: &Theme,
    ) -> i32 {
        let s = |length| theme.font.scale(length);
        self.area = area;
        theme.place_ground(self.group, area, self.item_over);
        let part = |x, width| Area {
            x,
            y: area.y + s(PAD),
            width,
            height: s(LINE),
        };
        let mut right = area.x + area.width - s(PAD);
        for (button, look) in buttons.iter().rev() {
            let width = theme.width(&text_of(*button), *look);
            theme.place_button(*button, part(right - width, width));
            right -= width + s(GAP);
        }
        let width = theme.width(&text_of(self.back), BACK);
        let left = area.x + s(PAD - 4);
        theme.place_button(self.back, part(left, width));
        let left = left + width + s(GAP);
        place(self.title, part(left, (right - left).max(0)));
        area.y + s(PAD + LINE)
    }

    pub(super) fn has(&self, control: HWND) -> bool {
        self.controls.contains(&control)
    }

    /// Something from another window comes over the widget, or leaves it.
    pub(super) fn item_over(&mut self, over: bool, theme: &Theme) {
        self.item_over = over;
        theme.place_ground(self.group, self.area, over);
    }

    /// The user goes to another window.
    pub(super) fn leaves(&mut self) {
        // SAFETY: no arguments.
        let focus = unsafe { GetFocus() };
        self.left = Some(focus).filter(|f| self.controls.contains(f));
    }

    /// Puts the keyboard back to where it was; `false`: it was not here yet.
    pub(super) fn returns(&self) -> bool {
        let left = self.left.filter(|c| is_enabled(*c));
        if let Some(left) = left {
            // SAFETY: control of this thread.
            unsafe { SetFocus(left) };
        }
        left.is_some()
    }

    /// Destroys the controls.
    fn close(&self, theme: &Theme) {
        for control in &self.controls {
            theme.undress(*control);
            // SAFETY: created by this page on this thread, destroyed once.
            unsafe { DestroyWindow(*control) };
        }
    }

    /// Whether the title is not cut.
    #[cfg(test)]
    pub(super) fn title_fits(&self, theme: &Theme) -> bool {
        use super::test_picture::area_in;
        let area = area_in(self.window, self.title);
        let text = text_of(self.title);
        // Wrapped it would need another line.
        theme.heading_height(&text, area.right - area.left) == theme.heading_height(&text, 9999)
    }

    /// Without the group, which lies around the others.
    #[cfg(test)]
    pub(super) fn controls(&self) -> Vec<HWND> {
        self.controls.iter().skip(1).copied().collect()
    }
}

/// The page that is open.
pub(super) enum Panel {
    Dates(DatePanel),
    Month(MonthPanel),
    Timer(TimerPanel),
}

impl Panel {
    /// Opens the page of `view`, behind `before` in the order of the Tab key.
    pub(super) fn open(window: HWND, before: HWND, view: &PageView, theme: &Theme) -> Self {
        match view {
            PageView::Dates(_) => Self::Dates(DatePanel::open(window, before, theme)),
            PageView::Month(_) => Self::Month(MonthPanel::open(window, before, theme)),
            PageView::Timer(_) => Self::Timer(TimerPanel::open(window, before, theme)),
        }
    }

    /// Whether this is the page `view` needs.
    pub(super) fn is_for(&self, view: &PageView) -> bool {
        matches!(
            (self, view),
            (Self::Dates(_), PageView::Dates(_))
                | (Self::Month(_), PageView::Month(_))
                | (Self::Timer(_), PageView::Timer(_))
        )
    }

    pub(super) fn frame(&self) -> &PageFrame {
        match self {
            Self::Dates(page) => &page.frame,
            Self::Month(page) => &page.frame,
            Self::Timer(page) => &page.frame,
        }
    }

    pub(super) fn frame_mut(&mut self) -> &mut PageFrame {
        match self {
            Self::Dates(page) => &mut page.frame,
            Self::Month(page) => &mut page.frame,
            Self::Timer(page) => &mut page.frame,
        }
    }

    pub(super) fn show(&mut self, view: &PageView, language: UiLanguage, theme: &Theme) {
        match (self, view) {
            (Self::Dates(page), PageView::Dates(view)) => page.show(view),
            (Self::Month(page), PageView::Month(view)) => page.show(view, theme),
            (Self::Timer(page), PageView::Timer(view)) => page.show(view, language, theme),
            _ => {}
        }
    }

    pub(super) fn layout(&mut self, area: Area, theme: &Theme) {
        match self {
            Self::Dates(page) => page.layout(area, theme),
            Self::Month(page) => page.layout(area, theme),
            Self::Timer(page) => page.layout(area, theme),
        }
    }

    /// Another second is over.
    pub(super) fn tick(&self, language: UiLanguage, theme: &Theme) {
        if let Self::Timer(page) = self {
            page.tick(language, theme);
        }
    }

    pub(super) fn apply_font(&self, theme: &Theme) {
        self.frame().apply_font(theme);
        match self {
            Self::Dates(page) => page.apply_font(theme),
            Self::Month(_) => {}
            Self::Timer(_) => {}
        }
    }

    pub(super) fn take_focus(&self) {
        // Another day may have been chosen meanwhile: the keyboard goes to that one.
        let was_on_a_day = match self {
            Self::Dates(_) | Self::Timer(_) => false,
            Self::Month(page) => page.frame.left.is_some_and(|c| page.is_day(c)),
        };
        if !was_on_a_day && self.frame().returns() {
            return;
        }
        match self {
            Self::Dates(page) => page.take_focus(),
            Self::Month(page) => page.take_focus(),
            Self::Timer(page) => page.take_focus(),
        }
    }

    /// What a control that was used means.
    pub(super) fn input(&self, id: usize, code: u32) -> Option<WidgetInput> {
        match self {
            Self::Dates(page) => page.input(id, code),
            Self::Month(page) => page.input(id, code),
            Self::Timer(page) => page.input(id, code),
        }
    }

    /// What a key means before the controls see it; `repeated`: it is being held down.
    pub(super) fn key(&self, key: u16, repeated: bool) -> Option<WidgetInput> {
        match self {
            Self::Dates(_) => None,
            Self::Month(page) => page.key(key),
            Self::Timer(page) => page.key(key, repeated),
        }
    }

    /// What pressing the mouse at `point` of `control` means before the control sees it.
    pub(super) fn press(&self, control: HWND, point: POINT, theme: &Theme) -> Option<WidgetInput> {
        match self {
            Self::Dates(_) | Self::Month(_) => None,
            Self::Timer(page) => page.press(control, point, theme),
        }
    }

    /// What Esc and the way back mean.
    pub(super) fn closing(&self) -> WidgetInput {
        match self {
            Self::Dates(_) => DatePanel::closing(),
            Self::Month(_) => MonthPanel::closing(),
            Self::Timer(_) => TimerPanel::closing(),
        }
    }

    pub(super) fn close(self, theme: &Theme) {
        self.frame().close(theme);
    }
}
