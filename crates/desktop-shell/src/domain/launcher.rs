//! `LauncherBoard` aggregate: the ordered shortcuts of the widget.

use super::shortcut::{DropRejection, IconSource, ShortcutLabel, ShortcutTarget};

/// Most shortcuts on the board.
pub const BOARD_CAPACITY: usize = 48;

/// Identity of a shortcut while OKey runs. Two shortcuts may have the same target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ShortcutId(pub u32);

/// A shortcut (entity).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppShortcut {
    /// Identity.
    pub id: ShortcutId,
    /// What it opens.
    pub target: ShortcutTarget,
    /// Name.
    pub label: ShortcutLabel,
    /// Where its picture comes from; `None`: a general picture for its kind.
    pub icon: Option<IconSource>,
}

/// The board. It never opens anything and never drops a shortcut by itself.
#[derive(Debug, Clone, Default)]
pub struct LauncherBoard {
    shortcuts: Vec<AppShortcut>,
    next: u32,
}

/// Same content in the same order; identities do not matter.
impl PartialEq for LauncherBoard {
    fn eq(&self, other: &Self) -> bool {
        let same = |a: &AppShortcut, b: &AppShortcut| {
            a.target == b.target && a.label == b.label && a.icon == b.icon
        };
        self.shortcuts.len() == other.shortcuts.len()
            && self
                .shortcuts
                .iter()
                .zip(&other.shortcuts)
                .all(|(a, b)| same(a, b))
    }
}

impl LauncherBoard {
    /// Shortcuts in display order.
    pub fn shortcuts(&self) -> &[AppShortcut] {
        &self.shortcuts
    }

    /// A shortcut.
    pub fn get(&self, id: ShortcutId) -> Option<&AppShortcut> {
        self.shortcuts.iter().find(|s| s.id == id)
    }

    /// Adds a shortcut at the end; the name defaults to the one of the target.
    ///
    /// # Errors
    ///
    /// [`DropRejection::BoardFull`].
    pub fn add(
        &mut self,
        target: ShortcutTarget,
        label: Option<ShortcutLabel>,
        icon: Option<IconSource>,
    ) -> Result<ShortcutId, DropRejection> {
        if self.shortcuts.len() >= BOARD_CAPACITY {
            return Err(DropRejection::BoardFull);
        }
        let id = ShortcutId(self.next);
        self.next = self.next.wrapping_add(1);
        self.shortcuts.push(AppShortcut {
            id,
            label: label.unwrap_or_else(|| target.default_label()),
            target,
            icon,
        });
        Ok(id)
    }

    /// Changes the name; `false` when there is no such shortcut.
    pub fn rename(&mut self, id: ShortcutId, label: ShortcutLabel) -> bool {
        let found = self.shortcuts.iter_mut().find(|s| s.id == id);
        found.is_some_and(|s| {
            let changed = s.label != label;
            s.label = label;
            changed
        })
    }

    /// Moves a shortcut to `position` (the last one when beyond the end); `false` when nothing
    /// moved.
    pub fn move_to(&mut self, id: ShortcutId, position: usize) -> bool {
        let Some(from) = self.shortcuts.iter().position(|s| s.id == id) else {
            return false;
        };
        let to = position.min(self.shortcuts.len().saturating_sub(1));
        if from == to {
            return false;
        }
        let shortcut = self.shortcuts.remove(from);
        self.shortcuts.insert(to, shortcut);
        true
    }

    /// Removes a shortcut, never its target; `false` when there is no such shortcut.
    pub fn remove(&mut self, id: ShortcutId) -> bool {
        let before = self.shortcuts.len();
        self.shortcuts.retain(|s| s.id != id);
        self.shortcuts.len() != before
    }
}

/// Place of the shortcut number `index` while the one at `from` is being moved to `to`: the
/// others close the gap it left and make room where it goes.
pub fn place_while_moving(index: usize, from: usize, to: usize) -> usize {
    if index == from {
        to
    } else if from < index && index <= to {
        index - 1
    } else if to <= index && index < from {
        index + 1
    } else {
        index
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::shortcut::classify_path;

    fn target(name: &str) -> ShortcutTarget {
        classify_path(&format!(r"C:\{name}.exe"), false).unwrap()
    }

    fn board(names: &[&str]) -> (LauncherBoard, Vec<ShortcutId>) {
        let mut b = LauncherBoard::default();
        let ids = names
            .iter()
            .map(|n| b.add(target(n), None, None).unwrap())
            .collect();
        (b, ids)
    }

    fn names(b: &LauncherBoard) -> Vec<&str> {
        b.shortcuts().iter().map(|s| s.label.as_str()).collect()
    }

    #[test]
    fn order_names_and_identity() {
        let (mut b, ids) = board(&["a", "b", "c", "a"]);
        assert_ne!(ids[0], ids[3], "same target, two shortcuts");
        assert!(b.move_to(ids[0], 2));
        assert_eq!(names(&b), ["b", "c", "a", "a"]);
        assert!(b.move_to(ids[1], 99));
        assert_eq!(names(&b), ["c", "a", "a", "b"]);
        assert!(!b.move_to(ids[1], 3) && !b.move_to(ShortcutId(77), 0));
        assert!(b.rename(ids[2], ShortcutLabel::new("C mới").unwrap()));
        assert!(!b.rename(ids[2], ShortcutLabel::new("C mới").unwrap()));
        assert!(b.remove(ids[0]) && !b.remove(ids[0]));
        assert_eq!(names(&b), ["C mới", "a", "b"]);
        assert!(b.get(ids[2]).is_some() && b.get(ids[0]).is_none());
        let new = b.add(target("d"), None, None).unwrap();
        assert!(!ids.contains(&new), "identities are not reused");
    }

    #[test]
    fn the_board_has_a_limit() {
        let (mut b, _) = board(&["x"; BOARD_CAPACITY]);
        assert_eq!(
            b.add(target("y"), None, None),
            Err(DropRejection::BoardFull)
        );
        assert_eq!(b.shortcuts().len(), BOARD_CAPACITY);
    }

    #[test]
    fn boards_are_compared_by_content() {
        let (a, _) = board(&["a", "b"]);
        let (mut b, ids) = board(&["x", "a", "b"]);
        assert_ne!(a, b);
        b.remove(ids[0]);
        assert_eq!(a, b);
    }
}
