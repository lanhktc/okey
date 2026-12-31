//! What the user does in the widget with its buttons, its shortcuts and the keyboard.

use super::*;

impl WidgetWindow {
    /// The mouse is pressed on `control`, while a page is open. `true` when it was used.
    pub(in super::super) fn page_press(&self, control: HWND, point: POINT) -> bool {
        let panel = self.panel.as_ref();
        let input = panel.and_then(|p| p.press(control, point, &self.theme));
        let is_used = input.is_some();
        if let Some(input) = input {
            queue(self.window, input);
        }
        is_used
    }

    /// A key, while a page is open; `repeated`: it is being held down. `true` when it was used.
    pub(in super::super) fn page_key(&self, key: u16, repeated: bool) -> bool {
        let input = self.panel.as_ref().and_then(|p| p.key(key, repeated));
        let is_used = input.is_some();
        if let Some(input) = input {
            queue(self.window, input);
        }
        is_used
    }

    /// Esc, while a page is open.
    pub(in super::super) fn close_page(&self) {
        if let Some(panel) = &self.panel {
            queue(self.window, panel.closing());
        }
    }

    /// The part of the card at `point` (on the screen) that opens a page.
    pub(super) fn part_at(&self, point: POINT) -> Option<CardPart> {
        let has_clock = self.shown.as_ref().is_some_and(|v| v.clock.is_some());
        let is_at = |part: &CardPart| {
            let place = self.theme.part_on_screen(self.clock.handle(), *part);
            place.is_some_and(|r| {
                (r.left..r.right).contains(&point.x) && (r.top..r.bottom).contains(&point.y)
            })
        };
        let parts = [CardPart::Dates, CardPart::Time];
        parts.into_iter().find(is_at).filter(|_| has_clock)
    }

    /// Whether the mouse on `control` can click something the control does not know about: a part
    /// of the card, which lies on the ground, or a shortcut in the grid.
    pub(super) fn is_clickable(&self, control: HWND) -> bool {
        if control == self.window {
            self.part_at(cursor()).is_some()
        } else {
            control == self.board.grid.handle() && self.board.grid.is_shortcut_at(cursor())
        }
    }

    /// A part of the card was clicked: it opens its page.
    pub(super) fn part_clicked(&self, part: CardPart) {
        let input = match part {
            CardPart::Dates => WidgetInput::Month(MonthInput::Open(system::local_time())),
            CardPart::Time => WidgetInput::Timer(TimerInput::Open),
        };
        queue(self.window, input);
    }

    /// What [`WidgetKeys::translate`] needs.
    pub(in super::super) fn keys(&self) -> WidgetKeys {
        WidgetKeys {
            window: self.window,
            grid: self.board.grid.handle(),
            typing_a_name: self.board.grid.name_box().is_some(),
            dragging: self.board.is_dragging(),
            page: self.panel.is_some(),
        }
    }

    /// A key of [`WidgetKeys::translate`].
    pub(in super::super) fn key(&self, key: u16) {
        match key {
            VK_RETURN => {
                if let Some((_, id)) = self.board.grid.focused() {
                    queue(self.window, WidgetInput::Open(id));
                }
            }
            VK_LEFT => self.move_selected(false),
            VK_RIGHT => self.move_selected(true),
            _ => {}
        }
    }

    pub(super) fn move_selected(&self, forward: bool) {
        if let Some((_, id)) = self.board.grid.focused() {
            self.move_by_one(id, forward);
        }
    }

    pub(super) fn move_by_one(&self, id: ShortcutId, forward: bool) {
        let index = self.board.grid.index_of(id);
        let to = index.and_then(|i| {
            if forward {
                Some(i + 1)
            } else {
                i.checked_sub(1)
            }
        });
        if let Some(to) = to {
            queue(self.window, WidgetInput::Move(id, to));
        }
    }

    /// A button was pressed.
    pub(super) fn command(&self, id: usize, code: u32) -> Option<WidgetInput> {
        if id == ID_COLLAPSE {
            return Some(WidgetInput::Collapse);
        }
        if let Some(input) = self.panel.as_ref().and_then(|p| p.input(id, code)) {
            return Some(input);
        }
        if code != BN_CLICKED {
            return None;
        }
        match id {
            ID_TELEX => Some(WidgetInput::TypeVietnamese(InputMethod::Telex)),
            ID_VNI => Some(WidgetInput::TypeVietnamese(InputMethod::Vni)),
            ID_ENGLISH => Some(WidgetInput::TypeEnglish),
            ID_SETTINGS => Some(WidgetInput::OpenSettings),
            ID_HOME => Some(WidgetInput::OpenHomePage),
            ID_ADD => Some(WidgetInput::AddShortcut),
            ID_TEXT_TOOLS => Some(WidgetInput::OpenTextTools),
            ID_STYLE => Some(WidgetInput::SwitchStyle),
            ID_MONTH => Some(WidgetInput::Month(MonthInput::Open(system::local_time()))),
            ID_TIMER => Some(WidgetInput::Timer(TimerInput::Open)),
            ID_DATES => Some(WidgetInput::Dates(DateInput::Open(system::local_time()))),
            _ => None,
        }
    }

