//! Where everything in the widget is, at every scale.

use super::*;

impl WidgetWindow {
    /// Makes the window `height` units tall (at 96 DPI) and keeps it on the screen.
    pub(super) fn fit(&self, height: i32) {
        let mut rect = RECT::default();
        // SAFETY: `rect` is valid for writes.
        unsafe { GetWindowRect(self.window, &mut rect) };
        let work = work_area(POINT {
            x: rect.left,
            y: rect.top,
        });
        let height = self.theme.font.scale(height).min(work.bottom - work.top);
        place(
            self.window,
            Area {
                x: rect.left,
                y: rect.top.min(work.bottom - height).max(work.top),
                width: rect.right - rect.left,
                height,
            },
        );
    }

    pub(super) fn apply_font(&self) {
        let [(telex, _), (vni, _), (en, _)] = self.choices;
        for window in [
            self.clock.handle(),
            self.clock.parts()[0],
            self.clock.parts()[1],
            telex,
            vni,
            en,
            self.message,
            self.settings,
            self.text_tools,
            self.switch_style,
            self.collapse,
            self.version,
            self.dates,
        ] {
            self.theme.font.apply(window);
        }
        if let Some(panel) = &self.panel {
            panel.apply_font(&self.theme);
        }
        self.board.apply_font(&self.theme);
    }

    /// Puts buttons side by side from `x` on; returns where they end.
    pub(super) fn row(&self, buttons: &[(HWND, ButtonLook)], mut x: i32, y: i32, gap: i32) -> i32 {
        let height = self.theme.font.scale(LINE);
        for (window, look) in buttons {
            let width = self.theme.width(&text_of(*window), *look);
            let area = Area {
                x,
                y,
                width,
                height,
            };
            self.theme.place_button(*window, area);
            x += width + gap;
        }
        x - gap
    }

    /// The ways to type on one line, which they fill.
    fn place_choices(&self, line: Area) {
        let gap = self.theme.font.scale(GAP);
        let buttons = self.choices.map(|(button, _)| button);
        let needed = buttons.map(|b| self.theme.width(&text_of(b), ButtonLook::Mode));
        let more = (line.width - 2 * gap - needed.iter().sum::<i32>()).max(0) / 3;
        let end = line.x + line.width;
        let mut x = line.x;
        for (i, (button, needed)) in buttons.into_iter().zip(needed).enumerate() {
            // The last one also gets what is left of the division.
            let width = if i == 2 { end - x } else { needed + more };
            let area = Area { x, width, ..line };
            self.theme.place_button(button, area);
            x += width + gap;
        }
        self.theme.place_button(self.ways, line);
    }

    pub(super) fn layout(&mut self) {
        let mut client = RECT::default();
        // SAFETY: `client` is valid for writes.
        unsafe { GetClientRect(self.window, &mut client) };
        let s = |length| self.theme.font.scale(length);
        let (left, right) = (s(MARGIN), client.right - s(MARGIN));
        let line = |y, height| Area {
            x: left,
            y,
            width: right - left,
            height,
        };
        let modes = s(MARGIN);
        self.place_choices(line(modes, s(MODES)));
        // Switched off: it takes no room.
        let has_clock = self.shown.as_ref().is_some_and(|v| v.clock.is_some());
        show(self.clock.handle(), has_clock);
        show(self.dates, has_clock);
        let under = modes + s(MODES + MARGIN);
        let top = if has_clock {
            let card = line(under, s(CLOCK));
            self.theme.place_button(self.clock.handle(), card);
            // The dates go as far as the card allows.
            self.tell_time();
            let look = dates_look(false);
            let width = self.theme.width(&text_of(self.dates), look);
            let area = Area {
                // Clear of the round corners of the card.
                x: right - s(GAP) - width,
                y: card.y + (card.height - s(ON_CARD)) / 2,
                width,
                height: s(ON_CARD),
            };
            self.theme.place_button(self.dates, area);
            under + s(CLOCK + MARGIN)
        } else {
            under
        };
        let bottom = client.bottom - s(MARGIN) - s(LINE);
        let first = [
            (self.settings, SETTINGS),
            (self.text_tools, TEXT_TOOLS),
            (self.switch_style, STYLE),
        ];
        let end = self.row(&first, left, bottom, s(GAP));
        let collapse = self.theme.width(&text_of(self.collapse), COLLAPSE);
        self.row(&[(self.collapse, COLLAPSE)], right - collapse, bottom, 0);
        // In the middle of the room between the buttons, clear of the room they keep.
        let beside = s(theme::BESIDE_BUTTON);
        let end = end + beside;
        let room = (right - collapse - beside - end).max(0);
        let width = self.theme.width(&text_of(self.version), ButtonLook::Home);
        let width = width.min(room);
        let free = Area {
            x: end + (room - width) / 2,
            y: bottom,
            width,
            height: s(LINE),
        };
        place(self.version, free);

        let has_message = self.shown.as_ref().is_some_and(|v| v.message.is_some());
        let message_height = if has_message { s(MESSAGE_HEIGHT) } else { 0 };
        let message_top = bottom - s(GAP) - message_height;
        place(self.message, line(message_top, message_height));
        let below = if has_message { s(GAP) } else { s(4) };
        let board = line(top, (message_top - below - top).max(0));
        self.board.layout(board, &self.theme);
        if let Some(panel) = &mut self.panel {
            panel.layout(board, &self.theme);
        }
    }

    /// The user changed the colors of Windows.
    pub(in super::super) fn colors_changed(&mut self) {
        self.board.color();
        // In high contrast Windows draws the buttons, which then need room for their texts.
        self.tell_time();
        self.layout();
    }

    /// The user chose another look.
    pub(in super::super) fn style_changed(&mut self) {
        self.colors_changed();
        self.theme.redraw_all();
    }

    /// The widget moved to a screen with another DPI, or its scale changed.
    pub(in super::super) fn dpi_changed(&mut self) {
        // SAFETY: valid window.
        let dpi = unsafe { GetDpiForWindow(self.window) };
        if dpi != 0 && dpi != self.theme.font.dpi() {
            self.use_dpi(dpi);
        }
    }

    /// Goes to its usual place beside the button at `button`.
    pub(in super::super) fn stand_beside(&mut self, button: RECT) {
        // Now, not when Windows reports the new scale: the size depends on it.
        self.dpi_changed();
        let mut rect = RECT::default();
        // SAFETY: `rect` is valid for writes.
        unsafe { GetWindowRect(self.window, &mut rect) };
        let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
        let work = work_area(POINT {
            x: button.left,
            y: button.top,
        });
        let gap = self.theme.font.scale(BESIDE);
        let (x, y) = beside(Some(button), (width, height), work, gap);
        place(
            self.window,
            Area {
                x,
                y,
                width,
                height,
            },
        );
    }

    pub(super) fn use_dpi(&mut self, dpi: u32) {
        let mut rect = RECT::default();
        // SAFETY: `rect` is valid for writes.
        unsafe { GetWindowRect(self.window, &mut rect) };
        let height = self.shown.as_ref().map_or(SIZE.1, height_of);
        // The old font is deleted only after no control uses it.
        let _old = self.theme.use_dpi(dpi);
        self.apply_font();
        place(
            self.window,
            Area {
                x: rect.left,
                y: rect.top,
                width: self.theme.font.scale(SIZE.0),
                height: self.theme.font.scale(height),
            },
        );
        // The room for the button on the card has another size now.
        self.tell_time();
        self.layout();
    }
}
