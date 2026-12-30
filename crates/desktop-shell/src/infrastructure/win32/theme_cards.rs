//! Small cards OKey paints as a whole: the date with the time, the answer of the
//! date converter, a text with an icon. Each is a standard text of Windows, so screen readers
//! read it and the mouse goes through it.

use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    DT_CENTER, DT_END_ELLIPSIS, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK,
    HDC, HFONT, InvalidateRect,
};

use windows_sys::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_FOCUS, ODS_NOFOCUSRECT, ODS_SELECTED};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowRect, WM_GETFONT};

use super::ground::{card, raised, resting, scale_of, without_shadow};
use super::{ButtonState, Fonts, INNER_RADIUS, RADIUS, Theme, entry_text, first_line, icon};
use crate::application::clock::ClockWords;
use crate::application::countdown::figures;
use crate::application::month_page::DayView;
use crate::infrastructure::win32::controls::{Font, send, set_text, text_width};
use crate::infrastructure::win32::paint::{Colors, draw_icon, draw_text, fill, frame, inset};
use crate::infrastructure::win32::surface::{self, Shape, Surface};

// Lengths at 96 DPI.
const ICON: i32 = 16;
const LEFT: i32 = 9;
const BESIDE_ICON: i32 = 6;
/// Between the date and the lunar date, and right of them.
const BESIDE_DATE: i32 = 7;
/// Right of the time.
const BESIDE_TIME: i32 = 3;
/// Inside of the box with the time.
const TIME_PAD: i32 = 5;
const PAD: i32 = 14;
const SMALL_ICON: i32 = 13;
const BESIDE_SMALL_ICON: i32 = 4;
/// Between the time and what is left of the countdown.
const BESIDE_CLOCK: i32 = 6;

/// Sizes only the cards need, made when the first one is painted.
pub(super) struct CardFonts {
    /// The choice of a mode, and of a typing method.
    pub(super) mode: Font,
    pub(super) mode_bold: Font,
    time: Font,
    small: Font,
    /// The lunar date of the chosen day.
    small_bold: Font,
    small_icons: Option<Font>,
    /// The time left of a countdown.
    left: Font,
}

impl CardFonts {
    pub(super) fn new(dpi: u32) -> Self {
        Self {
            mode: Font::small(dpi, 117),
            mode_bold: Font::bold(dpi, 117),
            time: Font::bold(dpi, 108),
            small: Font::small(dpi, 83),
            small_bold: Font::bold(dpi, 92),
            small_icons: Font::icons(dpi, SMALL_ICON),
            left: Font::bold(dpi, 400),
        }
    }
}

/// Whether there is an icon before them, the date, and the lunar date.
type Dates = (bool, String, Option<String>);

/// What the card with the time shows.
pub(super) struct Today {
    /// The control that is this card.
    control: HWND,
    /// "09:46".
    clock: String,
    dates: Dates,
    card: TodayCard,
    /// Pixels on the left with the dates: a click there opens the calendar.
    block: i32,
    /// Width of the time with the countdown: a click there opens its page.
    time: i32,
}

/// A part of the card that can be clicked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum CardPart {
    /// Both dates.
    Dates,
    /// The time, with the countdown beside it.
    Time,
}

/// The countdown or the stopwatch beside the time. Its text is only shown when it is set.
pub(in super::super) struct TimerFace {
    pub(in super::super) text: String,
    /// Counting, or over.
    pub(in super::super) is_set: bool,
    pub(in super::super) is_over: bool,
}

/// What is on the card besides the clock.
pub(in super::super) struct TodayCard {
    /// Pixels on the right that belong to a button.
    pub(in super::super) room: i32,
    /// The part whose page is open.
    pub(in super::super) open: Option<CardPart>,
    /// `None`: the time stands alone.
    pub(in super::super) timer: Option<TimerFace>,
}

const LINE: u32 = DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX;

impl Theme {
    /// Shows a day of the calendar on its button.
    pub(in super::super) fn show_day(&self, control: HWND, day: &DayView) {
        let old = self.inner.days.borrow_mut().insert(control, day.clone());
        if old.as_ref() != Some(day) {
            // SAFETY: valid control; it is drawn again.
            unsafe { InvalidateRect(control, std::ptr::null(), 0) };
        }
    }