    /// Queues what a pressed button means.
    pub(in super::super) fn used(&self, id: usize, code: u32) {
        if let Some(input) = self.command(id, code) {
            queue(self.window, input);
        }
    }

    /// The menu of the selected shortcut, when `asked` is the grid.
    pub(in super::super) fn item_menu(&self, asked: HWND) -> Option<ItemMenu> {
        let (_, id) = self
            .board
            .grid
            .focused()
            .filter(|_| asked == self.board.grid.handle())?;
        Some(ItemMenu {
            id,
            place: self.board.grid.menu_point()?,
            entries: self.shown.as_ref()?.labels.item_menu.to_vec(),
        })
    }

    /// Does what was chosen from the menu of a shortcut.
    pub(in super::super) fn item_action(&self, id: ShortcutId, action: ItemAction) {
        match action {
            ItemAction::Open => queue(self.window, WidgetInput::Open(id)),
            // Another one may be selected by now.
            ItemAction::Rename => self.board.grid.start_rename(id),
            ItemAction::MoveBefore => self.move_by_one(id, false),
            ItemAction::MoveAfter => self.move_by_one(id, true),
            ItemAction::Delete => queue(self.window, WidgetInput::Delete(id)),
        }
    }

    /// A notification of the grid.
    pub(super) fn notified(&mut self, event: GridEvent) -> LRESULT {
        match event {
            GridEvent::Clicked(item) => {
                let id = self.board.grid.reported(item);
                if let Some(id) = id.filter(|_| !self.board.is_dragging())
                    && !std::mem::take(&mut self.click_ends_name)
                {
                    self.clicked = Some((id, system::now().ticks));
                    queue(self.window, WidgetInput::Open(id));
                }
            }
            GridEvent::Activated(item) => {
                // SAFETY: no arguments.
                let double = u64::from(unsafe { GetDoubleClickTime() });
                let is_open = |id| {
                    let since = |then| system::now().ticks.saturating_sub(then);
                    self.clicked
                        .is_some_and(|(last, then)| last == id && since(then) <= double)
                };
                let id = self.board.grid.reported(item);
                // The first click of a double click has opened it.
                if let Some(id) = id.filter(|id| !is_open(*id)) {
                    queue(self.window, WidgetInput::Open(id));
                }
            }
            GridEvent::Key(VK_F2) => {
                if let Some((_, id)) = self.board.grid.focused() {
                    self.board.grid.start_rename(id);
                }
            }
            GridEvent::Key(VK_DELETE) => {
                if let Some((_, id)) = self.board.grid.focused() {
                    queue(self.window, WidgetInput::Delete(id));
                }
            }
            GridEvent::Key(_) => {}
            GridEvent::Scrolled => self.board.place_new(&self.theme),
            // WHY: the grid starts this by itself after a second, slow click, but a click opens.
            // What the user asks for (F2, the menu) does not come by here: the widget is in use
            // while it asks the grid.
            GridEvent::RenameStarts => return 1,
            GridEvent::RenameEnds { item, accepted } => {
                let id = self.board.grid.reported(item).filter(|_| accepted);
                if let (Some(id), Some(edit)) = (id, self.board.grid.name_box()) {
                    queue(self.window, WidgetInput::Rename(id, text_of(edit)));
                }
            }
            GridEvent::DragStarts { item, at } => {
                let id = self.board.grid.reported(item);
                if let Some(id) = id {
                    self.board.drag_starts(id, at);
                }
            }
        }
        // For a rename: the control keeps its text; the new one comes with the next view.
        0
    }

    /// The mouse moved while the widget holds it.
    pub(in super::super) fn drag_moves(&mut self, point: POINT) {
        self.board.drag_moves(point);
    }

    /// The mouse button was released at `point` (on the screen): the drag inside the grid ends.
    pub(in super::super) fn drag_ends(&mut self, point: POINT) {
        if let Some((id, position)) = self.board.drag_ends(point) {
            queue(self.window, WidgetInput::Move(id, position));
        }
    }

    /// Esc, or something else took the mouse: every shortcut stays where it is.
    pub(in super::super) fn cancel_drag(&mut self) {
        self.board.cancel_drag();
    }

    /// The next step of a movement.
    pub(in super::super) fn step(&mut self) {
        self.board.step();
        self.ask_for_pictures();
    }

    /// The mouse went down on the grid; `ends_name`: a name was being typed until then.
    pub(in super::super) fn press_on_grid(&mut self, ends_name: bool) {
        self.click_ends_name = ends_name;
    }

    /// Every shortcut at its place at once: a key is about to do something with them.
    pub(in super::super) fn finish_moving(&mut self) {
        self.board.finish();
        self.ask_for_pictures();
    }
}
