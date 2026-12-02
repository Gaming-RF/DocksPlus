//! Ring ownership: which single surface rings when a timer finishes ("rings once, in one app").

use std::collections::BTreeSet;

/// Surfaces currently on screen (dock, island, menubar, widgets...), reported by shells.
#[derive(Default)]
pub struct Surfaces {
    visible: BTreeSet<String>,
}

impl Surfaces {
    pub fn set_visible(&mut self, surface: &str, visible: bool) {
        if visible {
            self.visible.insert(surface.to_string());
        } else {
            self.visible.remove(surface);
        }
    }

    /// The starter if it is visible, else the first visible surface (stable order), else the starter.
    pub fn ring_owner(&self, started_by: &str) -> String {
        if self.visible.contains(started_by) {
            return started_by.to_string();
        }
        self.visible
            .iter()
            .next()
            .cloned()
            .unwrap_or_else(|| started_by.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_starter_then_first_visible() {
        let mut s = Surfaces::default();
        assert_eq!(s.ring_owner("dock"), "dock");
        s.set_visible("menubar", true);
        s.set_visible("island", true);
        assert_eq!(s.ring_owner("dock"), "island");
        s.set_visible("dock", true);
        assert_eq!(s.ring_owner("dock"), "dock");
    }
}
