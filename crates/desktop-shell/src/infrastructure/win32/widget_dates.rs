//! The page that converts dates: a row for the day, a row for the lunar date.

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Accessibility::NotifyWinEvent;
use windows_sys::Win32::UI::Controls::EM_SETSEL;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BN_CLICKED, BS_CHECKBOX, BS_PUSHBUTTON, EN_CHANGE, ES_AUTOHSCROLL, ES_NUMBER,
    EVENT_SYSTEM_ALERT, OBJID_CLIENT, WS_GROUP, WS_TABSTOP,
};

use super::controls::{
    Area, create, enable, is_checked, place, send, set_check, set_text, text_of,
};
use super::system;
use super::theme::{ButtonLook, FieldLook, Inside, Look, TextLook, Theme, icon};
use super::widget_page::{ID_BACK, ID_TODAY, LINE, PAD, PageFrame, SS_MIDDLE, SS_NOPREFIX, TODAY};
use crate::application::date_form::{DateInput, DatePart, DateRow, DateView, RowView};
use crate::application::month_page::MonthInput;
use crate::application::widget::WidgetInput;

/// Longest text of a box; the message is not in the bindings used here.
const EM_LIMITTEXT: u32 = 0x00C5;
const SS_OWNERDRAW: u32 = 0x000D;

const ID_LEAP: usize = 26;
const ID_MONTH: usize = 29;
/// The boxes, row by row.
const ID_FIRST_BOX: usize = 31;

/// Day, month and year, with the longest text and the width at 96 DPI.
const PARTS: [(DatePart, usize, i32); 3] = [
    (DatePart::Day, 2, 42),
    (DatePart::Month, 2, 42),
    (DatePart::Year, 4, 56),
];

// Lengths at 96 DPI.
const NAME: i32 = 76;
const SLASH: i32 = 14;
const BETWEEN: i32 = 8;
const ANSWER: i32 = 54;

const MONTH: ButtonLook = ButtonLook::Tint(icon::CALENDAR, false);

struct Row {
    row: DateRow,
    name: HWND,
    /// Names of the boxes for screen readers, without a size.
    parts: [HWND; 3],
    boxes: [HWND; 3],
    slashes: [HWND; 2],
    /// Of the view whose texts are in the boxes.
    filled: Option<u32>,
}

pub(super) struct DatePanel {
    pub(super) frame: PageFrame,
    month: HWND,
    rows: [Row; 2],
    weekday: HWND,
    leap: HWND,
    answer: HWND,
    hint: HWND,
}

impl DatePanel {
    pub(super) fn open(window: HWND, before: HWND, theme: &Theme) -> Self {
        let mut frame = PageFrame::new(window, theme);
        let month = frame.button("", BS_PUSHBUTTON, ID_MONTH, MONTH, theme);
        frame.add_today(theme);
        let quiet = Look::Text(TextLook::OnBoard(false));
        let line = SS_NOPREFIX | SS_MIDDLE;
        let solar = Row::open(window, &mut frame, DateRow::Solar, theme);
        let weekday = frame.text("", line, quiet, theme);
        let lunar = Row::open(window, &mut frame, DateRow::Lunar, theme);
        let leap = frame.button("", BS_CHECKBOX, ID_LEAP, ButtonLook::Check, theme);
        let answer = frame.text("", SS_OWNERDRAW, Look::Answer, theme);
        let hint = frame.text("", SS_NOPREFIX, quiet, theme);
        frame.complete(before, theme);
        let this = Self {
            frame,
            month,
            rows: [solar, lunar],
            weekday,
            leap,
            answer,
            hint,
        };
        this.apply_font(theme);
        this
    }

    pub(super) fn apply_font(&self, theme: &Theme) {
        for row in &self.rows {
            theme.apply_bold(row.name);
        }
    }

    /// Puts the keyboard where a date is typed.
    pub(super) fn take_focus(&self) {
        let [solar, _] = &self.rows;
        let [day, ..] = solar.boxes;
        // SAFETY: control of this thread.
        unsafe { SetFocus(day) };
        send(day, EM_SETSEL, 0, -1);
    }

    pub(super) fn show(&mut self, view: &DateView) {
        let l = &view.labels;
        self.frame.name(l.title, l.title, [l.back, l.today]);
        let [solar, lunar] = &mut self.rows;
        solar.show(&view.solar, l.rows[0], l.parts[0]);
        lunar.show(&view.lunar, l.rows[1], l.parts[1]);
        for (control, text) in [
            (self.month, l.month),
            (self.weekday, view.weekday),
            (self.leap, l.leap),
            (self.hint, l.hint),
        ] {
            set_text(control, text);
        }
        enable(self.leap, view.leap.enabled);
        set_check(self.leap, view.leap.on);
        let answer = view.answer.lines();
        if text_of(self.answer) != answer {
            set_text(self.answer, &answer);
            // The keyboard is somewhere else: screen readers have to be told.
            // SAFETY: plain values.
            unsafe { NotifyWinEvent(EVENT_SYSTEM_ALERT, self.answer, OBJID_CLIENT, 0) };
        }
    }

