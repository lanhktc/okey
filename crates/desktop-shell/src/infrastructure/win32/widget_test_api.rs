//! What tests look at in the widget.

use super::*;

impl WidgetWindow {
    pub(in super::super) fn accepts_drops(&self) -> bool {
        self.drop_area.is_some()
    }

    /// Center of a shortcut on the screen.
    pub(in super::super) fn center_of(&self, index: usize) -> Option<POINT> {
        self.board.grid.center_of(index)
    }

    /// The group for screen readers.
    pub(in super::super) fn group(&self) -> HWND {
        self.ways
    }

    /// As if the user had picked up the shortcut in its middle.
    pub(in super::super) fn hold_in_the_middle(&mut self) {
        self.board.hold_in_the_middle();
    }

    pub(in super::super) fn names_in_the_grid(&self) -> Vec<String> {
        self.board.grid.names()
    }

    pub(in super::super) fn picture_in_the_grid(&self, index: i32) -> Option<(Vec<u32>, i32)> {
        self.board.grid.picture(self.board.grid.reported(index)?)
    }

    pub(in super::super) fn board_parts(&self) -> super::super::widget_board::Parts {
        self.board.parts()
    }

    pub(in super::super) fn pictures_missing(&self) -> bool {
        self.board.grid.pictures_missing()
    }

    /// As on a screen with another scale.
    pub(in super::super) fn look_at_dpi(&mut self, dpi: u32) {
        self.use_dpi(dpi);
    }

    pub(in super::super) fn texts_fit(&self) -> bool {
        match &self.panel {
            Some(Panel::Timer(page)) => page.texts_fit(&self.theme),
            Some(Panel::Month(page)) => page.texts_fit(&self.theme),
            _ => true,
        }
    }

    pub(in super::super) fn title_fits(&self) -> bool {
        let page = self.panel.as_ref().map(Panel::frame);
        page.is_some_and(|p| p.title_fits(&self.theme))
    }

    /// As if the last look at the clock had been on another day.
    pub(in super::super) fn forget_today(&self) {
        self.today.set(None);
    }

    /// The open page.
    pub(in super::super) fn page(&self) -> Option<&Panel> {
        self.panel.as_ref()
    }

    /// What the open page shows.
    pub(in super::super) fn page_shown(&self) -> Option<PageView> {
        self.shown.as_ref()?.page.clone()
    }

    /// What the first line says.
    pub(in super::super) fn time_told(&self) -> String {
        text_of(self.clock.handle())
    }

    pub(in super::super) fn pretend_time(&self, text: &str) {
        set_text(self.clock.handle(), text);
    }

    /// What it tells the user below the shortcuts.
    pub(in super::super) fn message_shown(&self) -> String {
        text_of(self.message)
    }

    /// The texts on its ground.
    pub(in super::super) fn texts(&self) -> [HWND; 2] {
        [self.clock.handle(), self.message]
    }
}