    /// Room for the icon, the date and the lunar date beside each other.
    fn width_of_the_dates(&self, (icon, date, lunar): &Dates) -> i32 {
        let bold = &self.inner.fonts.borrow().bold;
        let date = bold.label_size(self.window, date).0;
        let lunar = lunar
            .as_ref()
            .map_or(0, |l| self.text_width(l) + self.font.scale(BESIDE_DATE));
        let icon = if *icon { ICON + BESIDE_ICON } else { 0 };
        self.font.scale(LEFT + icon + BESIDE_DATE) + date + lunar
    }

    /// The dates as long as `room` allows. What the calendar tells or shows goes first: the
    /// lunar year, the weekday, the icon.
    fn dates_for(&self, words: ClockWords, room: i32) -> Dates {
        let ClockWords {
            date,
            day,
            lunar,
            lunar_day,
            ..
        } = words;
        let longer = [
            (true, date.clone(), lunar),
            (true, date, lunar_day.clone()),
            (true, day.clone(), lunar_day.clone()),
        ];
        let fits = |dates: &Dates| self.width_of_the_dates(dates) <= room;
        let found = longer.into_iter().find(fits);
        found.unwrap_or((false, day, lunar_day))
    }

    /// Whether the dates that are shown have less room than they need.
    #[cfg(test)]
    pub(in super::super) fn dates_are_cut(&self) -> bool {
        self.inner
            .today
            .borrow()
            .as_ref()
            .is_some_and(|t| self.width_of_the_dates(&t.dates) > t.block)
    }

    fn width_of_the_time(&self, clock: &str, timer: Option<&TimerFace>) -> i32 {
        let fonts = self.inner.fonts.borrow();
        let s = |length| self.font.scale(length);
        let clock = fonts.cards().time.label_size(self.window, clock).0;
        let icon = s(SMALL_ICON + BESIDE_SMALL_ICON);
        let more = match timer {
            Some(timer) if timer.is_set => {
                let left = fonts.bold.label_size(self.window, &timer.text).0;
                s(BESIDE_CLOCK) + icon + left
            }
            Some(_) => icon,
            None => 0,
        };
        clock + more + 2 * s(TIME_PAD)
    }

    /// A part of the card `control`, on the screen. `None`: it is not there.
    pub(in super::super) fn part_on_screen(&self, control: HWND, part: CardPart) -> Option<RECT> {
        let today = self.inner.today.borrow();
        let today = today.as_ref()?;
        let mut rect = RECT::default();
        // SAFETY: `rect` is valid for writes.
        unsafe { GetWindowRect(control, &mut rect) };
        let seen = without_shadow(rect, |l| self.font.scale(l));
        match part {
            CardPart::Dates => Some(RECT {
                right: seen.left + today.block,
                ..seen
            }),
            CardPart::Time => {
                today.card.timer.as_ref()?;
                Some(today.time_box(seen, |l| self.font.scale(l)))
            }
        }
    }

    /// Whether the words of a block are there in full.
    #[cfg(test)]
    pub(in super::super) fn fact_fits(&self, control: HWND) -> bool {
        let mut rect = RECT::default();
        // SAFETY: `rect` is valid for writes.
        unsafe { GetWindowRect(control, &mut rect) };
        let fonts = self.inner.fonts.borrow();
        let room = rect.right - rect.left - 2 * self.font.scale(FACT_PAD);
        let text = crate::infrastructure::win32::controls::text_of(control);
        let mut lines = text.lines();
        [&fonts.cards().small, &fonts.bold].into_iter().all(|font| {
            let line = lines.next().unwrap_or_default();
            font.label_size(self.window, line).0 <= room
        })
    }

