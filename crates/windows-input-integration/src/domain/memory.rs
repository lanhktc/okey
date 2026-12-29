//! `AppModeMemory` aggregate — mode remembered per application.

use typing_engine::InputMode;

use super::app_id::AppId;

/// Capacity of the memory.
pub const MEMORY_CAPACITY: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    app: AppId,
    mode: InputMode,
    last_used: u64,
}

/// Remembered mode per application: only the executable name and the mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppModeMemory {
    entries: Vec<Entry>,
    tick: u64,
    capacity: usize,
}

impl Default for AppModeMemory {
    fn default() -> Self {
        Self::with_capacity(MEMORY_CAPACITY)
    }
}

impl AppModeMemory {
    /// An empty memory with the given capacity (at least 1).
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            entries: Vec::new(),
            tick: 0,
            capacity: capacity.max(1),
        }
    }

    /// Loads a snapshot persisted by desktop-shell, oldest first. Later duplicates win; when
    /// the snapshot is larger than the capacity, the oldest entries are dropped.
    pub fn from_snapshot(snapshot: Vec<(AppId, InputMode)>) -> Self {
        let mut memory = Self::default();
        for (app, mode) in snapshot {
            memory.remember(app, mode);
        }
        memory
    }

    /// The entries, least recently used first (what desktop-shell lists and persists).
    pub fn snapshot(&self) -> Vec<(AppId, InputMode)> {
        let mut sorted: Vec<&Entry> = self.entries.iter().collect();
        sorted.sort_by_key(|e| e.last_used);
        sorted
            .into_iter()
            .map(|e| (e.app.clone(), e.mode))
            .collect()
    }

    /// Number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The remembered mode of `app`, marking it as recently used.
    pub fn recall(&mut self, app: &AppId) -> Option<InputMode> {
        let tick = self.next_tick();
        let entry = self.entries.iter_mut().find(|e| &e.app == app)?;
        entry.last_used = tick;
        Some(entry.mode)
    }

    /// Remembers `mode` for `app`. Returns `true` when the stored value changed.
    pub fn remember(&mut self, app: AppId, mode: InputMode) -> bool {
        let tick = self.next_tick();
        if let Some(entry) = self.entries.iter_mut().find(|e| e.app == app) {
            entry.last_used = tick;
            let changed = entry.mode != mode;
            entry.mode = mode;
            return changed;
        }
        if self.entries.len() >= self.capacity
            && let Some(oldest) = self
                .entries
                .iter()
                .enumerate()
                .min_by_key(|(_, e)| e.last_used)
                .map(|(i, _)| i)
        {
            self.entries.swap_remove(oldest);
        }
        self.entries.push(Entry {
            app,
            mode,
            last_used: tick,
        });
        true
    }

    fn next_tick(&mut self) -> u64 {
        self.tick = self.tick.saturating_add(1);
        self.tick
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(s: &str) -> AppId {
        AppId::from_image_path(s).unwrap()
    }

    #[test]
    fn remembers_one_mode_per_app() {
        let mut m = AppModeMemory::default();
        assert!(m.is_empty());
        assert!(m.remember(app("code.exe"), InputMode::English));
        assert!(!m.remember(app("code.exe"), InputMode::English));
        assert!(m.remember(app("code.exe"), InputMode::Vietnamese));
        assert_eq!(m.len(), 1);
        assert_eq!(m.recall(&app("code.exe")), Some(InputMode::Vietnamese));
        assert_eq!(m.recall(&app("zalo.exe")), None);
    }

    #[test]
    fn evicts_the_least_recently_used_when_full() {
        let mut m = AppModeMemory::with_capacity(2);
        m.remember(app("a.exe"), InputMode::English);
        m.remember(app("b.exe"), InputMode::English);
        m.recall(&app("a.exe"));
        m.remember(app("c.exe"), InputMode::English);
        assert_eq!(m.len(), 2);
        assert_eq!(m.recall(&app("b.exe")), None);
        assert!(m.recall(&app("a.exe")).is_some());
        assert_eq!(AppModeMemory::with_capacity(0).capacity, 1);
    }

    #[test]
    fn snapshot_round_trip_keeps_order_and_caps_size() {
        let snap: Vec<_> = (0..300)
            .map(|i| (app(&format!("app{i}.exe")), InputMode::English))
            .collect();
        let m = AppModeMemory::from_snapshot(snap);
        assert_eq!(m.len(), MEMORY_CAPACITY);
        let out = m.snapshot();
        assert_eq!(out.first().unwrap().0.as_str(), "app44.exe");
        assert_eq!(out.last().unwrap().0.as_str(), "app299.exe");
        let again = AppModeMemory::from_snapshot(out.clone());
        assert_eq!(again.snapshot(), out);
    }
}
