//! Layouts: the A2UI layouts of our screens that a device holds.
//!
//! Each screen has a layout bundled in the app. The server may send a newer
//! one (`layouts.update`); it is kept when it is newer and the device's A2UI
//! catalog can draw it. The kept layouts are in memory for now: they are
//! forgotten on a restart. The table that keeps them comes later.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use heem_protocol::layouts::{LayoutUpdate, LayoutsHeld, ScreenLayoutVersion};
use serde::Deserialize;

/// The A2UI catalog version of this device: the components it can draw.
pub const A2UI_CATALOG: u32 = 1;

/// The layout of one screen.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ScreenLayout {
    /// Our screen's name, for example `timers` or `lists`.
    pub screen: String,
    /// The version of the layout. It rises by one with each change.
    pub layout_version: u32,
    /// The lowest A2UI catalog version the layout needs.
    pub min_a2ui_catalog: u32,
    /// The layout, as A2UI 1.0 messages.
    pub a2ui_layout: serde_json::Value,
}

impl From<LayoutUpdate> for ScreenLayout {
    fn from(update: LayoutUpdate) -> Self {
        Self {
            screen: update.screen,
            layout_version: update.layout_version,
            min_a2ui_catalog: update.min_a2ui_catalog,
            a2ui_layout: update.a2ui_layout,
        }
    }
}

/// The layouts bundled in the app, one file for each screen.
const BUNDLED: [&str; 2] = [
    include_str!("../../../../packages/screens/layouts/timers.json"),
    include_str!("../../../../packages/screens/layouts/lists.json"),
];

/// The bundled layouts. A bundled file that does not parse is a build error
/// caught by the tests.
pub fn bundled() -> Vec<ScreenLayout> {
    BUNDLED
        .iter()
        .map(|text| serde_json::from_str(text).expect("a bundled layout parses"))
        .collect()
}

/// Where the layouts that came from the server are kept.
pub trait HeldLayoutStore: Send + Sync {
    /// The kept layout of a screen.
    fn get(&self, screen: &str) -> Option<ScreenLayout>;
    /// Keep a layout, in place of the one kept for its screen.
    fn put(&self, layout: ScreenLayout);
}

/// Keeps layouts in memory. They are forgotten on a restart.
#[derive(Default)]
pub struct MemoryHeldLayoutStore(Mutex<HashMap<String, ScreenLayout>>);

impl MemoryHeldLayoutStore {
    fn lock(&self) -> MutexGuard<'_, HashMap<String, ScreenLayout>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl HeldLayoutStore for MemoryHeldLayoutStore {
    fn get(&self, screen: &str) -> Option<ScreenLayout> {
        self.lock().get(screen).cloned()
    }

    fn put(&self, layout: ScreenLayout) {
        self.lock().insert(layout.screen.clone(), layout);
    }
}

/// The layouts a device holds: the bundled ones and the newer ones kept.
pub struct Layouts {
    bundled: Vec<ScreenLayout>,
    store: Arc<dyn HeldLayoutStore>,
}

impl Layouts {
    pub fn new(store: Arc<dyn HeldLayoutStore>) -> Self {
        Self {
            bundled: bundled(),
            store,
        }
    }

    /// Layouts kept in memory only.
    pub fn in_memory() -> Self {
        Self::new(Arc::new(MemoryHeldLayoutStore::default()))
    }

    /// The layout to draw for a screen: the kept one when it is newer than the
    /// bundled one, else the bundled one. None for a screen that is not ours.
    pub fn current(&self, screen: &str) -> Option<ScreenLayout> {
        let bundled = self.bundled.iter().find(|layout| layout.screen == screen)?;
        match self.store.get(screen) {
            Some(kept) if kept.layout_version > bundled.layout_version => Some(kept),
            _ => Some(bundled.clone()),
        }
    }

    /// What `layouts.held` says: the version held of each bundled screen.
    pub fn held_message(&self) -> LayoutsHeld {
        let layouts = self
            .bundled
            .iter()
            .filter_map(|layout| self.current(&layout.screen))
            .map(|layout| ScreenLayoutVersion {
                screen: layout.screen,
                layout_version: layout.layout_version,
            })
            .collect();
        LayoutsHeld {
            a2ui_catalog: Some(A2UI_CATALOG),
            layouts,
        }
    }

    /// A layout from the server. It is kept only when its screen is bundled,
    /// its version is newer than the one held, and this device's catalog can
    /// draw it. True when it was kept.
    pub fn on_update(&self, update: LayoutUpdate) -> bool {
        let Some(current) = self.current(&update.screen) else {
            return false;
        };
        if update.layout_version <= current.layout_version
            || update.min_a2ui_catalog > A2UI_CATALOG
        {
            return false;
        }
        self.store.put(update.into());
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn update(screen: &str, layout_version: u32, min_a2ui_catalog: u32) -> LayoutUpdate {
        LayoutUpdate {
            screen: screen.into(),
            layout_version,
            min_a2ui_catalog,
            a2ui_layout: serde_json::json!([{"version": layout_version}]),
        }
    }

    #[test]
    fn bundled_layouts_parse() {
        let screens: Vec<_> = bundled().into_iter().map(|l| l.screen).collect();
        assert_eq!(screens, ["timers", "lists"]);
    }

    #[test]
    fn newer_layout_replaces_bundled() {
        let layouts = Layouts::in_memory();
        assert_eq!(layouts.current("timers").unwrap().layout_version, 1);
        assert!(layouts.on_update(update("timers", 2, 1)));
        let current = layouts.current("timers").unwrap();
        assert_eq!(current.layout_version, 2);
        assert_eq!(current.a2ui_layout, serde_json::json!([{"version": 2}]));
        let held = layouts.held_message();
        assert_eq!(held.a2ui_catalog, Some(1));
        let timers = held.layouts.iter().find(|l| l.screen == "timers").unwrap();
        assert_eq!(timers.layout_version, 2);
    }

    #[test]
    fn older_or_equal_layout_is_ignored() {
        let layouts = Layouts::in_memory();
        assert!(!layouts.on_update(update("timers", 1, 1)));
        assert!(layouts.on_update(update("timers", 3, 1)));
        assert!(!layouts.on_update(update("timers", 2, 1)));
        assert!(!layouts.on_update(update("timers", 3, 1)));
        assert_eq!(layouts.current("timers").unwrap().layout_version, 3);
    }

    #[test]
    fn layout_needing_a_newer_catalog_is_ignored() {
        let layouts = Layouts::in_memory();
        assert!(!layouts.on_update(update("timers", 2, A2UI_CATALOG + 1)));
        assert_eq!(layouts.current("timers").unwrap().layout_version, 1);
    }

    #[test]
    fn layout_of_an_unknown_screen_is_ignored() {
        let layouts = Layouts::in_memory();
        assert!(!layouts.on_update(update("nothing", 2, 1)));
        assert!(layouts.current("nothing").is_none());
    }
}