    /// Shows a time on its card; `spoken` is the same for screen readers.
    pub(in super::super) fn show_today(
        &self,
        control: HWND,
        words: ClockWords,
        spoken: &str,
        card: TodayCard,
    ) {
        let clock = words.time.clone();
        let time = self.width_of_the_time(&clock, card.timer.as_ref());
        let mut whole = RECT::default();
        // SAFETY: `whole` is valid for writes.
        unsafe { GetWindowRect(control, &mut whole) };
        let s = |length| self.font.scale(length);
        let seen = without_shadow(whole, s);
        // Long dates end where the time begins.
        let free = (seen.right - seen.left - card.room - time - s(BESIDE_TIME)).max(0);
        let dates = self.dates_for(words, free);
        let block = self.width_of_the_dates(&dates).min(free);
        let today = Today {
            control,
            clock,
            dates,
            card,
            block,
            time,
        };
        self.inner.today.replace(Some(today));
        set_text(control, spoken);
        // SAFETY: valid control; it is drawn again.
        unsafe { InvalidateRect(control, std::ptr::null(), 0) };
    }
}

impl Today {
    /// Where the time stands with the countdown, on a card that is seen at `seen`.
    fn time_box(&self, seen: RECT, s: impl Fn(i32) -> i32) -> RECT {
        let right = seen.right - self.card.room - s(BESIDE_TIME);
        RECT {
            left: right - self.time,
            top: seen.top + s(3),
            right,
            bottom: seen.bottom - s(3),
        }
    }
}

/// The ground of a part that is open or has something to say.
fn draw_part(dc: HDC, rect: RECT, (fill, edge): (u32, Option<u32>), fonts: &Fonts) {
    let s = |length| fonts.bold.scale(length);
    let part = Surface {
        border: edge.map(|e| (e, s(1).max(1))),
        ..plain(rect, s(INNER_RADIUS), fill)
    };
    surface::paint(dc, rect, Colors::now().paper, s(INNER_RADIUS + 2), &[part]);
}

/// The time, and beside it the countdown.
fn draw_time(dc: HDC, place: RECT, today: &Today, fonts: &Fonts) {
    let colors = Colors::now();
    let s = |length| fonts.bold.scale(length);
    let own = fonts.cards();
    let is_open = today.card.open == Some(CardPart::Time);
    let (notice, notice_ground) = colors.notice;
    let timer = today.card.timer.as_ref();
    let is_set = timer.is_some_and(|t| t.is_set);
    let is_over = timer.is_some_and(|t| t.is_over);
    if is_over {
        draw_part(dc, place, (notice_ground, Some(notice)), fonts);
    } else if is_open || is_set {
        let edge = is_open.then_some(colors.accent);
        draw_part(dc, place, (colors.lit, edge), fonts);
    }
    let mut left = place.left + s(TIME_PAD);
    let clock_ink = (own.time.handle(), colors.accent);
    let clock = |left| {
        let place = RECT { left, ..place };
        draw_text(dc, &today.clock, place, clock_ink, LINE);
        text_width(dc, own.time.handle(), &today.clock)
    };
    if is_set {
        left += clock(left) + s(BESIDE_CLOCK);
    }
    if timer.is_some() {
        let color = match (is_over, is_set) {
            (true, _) => notice,
            (false, true) => colors.accent,
            (false, false) => colors.quiet,
        };
        if let Some(icons) = &own.small_icons {
            let icon = RECT {
                left,
                right: left + s(SMALL_ICON),
                ..place
            };
            draw_icon(dc, icon::STOPWATCH, icon, (icons.handle(), color));
        }
        left += s(SMALL_ICON + BESIDE_SMALL_ICON);
        if let Some(timer) = timer.filter(|_| is_set) {
            let text = RECT { left, ..place };
            draw_text(dc, &timer.text, text, (fonts.bold.handle(), color), LINE);
        }
    }
    if !is_set {
        clock(left);
    }
}

