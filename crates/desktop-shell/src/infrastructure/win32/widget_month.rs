//! The page with the calendar of a month. Every day is a standard choice of Windows painted by
//! OKey, so the keyboard and screen readers can use it.

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetFocus, SetFocus, VK_DOWN, VK_LEFT, VK_NEXT, VK_PRIOR, VK_RIGHT, VK_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BN_CLICKED, BS_AUTORADIOBUTTON, BS_PUSHBUTTON, BS_PUSHLIKE, WS_GROUP,
};

use super::controls::{Area, enable, is_checked, make_tab_stop, place, set_check, set_text, show};
use super::system;
use super::theme::{ButtonLook, Look, TextLook, Theme, icon};
use super::widget_page::{ID_BACK, ID_TODAY, PAD, PageFrame, SS_MIDDLE, SS_NOPREFIX, TODAY};
use crate::application::month_page::{MOST_DAYS, MonthInput, MonthView, WEEK};
use crate::application::widget::WidgetInput;

const SS_CENTER: u32 = 0x0001;
const SS_OWNERDRAW: u32 = 0x000D;

const ID_EARLIER: usize = 41;
const ID_LATER: usize = 42;
const ID_FIRST_DAY: usize = 100;

// Lengths at 96 DPI.
const WEEKDAY: i32 = 20;
/// The two blocks about the chosen day, clear of the days and of the edge of the card.
const DETAIL: i32 = 40;
const ABOVE_DETAIL: i32 = 6;
const BELOW_DETAIL: i32 = 10;
const GAP: i32 = 6;

const EARLIER: ButtonLook = ButtonLook::Flat(icon::EARLIER);
const LATER: ButtonLook = ButtonLook::Flat(icon::LATER);

pub(super) struct MonthPanel {
    pub(super) frame: PageFrame,
    earlier: HWND,
    later: HWND,
    weekdays: Vec<HWND>,
    days: Vec<HWND>,
    details: [HWND; 2],
    /// Places in use.
    count: usize,
    selected: usize,
}

impl MonthPanel {
    pub(super) fn open(window: HWND, before: HWND, theme: &Theme) -> Self {
        let mut frame = PageFrame::new(window, theme);
        let earlier = frame.button("", BS_PUSHBUTTON, ID_EARLIER, EARLIER, theme);
        let later = frame.button("", BS_PUSHBUTTON, ID_LATER, LATER, theme);
        frame.add_today(theme);
        let line = SS_NOPREFIX | SS_MIDDLE;
        let weekdays = (1..=WEEK).map(|day| {
            let look = if day == WEEK {
                TextLook::Sunday
            } else {
                TextLook::OnBoard(false)
            };
            frame.text("", line | SS_CENTER, Look::Text(look), theme)
        });
        let weekdays = weekdays.collect();
        let days = (0..MOST_DAYS).map(|place| {
            let group = if place == 0 {
                WS_GROUP.cast_signed()
            } else {
                0
            };
            let style = BS_AUTORADIOBUTTON | BS_PUSHLIKE | group;
            frame.button("", style, ID_FIRST_DAY + place, ButtonLook::Day, theme)
        });
        let days = days.collect();
        let details = [WS_GROUP, 0].map(|group| {
            let look = Look::Fact;
            frame.text("", SS_OWNERDRAW | group, look, theme)
        });
        frame.complete(before, theme);
        Self {
            frame,
            earlier,
            later,
            weekdays,
            days,
            details,
            count: 0,
            selected: 0,
        }
    }

    pub(super) fn is_day(&self, control: HWND) -> bool {
        self.days.contains(&control)
    }

    /// Puts the keyboard on the chosen day.
    pub(super) fn take_focus(&self) {
        if let Some(day) = self.days.get(self.selected) {
            // SAFETY: control of this thread.
            unsafe { SetFocus(*day) };
        }
    }

    pub(super) fn show(&mut self, view: &MonthView, theme: &Theme) {
        // SAFETY: no arguments.
        let focus = unsafe { GetFocus() };
        let l = &view.labels;
        self.frame.name(l.page, &view.title, [l.back, l.today]);
        set_text(self.earlier, l.earlier);
        set_text(self.later, l.later);
        for (control, text) in self.weekdays.iter().zip(l.weekdays) {
            set_text(*control, text);
        }
        for (control, (name, value)) in self.details.into_iter().zip(&view.details) {
            set_text(control, &format!("{name}\n{value}"));
        }
        for (place, control) in self.days.iter().enumerate() {
            let day = view.days.get(place).and_then(Option::as_ref);
            if let Some(day) = day {
                set_text(*control, &day.name);
                theme.show_day(*control, day);
            }
            let is_selected = place == view.selected;
            // Setting it draws the button again, also when nothing changes.
            if is_checked(*control) != is_selected {
                set_check(*control, is_selected);
            }
            // One stop of the Tab key for all of them.
            make_tab_stop(*control, is_selected);
            show(*control, day.is_some());
        }
        self.count = view.days.len();
        self.selected = view.selected;
        // The keyboard stays on the chosen day, and goes there from a button that is over.
        let ends = [
            (self.earlier, view.has_earlier),
            (self.later, view.has_later),
        ];
        let is_over = ends.iter().any(|(c, there)| *c == focus && !there);
        if is_over || self.days.contains(&focus) {
            self.take_focus();
        }
        for (control, is_there) in ends {
            enable(control, is_there);
        }
    }

