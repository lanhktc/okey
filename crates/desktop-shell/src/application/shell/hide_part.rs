//! `ShellApp`: the keys that put the floating button and the widget away and bring them back.
//!
//! AI-DLC: unit=desktop-shell story=US-desktop-shell-hide-hotkey

use super::widget_part::{OpenWidget, Page};
use super::{Effect, ShellApp};
use crate::application::settings_form::HotkeyTrouble;
use crate::application::text;
use crate::domain::hide_hotkey::is_hide_hotkey;

/// What was on the screen when it was put away. Never stored: OKey always starts visible.
struct Away {
    widget: Option<OpenWidget>,
}

/// State of the keys and of what they hide.
#[derive(Default)]
pub(super) struct HidePart {
    /// `None`: nothing is hidden.
    away: Option<Away>,
    /// Windows was asked to give the keys to OKey.
    is_asked: bool,
    trouble: Option<HotkeyTrouble>,
}

impl ShellApp {
    /// Whether the keys hid the floating button and the widget.
    pub(super) fn is_away(&self) -> bool {
        self.hide.away.is_some()
    }

    /// Why the keys do nothing although they are switched on.
    pub(super) fn hotkey_trouble(&self) -> Option<HotkeyTrouble> {
        self.hide.trouble
    }

    /// The keys were pressed: everything of OKey leaves the screen, or comes back as it was,
    /// without taking the keyboard.
    pub fn hotkey_pressed(&mut self) {
        let full_screen = self.full_screen_window || self.full_screen_taskbar;
        // The last case: switched off while the message was on its way.
        if self.removed || full_screen || !self.settings.floating.hide_hotkey {
            return;
        }
        let was_away = self.is_away();
        self.come_back();
        if !self.settings.floating.enabled && self.widget.is_none() {
            // WHY: without the button there would be nothing to see, as if the keys were broken.
            self.new_widget();
            self.effects.push(Effect::ShowWidget);
        } else if !was_away {
            let widget = self.widget.take();
            self.hide.away = Some(Away { widget });
        }
    }

    /// Shows again what the keys put away, if they did.
    pub(super) fn come_back(&mut self) {
        let Some(away) = self.hide.away.take() else {
            return;
        };
        let Some(mut widget) = away.widget else {
            return;
        };
        // The settings may have changed meanwhile.
        let has_page = match &widget.page {
            Some(Page::Timer(_)) => self.has_timer(),
            Some(Page::Dates(_) | Page::Month(_)) => self.settings.utilities.clock,
            None => true,
        };
        if !has_page {
            widget.page = None;
        }
        self.widget = Some(widget);
        self.check_all();
        self.effects.push(Effect::ShowWidget);
    }

    /// Start is over, or the settings changed: asks for the keys or gives them back.
    pub fn arrange_hotkey(&mut self) {
        let is_on = self.settings.floating.hide_hotkey;
        let is_toggle = is_hide_hotkey(self.settings.input.toggle_chord);
        let is_wanted = is_on && !is_toggle;
        if !is_on {
            // They would be the only quick way back.
            self.come_back();
        }
        if is_wanted != self.hide.is_asked {
            self.hide.is_asked = is_wanted;
            self.hide.trouble = None;
            self.effects.push(Effect::HoldHotkey(is_wanted));
        }
        if is_on && is_toggle {
            self.hotkey_fails(HotkeyTrouble::IsToggle);
        } else if !is_on {
            self.hide.trouble = None;
        }
    }

    /// The settings window opens: the program that had the keys may be gone.
    pub(super) fn ask_again_for_hotkey(&mut self) {
        if self.hide.trouble == Some(HotkeyTrouble::Taken) {
            self.effects.push(Effect::HoldHotkey(true));
        }
    }

    /// Result of [`Effect::HoldHotkey`] with `true`: whether OKey has the keys now.
    pub fn hotkey_held(&mut self, is_held: bool) {
        if !self.hide.is_asked {
            return;
        }
        if is_held {
            self.hide.trouble = None;
        } else {
            self.hotkey_fails(HotkeyTrouble::Taken);
        }
    }

    /// Told once when it starts; the settings window says it as long as it lasts.
    fn hotkey_fails(&mut self, trouble: HotkeyTrouble) {
        let before = self.hide.trouble.replace(trouble);
        if before.is_none() && self.window.is_none() {
            let message = text::hotkey_trouble(trouble, self.language()).to_owned();
            self.effects.push(Effect::Notify(message));
        }
    }
}