/// What a button over a part of the card shows: the same as the card, and the keyboard.
pub(super) fn draw_part_of_today(
    dc: HDC,
    (part, focus): (HWND, bool),
    today: &Today,
    normal: HFONT,
    fonts: &Fonts,
) {
    let (mut whole, mut own) = (RECT::default(), RECT::default());
    // SAFETY: both are valid for writes.
    unsafe {
        GetWindowRect(today.control, &mut whole);
        GetWindowRect(part, &mut own);
    }
    let card = RECT {
        left: whole.left - own.left,
        top: whole.top - own.top,
        right: whole.right - own.left,
        bottom: whole.bottom - own.top,
    };
    draw_today(dc, card, today, normal, fonts);
    if focus {
        let inside = RECT {
            left: 0,
            top: 0,
            right: own.right - own.left,
            bottom: own.bottom - own.top,
        };
        frame(dc, inset(inside, fonts.bold.scale(1)), Colors::now().ink);
    }
}

pub(super) fn draw_today(dc: HDC, rect: RECT, today: &Today, normal: HFONT, fonts: &Fonts) {
    let colors = Colors::now();
    let s = |length| fonts.bold.scale(length);
    let seen = without_shadow(rect, s);
    let ground = card(seen, colors, fonts, resting(scale_of(&fonts.bold)));
    surface::paint(dc, rect, colors.face, s(RADIUS + 6), &[ground]);
    if today.card.open == Some(CardPart::Dates) {
        // Like the button beside it while its page is there.
        let block = RECT {
            left: seen.left + s(3),
            top: seen.top + s(3),
            right: seen.left + today.block,
            bottom: seen.bottom - s(3),
        };
        draw_part(dc, block, (colors.lit, Some(colors.accent)), fonts);
    }
    let mut left = seen.left + s(LEFT);
    let (has_icon, date, lunar) = &today.dates;
    if let Some(icons) = fonts.icons.as_ref().filter(|_| *has_icon) {
        let place = RECT {
            left,
            right: left + s(ICON),
            ..seen
        };
        draw_icon(dc, icon::CALENDAR, place, (icons.handle(), colors.accent));
    }
    if *has_icon {
        left += s(ICON + BESIDE_ICON);
    }
    let dates = RECT {
        left,
        right: seen.left + today.block,
        ..seen
    };
    let ink = (fonts.bold.handle(), colors.ink);
    draw_text(dc, date, dates, ink, LINE | DT_END_ELLIPSIS);
    if let Some(lunar) = lunar {
        let beside = text_width(dc, fonts.bold.handle(), date) + s(BESIDE_DATE);
        let place = RECT {
            left: left + beside,
            ..dates
        };
        let ink = (normal, colors.quiet);
        draw_text(dc, lunar, place, ink, LINE | DT_END_ELLIPSIS);
    }
    draw_time(dc, today.time_box(seen, s), today, fonts);
}

fn plain(rect: RECT, radius: i32, fill: u32) -> Surface {
    Surface {
        shape: Shape::of(rect, radius),
        fill,
        border: None,
        lift: None,
    }
}

/// The answer of the date converter, on the white board: both dates and what else there is to
/// know, or one sentence when there is none.
pub(super) fn draw_answer(dc: HDC, rect: RECT, text: &str, normal: HFONT, fonts: &Fonts) {
    let colors = Colors::now();
    let s = |length| fonts.bold.scale(length);
    let ground = Surface {
        border: (!colors.shadows).then_some((colors.line, s(1).max(1))),
        ..plain(rect, s(RADIUS), colors.lit)
    };
    surface::paint(dc, rect, colors.paper, s(RADIUS + 2), &[ground]);
    let inside = RECT {
        left: rect.left + s(PAD),
        right: rect.right - s(PAD),
        top: rect.top + s(8),
        bottom: rect.bottom - s(8),
    };
    let Some((dates, more)) = text.split_once('\n') else {
        draw_text(
            dc,
            text,
            inside,
            (normal, colors.ink),
            DT_NOPREFIX | DT_WORDBREAK,
        );
        return;
    };
    let middle = i32::midpoint(inside.top, inside.bottom);
    let upper = RECT {
        bottom: middle,
        ..inside
    };
    let lower = RECT {
        top: middle,
        ..inside
    };
    let format = LINE | DT_END_ELLIPSIS;
    let ink = (fonts.bold.handle(), colors.accent);
    draw_text(dc, dates, upper, ink, format);
    draw_text(dc, more, lower, (normal, colors.ink), format);
}