    pub(super) fn layout(&mut self, area: Area, theme: &Theme) {
        let buttons = [
            (self.earlier, EARLIER),
            (self.later, LATER),
            (self.frame.today, TODAY),
        ];
        let top = self.frame.layout(area, &buttons, theme);
        let s = |length| theme.font.scale(length);
        let (left, width) = (area.x + s(GAP), area.width - 2 * s(GAP));
        // Rounded one by one: the columns end where the card does.
        let column = |i: i32| left + width * i / 7;
        let y = top + s(4);
        for (i, control) in (0..).zip(&self.weekdays) {
            let area = Area {
                x: column(i),
                y,
                width: column(i + 1) - column(i),
                height: s(WEEKDAY),
            };
            place(*control, area);
        }
        let top = y + s(WEEKDAY);
        let bottom = area.y + area.height - s(BELOW_DETAIL + DETAIL);
        let rows = i32::try_from(self.count.div_ceil(WEEK)).unwrap_or(1).max(1);
        let row = |i: i32| top + (bottom - s(ABOVE_DETAIL) - top).max(0) * i / rows;
        for (i, control) in (0..).zip(&self.days) {
            let (x, y) = (i % 7, i / 7);
            let area = if y < rows {
                Area {
                    x: column(x),
                    y: row(y),
                    width: column(x + 1) - column(x),
                    height: row(y + 1) - row(y),
                }
            } else {
                Area::default()
            };
            place(*control, area);
        }
        let width = (area.width - 2 * s(PAD) - s(GAP)) / 2;
        for (i, control) in (0..).zip(self.details) {
            let area = Area {
                x: area.x + s(PAD) + i * (width + s(GAP)),
                y: bottom,
                width,
                height: s(DETAIL),
            };
            place(control, area);
        }
    }

    pub(super) fn closing() -> WidgetInput {
        WidgetInput::Month(MonthInput::Close)
    }

    pub(super) fn input(&self, id: usize, code: u32) -> Option<WidgetInput> {
        if code != BN_CLICKED {
            return None;
        }
        let input = match id {
            ID_EARLIER => MonthInput::Step(-1),
            ID_LATER => MonthInput::Step(1),
            ID_TODAY => MonthInput::Today(system::local_time()),
            ID_BACK => return Some(Self::closing()),
            _ => {
                let place = id.checked_sub(ID_FIRST_DAY)?;
                // Windows reports it also when the keyboard arrives there.
                if place >= self.count || place == self.selected {
                    return None;
                }
                MonthInput::Pick(place)
            }
        };
        Some(WidgetInput::Month(input))
    }

    /// The arrows go on into the next month, which the standard choice would not do.
    pub(super) fn key(&self, key: u16) -> Option<WidgetInput> {
        // SAFETY: no arguments.
        let on_a_day = self.days.contains(&unsafe { GetFocus() });
        let week = 7;
        let input = match key {
            VK_PRIOR => MonthInput::Step(-1),
            VK_NEXT => MonthInput::Step(1),
            VK_LEFT if on_a_day => MonthInput::Move(-1),
            VK_RIGHT if on_a_day => MonthInput::Move(1),
            VK_UP if on_a_day => MonthInput::Move(-week),
            VK_DOWN if on_a_day => MonthInput::Move(week),
            _ => return None,
        };
        Some(WidgetInput::Month(input))
    }

    /// The blocks about the chosen day.
    #[cfg(test)]
    pub(super) fn details(&self) -> [HWND; 2] {
        self.details
    }

    /// Whether nothing in them is cut.
    #[cfg(test)]
    pub(super) fn texts_fit(&self, theme: &Theme) -> bool {
        self.details.iter().all(|c| theme.fact_fits(*c))
    }

    /// The days that are shown.
    #[cfg(test)]
    pub(super) fn days(&self) -> &[HWND] {
        &self.days[..self.count]
    }
}