    pub(super) fn layout(&mut self, area: Area, theme: &Theme) {
        let buttons = [(self.month, MONTH), (self.frame.today, TODAY)];
        let top = self.frame.layout(area, &buttons, theme);
        let s = |length| theme.font.scale(length);
        let (left, right) = (area.x + s(PAD), area.x + area.width - s(PAD));
        let part = |x, y, width, height| Area {
            x,
            y,
            width,
            height,
        };
        let mut y = top + s(PAD);
        for (row, beside) in self.rows.iter().zip([self.weekday, self.leap]) {
            let x = row.layout((left, y), theme) + s(BETWEEN);
            let width = if beside == self.leap {
                theme.width(&text_of(beside), ButtonLook::Check)
            } else {
                right - x
            };
            place(beside, part(x, y, width.min(right - x), s(LINE)));
            y += s(LINE + BETWEEN);
        }
        y += s(BETWEEN);
        place(self.answer, part(left, y, right - left, s(ANSWER)));
        y += s(ANSWER + PAD);
        let rest = (area.y + area.height - s(4) - y).max(0);
        let height = theme.wrapped_height(&text_of(self.hint), right - left);
        place(self.hint, part(left, y, right - left, height.min(rest)));
    }

    pub(super) fn closing() -> WidgetInput {
        WidgetInput::Dates(DateInput::Close)
    }

    pub(super) fn input(&self, id: usize, code: u32) -> Option<WidgetInput> {
        if code == EN_CHANGE {
            let place = id.checked_sub(ID_FIRST_BOX)?;
            let row = self.rows.get(place / PARTS.len())?;
            let place = place % PARTS.len();
            let ((part, ..), field) = PARTS.get(place).zip(row.boxes.get(place))?;
            let typed = DateInput::Typed(row.row, *part, text_of(*field));
            return Some(WidgetInput::Dates(typed));
        }
        if code != BN_CLICKED {
            return None;
        }
        let input = match id {
            // It does not change by itself.
            ID_LEAP => DateInput::Leap(!is_checked(self.leap)),
            ID_TODAY => DateInput::Today(system::local_time()),
            ID_BACK => return Some(Self::closing()),
            ID_MONTH => {
                let open = MonthInput::Open(system::local_time());
                return Some(WidgetInput::Month(open));
            }
            _ => return None,
        };
        Some(WidgetInput::Dates(input))
    }

    /// What the answer says.
    #[cfg(test)]
    pub(super) fn told(&self) -> String {
        text_of(self.answer)
    }
}

impl Row {
    fn open(window: HWND, frame: &mut PageFrame, row: DateRow, theme: &Theme) -> Self {
        let line = SS_NOPREFIX | SS_MIDDLE;
        let ink = Look::Text(TextLook::OnBoard(true));
        let quiet = Look::Text(TextLook::OnBoard(false));
        let name = frame.text("", line | WS_GROUP, ink, theme);
        let first = match row {
            DateRow::Solar => ID_FIRST_BOX,
            DateRow::Lunar => ID_FIRST_BOX + PARTS.len(),
        };
        let mut slashes = Vec::with_capacity(2);
        let mut cells = (first..).zip(PARTS).map(|(id, (_, longest, _))| {
            if id > first {
                slashes.push(frame.text(&'/'.to_string(), line | 0x0001, quiet, theme));
            }
            // A box is named by the text before it.
            let part = frame.text("", SS_NOPREFIX, quiet, theme);
            #[allow(clippy::cast_sign_loss, reason = "style bits")]
            let style = (ES_NUMBER | ES_AUTOHSCROLL) as u32 | WS_TABSTOP;
            let field = frame.add(create(window, "EDIT", "", style, id));
            send(field, EM_LIMITTEXT, longest, 0);
            (part, field)
        });
        let mut next = || cells.next().unwrap_or_default();
        let (day, month, year) = (next(), next(), next());
        drop(cells);
        let mut slashes = slashes.into_iter();
        let mut slash = || slashes.next().unwrap_or_default();
        Self {
            row,
            name,
            parts: [day.0, month.0, year.0],
            boxes: [day.1, month.1, year.1],
            slashes: [slash(), slash()],
            filled: None,
        }
    }

    fn show(&mut self, view: &RowView, name: &str, parts: [&str; 3]) {
        set_text(self.name, name);
        for (control, text) in self.parts.into_iter().zip(parts) {
            set_text(control, text);
        }
        if self.filled != Some(view.filled) {
            self.filled = Some(view.filled);
            for (field, text) in self.boxes.into_iter().zip(&view.fields) {
                set_text(field, text);
            }
        }
    }

    /// Returns where the row ends.
    fn layout(&self, (left, y): (i32, i32), theme: &Theme) -> i32 {
        let s = |length| theme.font.scale(length);
        let part = |x, width| Area {
            x,
            y,
            width: s(width),
            height: s(LINE),
        };
        place(self.name, part(left, NAME));
        let mut x = left + s(NAME);
        let mut slashes = self.slashes.into_iter();
        for (field, (_, _, width)) in self.boxes.into_iter().zip(PARTS) {
            theme.place_field(field, part(x, width), FieldLook::Input, Inside::Line);
            x += s(width);
            if let Some(slash) = slashes.next() {
                place(slash, part(x, SLASH));
                x += s(SLASH);
            }
        }
        x
    }
}