/// Room beside the words of a block.
const FACT_PAD: i32 = 10;

/// A name and below it a value, as a block on the white board.
pub(super) fn draw_fact(dc: HDC, rect: RECT, text: &str, fonts: &Fonts) {
    let colors = Colors::now();
    let s = |length| fonts.bold.scale(length);
    let ground = Surface {
        border: (!colors.shadows).then_some((colors.line, s(1).max(1))),
        ..plain(rect, s(INNER_RADIUS), colors.lit)
    };
    surface::paint(dc, rect, colors.paper, s(INNER_RADIUS + 2), &[ground]);
    let (name, value) = text.split_once('\n').unwrap_or(("", text));
    let inside = RECT {
        left: rect.left + s(FACT_PAD),
        right: rect.right - s(FACT_PAD),
        top: rect.top + s(4),
        bottom: rect.bottom - s(4),
    };
    let middle = inside.top + (inside.bottom - inside.top) * 9 / 20;
    let upper = RECT {
        bottom: middle,
        ..inside
    };
    let lower = RECT {
        top: middle,
        ..inside
    };
    let format = LINE | DT_END_ELLIPSIS;
    let small = fonts.cards().small.handle();
    draw_text(dc, name, upper, (small, colors.quiet), format);
    draw_text(
        dc,
        value,
        lower,
        (fonts.bold.handle(), colors.accent),
        format,
    );
}

/// What a countdown will do, or what is wrong with the number.
pub(super) fn draw_note(dc: HDC, rect: RECT, text: &str, normal: HFONT, fonts: &Fonts) {
    let colors = Colors::now();
    let s = |length| fonts.bold.scale(length);
    let Some((first, second)) = text.split_once('\n') else {
        let (notice, ground) = colors.notice;
        draw_part(dc, rect, (ground, Some(notice)), fonts);
        let place = inset_sides(rect, s(PAD));
        draw_text(dc, text, place, (normal, notice), LINE | DT_END_ELLIPSIS);
        return;
    };
    let edge = (!colors.shadows).then_some(colors.line);
    draw_part(dc, rect, (colors.lit, edge), fonts);
    draw_two_lines(
        dc,
        inset_sides(rect, s(PAD)),
        [(first, normal, colors.ink), (second, normal, colors.quiet)],
        s(8),
    );
}

/// A countdown is over: the news, and its details.
pub(super) fn draw_over(dc: HDC, rect: RECT, text: &str, normal: HFONT, fonts: &Fonts) {
    let (notice, ground) = Colors::now().notice;
    let s = |length| fonts.bold.scale(length);
    draw_part(dc, rect, (ground, Some(notice)), fonts);
    let (first, second) = text.split_once('\n').unwrap_or((text, ""));
    draw_two_lines(
        dc,
        inset_sides(rect, s(PAD)),
        [
            (first, fonts.heading.handle(), notice),
            (second, normal, Colors::now().ink),
        ],
        s(8),
    );
}

fn inset_sides(rect: RECT, by: i32) -> RECT {
    RECT {
        left: rect.left + by,
        right: rect.right - by,
        ..rect
    }
}

fn draw_two_lines(dc: HDC, rect: RECT, lines: [(&str, HFONT, u32); 2], above: i32) {
    let middle = i32::midpoint(rect.top, rect.bottom);
    let [first, second] = lines;
    let upper = RECT {
        top: rect.top + above,
        bottom: middle,
        ..rect
    };
    let lower = RECT {
        top: middle,
        bottom: rect.bottom - above,
        ..rect
    };
    for ((text, font, ink), place) in [(first, upper), (second, lower)] {
        draw_text(dc, text, place, (font, ink), LINE | DT_END_ELLIPSIS);
    }
}

