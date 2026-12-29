//! Delivery plans, the caret-at-end tracker and the DeliveryPlanner.

use std::fmt;

use typing_engine::Text;

use super::context::FocusRole;
use super::keystroke::NavKey;
use super::profile::{CompatProfile, DeliveryStrategy};

/// A decision of the engine turned into concrete edits for one strategy. Applied as a single
/// block. `Debug` never shows the inserted text.
#[derive(Clone, PartialEq, Eq)]
pub struct DeliveryPlan {
    strategy: DeliveryStrategy,
    delete: usize,
    insert: Text,
    trailing: Option<BoundaryKey>,
}

/// A word-ending key that must reach the application as a real key press, not as a typed
/// character: Enter sends a message or a form, Tab moves the focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BoundaryKey {
    /// Space bar.
    Space,
    /// Enter.
    Enter,
    /// Tab.
    Tab,
}

impl BoundaryKey {
    /// The key that produced the boundary character `c`.
    pub fn of(c: char) -> Option<Self> {
        match c {
            ' ' => Some(Self::Space),
            '\n' => Some(Self::Enter),
            '\t' => Some(Self::Tab),
            _ => None,
        }
    }
}

impl DeliveryPlan {
    /// A plan.
    pub fn new(strategy: DeliveryStrategy, delete: usize, insert: Text) -> Self {
        Self {
            strategy,
            delete,
            insert,
            trailing: None,
        }
    }

    /// A plan whose insert ends with the character of the boundary key that triggered it:
    /// that last character is sent as the real key instead.
    pub fn ending_with_key(
        strategy: DeliveryStrategy,
        delete: usize,
        insert: Text,
        boundary: char,
    ) -> Self {
        let trailing =
            BoundaryKey::of(boundary).filter(|_| insert.chars().last() == Some(boundary));
        Self {
            strategy,
            delete,
            insert,
            trailing,
        }
    }

    /// Characters to type as text (without the trailing boundary key).
    pub fn text_chars(&self) -> impl Iterator<Item = char> + '_ {
        let n = self.insert.char_count() - usize::from(self.trailing.is_some());
        self.insert.chars().take(n)
    }

    /// The boundary key to press after the text, if any.
    pub fn trailing_key(&self) -> Option<BoundaryKey> {
        self.trailing
    }

    /// Strategy.
    pub fn strategy(&self) -> DeliveryStrategy {
        self.strategy
    }

    /// Characters to delete before the caret.
    pub fn delete(&self) -> usize {
        self.delete
    }

    /// Text to insert.
    pub fn insert(&self) -> &Text {
        &self.insert
    }
}

impl fmt::Debug for DeliveryPlan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeliveryPlan")
            .field("strategy", &self.strategy)
            .field("delete", &self.delete)
            .field("insert_chars", &self.insert.char_count())
            .field("trailing", &self.trailing)
            .finish()
    }
}

/// Result of applying a plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeliveryOutcome {
    /// Every event was sent.
    Delivered,
    /// Nothing was sent: the original key can still be passed through.
    NotSent,
    /// Only part was sent: the application's text is uncertain.
    Partial,
}

/// Whether the caret is believed to be at the end of the field. Part of the anti-corruption
/// layer (not of typing-engine), decision 2c.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaretTracker {
    at_end: bool,
}

impl Default for CaretTracker {
    fn default() -> Self {
        Self { at_end: true }
    }
}

impl CaretTracker {
    /// Whether the caret is believed to be at the end.
    pub fn at_end(self) -> bool {
        self.at_end
    }

    /// The field just received focus.
    pub fn focus_gained(&mut self) {
        self.at_end = true;
    }

    /// A navigation key was pressed.
    pub fn on_navigation(&mut self, key: NavKey) {
        match key {
            NavKey::End => self.at_end = true,
            NavKey::Left | NavKey::Up | NavKey::Home | NavKey::PageUp => self.at_end = false,
            NavKey::Right | NavKey::Down | NavKey::PageDown | NavKey::Delete | NavKey::Escape => {}
        }
    }

    /// A mouse click (possibly in the middle of the text).
    pub fn on_click(&mut self) {
        self.at_end = false;
    }

    /// The field itself told that the caret is at its end.
    ///
    /// WHY only that: a click, Left or Home already counted as "not at the end". An answer
    /// "not at the end" says nothing new, and right after the focus arrived it is wrong:
    /// Firefox gives it before it selects the whole address (measured 2026-12-25).
    pub fn seen_at_end(&mut self) {
        self.at_end = true;
    }
}