/// The time left of a countdown in large figures, when it ends, and how far it is; without
/// `done` the time of a stopwatch.
pub(super) fn draw_remaining(
    dc: HDC,
    rect: RECT,
    (text, done): (&str, Option<u16>),
    normal: HFONT,
    fonts: &Fonts,
) {
    let colors = Colors::now();
    let s = |length| fonts.bold.scale(length);
    fill(dc, rect, colors.paper);
    let (left, details) = text.split_once('\n').unwrap_or((text, ""));
    let figures = RECT {
        bottom: rect.top + s(76),
        ..rect
    };
    let ink = (fonts.cards().left.handle(), colors.accent);
    draw_text(dc, left, figures, ink, LINE | DT_CENTER);
    let line = RECT {
        top: figures.bottom,
        bottom: figures.bottom + s(24),
        ..rect
    };
    draw_text(dc, details, line, (normal, colors.quiet), LINE | DT_CENTER);
    let Some(done) = done else {
        return;
    };
    let bar = inset_sides(
        RECT {
            top: line.bottom + s(8),
            bottom: line.bottom + s(14),
            ..rect
        },
        s(38),
    );
    let width = (bar.right - bar.left) * i32::from(done.min(1000)) / 1000;
    let part = RECT {
        // Round at both ends from the beginning on.
        right: bar.left + width.max(s(6)),
        ..bar
    };
    let edge = (!colors.shadows).then_some((colors.line, s(1).max(1)));
    let whole = Surface {
        border: edge,
        ..plain(bar, s(3), colors.track)
    };
    surface::paint(dc, bar, colors.paper, s(4), &[whole]);
    let over = plain(part, s(3), colors.accent);
    surface::paint(dc, part, colors.paper, s(4), &[over]);
}

/// The second line of a text, quiet and in the middle.
pub(super) fn draw_below_first(dc: HDC, rect: RECT, text: &str, normal: HFONT) {
    let colors = Colors::now();
    fill(dc, rect, colors.paper);
    let line = text.lines().nth(1).unwrap_or("");
    draw_text(dc, line, rect, (normal, colors.quiet), LINE | DT_CENTER);
}

/// Width of the place at the start of a row that starts and pauses it, at 96 DPI.
pub(in super::super) const ROW_ICON_ROOM: i32 = 36;

/// What a row of [`super::Look::Timed`] shows beside its name, kept by the list with the row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in super::super) struct TimedRow {
    pub(in super::super) seconds: u64,
    pub(in super::super) is_running: bool,
}

impl TimedRow {
    /// As the one number a list keeps with a row.
    pub(in super::super) fn packed(self) -> LPARAM {
        // At most 359,999 seconds.
        let number = self.seconds << 1 | u64::from(self.is_running);
        LPARAM::try_from(number).unwrap_or(0)
    }

    fn unpacked(number: usize) -> Self {
        Self {
            seconds: number as u64 >> 1,
            is_running: number & 1 != 0,
        }
    }
}

/// A row of [`super::Look::Timed`]: what a click on its icon does, its name, its time. Each is a
/// block of its own; the chosen one has the color of what is chosen.
pub(super) fn draw_timed(request: &DRAWITEMSTRUCT, fonts: &Fonts) {
    let colors = Colors::now();
    let s = |length| fonts.bold.scale(length);
    let (dc, rect) = (request.hDC, request.rcItem);
    fill(dc, rect, colors.paper);
    // -1: an empty list that has the keyboard.
    let Some(index) = usize::try_from(request.itemID.cast_signed()).ok() else {
        return;
    };
    let row = TimedRow::unpacked(request.itemData);
    let is_chosen = request.itemState & ODS_SELECTED != 0;
    let place = without_shadow(rect, s);
    let (back, ink, time_ink) = match (is_chosen, row.is_running) {
        (true, _) => (colors.accent, colors.on_accent, colors.on_accent),
        (false, true) => (colors.paper, colors.ink, colors.accent),
        (false, false) => (colors.paper, colors.ink, colors.quiet),
    };
    let block = Surface {
        border: (!is_chosen).then_some((colors.soft, s(1).max(1))),
        lift: colors.shadows.then_some(resting(scale_of(&fonts.bold))),
        ..plain(place, s(INNER_RADIUS), back)
    };
    surface::paint(dc, rect, colors.paper, s(RADIUS + 4), &[block]);
    if let Some(font) = &fonts.icons {
        let button = RECT {
            right: rect.left + s(ROW_ICON_ROOM),
            ..place
        };
        let shown = if row.is_running {
            icon::PAUSE
        } else {
            icon::PLAY
        };
        let tint = if is_chosen { ink } else { colors.accent };
        draw_icon(dc, shown, button, (font.handle(), tint));
    }
    let text = RECT {
        left: rect.left + s(ROW_ICON_ROOM + 4),
        right: place.right - s(PAD),
        ..place
    };
    let normal = send(request.hwndItem, WM_GETFONT, 0, 0) as HFONT;
    let font = if is_chosen {
        fonts.bold.handle()
    } else {
        normal
    };
    let name = entry_text(request.hwndItem, index);
    draw_text(dc, first_line(&name), text, (font, ink), LINE);
    let time = (fonts.bold.handle(), time_ink);
    draw_text(dc, &figures(row.seconds), text, time, LINE | DT_RIGHT);
    let has_keyboard = request.itemState & ODS_FOCUS != 0;
    if has_keyboard && request.itemState & ODS_NOFOCUSRECT == 0 {
        frame(dc, inset(place, s(2)), ink);
    }
}

/// A day of the calendar: the day, and beside it, smaller, the one of the lunar month.
pub(super) fn draw_day(
    dc: HDC,
    rect: RECT,
    (day, state): (&DayView, ButtonState),
    normal: HFONT,
    fonts: &Fonts,
) {
    let colors = Colors::now();
    let s = |length| fonts.bold.scale(length);
    let line = s(1).max(1);
    // The chosen one has a shadow, which needs room.
    let place = if state.on {
        without_shadow(rect, s)
    } else {
        inset(rect, line)
    };
    let back = match (state.on, state.pressed, state.hot) {
        (true, ..) => colors.accent,
        (false, true, _) => colors.soft,
        (false, false, true) => colors.lit,
        (false, false, false) => colors.paper,
    };
    let ground = Surface {
        border: (day.is_today && !state.on).then_some((colors.accent, line)),
        lift: (state.on && colors.shadows).then(|| raised(scale_of(&fonts.bold))),
        ..plain(place, s(INNER_RADIUS), back)
    };
    let mut surfaces = vec![ground];
    if state.focus {
        let ink = if state.on {
            colors.on_accent
        } else {
            colors.ink
        };
        surfaces.push(Surface {
            border: Some((ink, line)),
            ..plain(inset(place, s(2)), s(INNER_RADIUS - 2), back)
        });
    }
    surface::paint(dc, rect, colors.paper, s(INNER_RADIUS + 4), &surfaces);
    let (ink, quiet) = match (state.on, day.in_month) {
        (true, _) => (colors.on_accent, colors.on_accent),
        (false, false) => (colors.off, colors.off),
        (false, true) => (
            if day.is_sunday {
                colors.sunday
            } else {
                colors.ink
            },
            if day.is_marked {
                colors.accent
            } else {
                colors.quiet
            },
        ),
    };
    let solar = day.solar.to_string();
    let big = if day.in_month {
        fonts.heading.handle()
    } else {
        normal
    };
    let small = if state.on {
        fonts.cards().small_bold.handle()
    } else {
        fonts.cards().small.handle()
    };
    // Both in the middle together, as if every day had two digits: the columns stay straight.
    let digits = text_width(dc, fonts.heading.handle(), &'0'.to_string()) * 2;
    let left = place.left + (place.right - place.left) / 2 - digits;
    // With the month beside it the lunar day is long: both move over.
    let end = left + digits + s(3) + text_width(dc, small, &day.lunar);
    let left = left - (end - (place.right - s(2))).max(0);
    let upper = RECT {
        left: left - s(2),
        right: left + digits,
        bottom: place.bottom - s(3),
        ..place
    };
    draw_text(dc, &solar, upper, (big, ink), LINE | DT_RIGHT);
    let lower = RECT {
        left: left + digits + s(3),
        top: place.top + s(9),
        ..place
    };
    draw_text(dc, &day.lunar, lower, (small, quiet), LINE);
}

/// Radius of what lies on a card.
pub(super) const ON_CARD: i32 = INNER_RADIUS;