/// DeliveryPlanner: picks the strategy for a replacement. `clear-suggestion-then-replace`
/// only when the profile is autocomplete-prone, the field is the address bar and the caret
/// is at the end; otherwise `backspace-then-insert`.
pub fn plan_delivery(
    profile: &CompatProfile,
    role: FocusRole,
    caret: CaretTracker,
    delete: usize,
    insert: Text,
    boundary: Option<char>,
) -> DeliveryPlan {
    let clear_suggestion =
        profile.flags.autocomplete_prone && role == FocusRole::AddressBar && caret.at_end();
    let strategy = if clear_suggestion {
        DeliveryStrategy::ClearSuggestionThenReplace
    } else {
        DeliveryStrategy::BackspaceThenInsert
    };
    match boundary {
        Some(c) => DeliveryPlan::ending_with_key(strategy, delete, insert, c),
        None => DeliveryPlan::new(strategy, delete, insert),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use typing_engine::{
        Decision, FieldContext, InputSignal, KeyInput, MacroTable, TypingOptions,
        TypingSessionFactory,
    };

    use super::*;
    use crate::domain::app_id::AppId;
    use crate::domain::profile::ProfileFlags;

    fn text(word: &str) -> Text {
        let mut s =
            TypingSessionFactory::create(TypingOptions::default(), Arc::new(MacroTable::empty()))
                .unwrap();
        let mut last = None;
        for c in word.chars() {
            if let Decision::Replace { insert, .. } = s.process(
                InputSignal::Char(KeyInput::new(c).unwrap()),
                FieldContext::Normal,
            ) {
                last = Some(insert);
            }
        }
        last.unwrap()
    }

    fn profile(autocomplete: bool) -> CompatProfile {
        let mut p = CompatProfile::user(
            "p",
            vec![AppId::from_image_path("chrome.exe").unwrap()],
            DeliveryStrategy::BackspaceThenInsert,
        );
        p.flags = ProfileFlags {
            autocomplete_prone: autocomplete,
            ..ProfileFlags::default()
        };
        p
    }

    #[test]
    fn clear_suggestion_needs_all_three_conditions() {
        let at_end = CaretTracker::default();
        let mut moved = CaretTracker::default();
        moved.on_navigation(NavKey::Left);
        let cases = [
            (
                true,
                FocusRole::AddressBar,
                at_end,
                DeliveryStrategy::ClearSuggestionThenReplace,
            ),
            (
                false,
                FocusRole::AddressBar,
                at_end,
                DeliveryStrategy::BackspaceThenInsert,
            ),
            (
                true,
                FocusRole::Other,
                at_end,
                DeliveryStrategy::BackspaceThenInsert,
            ),
            (
                true,
                FocusRole::AddressBar,
                moved,
                DeliveryStrategy::BackspaceThenInsert,
            ),
        ];
        for (auto, role, caret, expected) in cases {
            let plan = plan_delivery(&profile(auto), role, caret, 1, text("aa"), None);
            assert_eq!(plan.strategy(), expected);
            assert_eq!(plan.delete(), 1);
            assert_eq!(plan.insert().to_owned_string(), "â");
        }
    }

    #[test]
    fn caret_tracker_follows_navigation_and_clicks() {
        let mut c = CaretTracker::default();
        assert!(c.at_end());
        for k in [NavKey::Up, NavKey::Home, NavKey::PageUp] {
            c.focus_gained();
            c.on_navigation(k);
            assert!(!c.at_end(), "{k:?}");
        }
        for k in [
            NavKey::Right,
            NavKey::Down,
            NavKey::PageDown,
            NavKey::Delete,
            NavKey::Escape,
        ] {
            c.on_navigation(k);
            assert!(!c.at_end(), "{k:?} keeps the previous belief");
        }
        c.on_navigation(NavKey::End);
        assert!(c.at_end());
        c.on_click();
        assert!(!c.at_end());
        c.focus_gained();
        assert!(c.at_end());
    }

    #[test]
    fn debug_hides_the_inserted_text() {
        let plan = DeliveryPlan::new(DeliveryStrategy::BackspaceThenInsert, 1, text("aa"));
        let s = format!("{plan:?}");
        assert!(!s.contains('â') && s.contains("insert_chars: 1"), "{s}");
    }
}
