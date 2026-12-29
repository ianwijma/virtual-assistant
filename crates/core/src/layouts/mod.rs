//! Layouts: the A2UI layouts of our screens that a device holds.
//!
//! Each screen has a layout bundled in the app. The server may send a newer
//! one (`layouts.update`); it is kept when it is newer and the device's A2UI
//! catalog can draw it. The kept layouts live behind [`HeldLayoutStore`]: the
//! client keeps them in its device store, tests may keep them in memory.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use heem_protocol::layouts::{LayoutUpdate, LayoutsHeld, ScreenLayoutVersion};
use serde::Deserialize;

use crate::ports::{SendOutsideWasm, SyncOutsideWasm};

/// The A2UI catalog version of this device: the components it can draw.
/// Version 2 adds the cards an assistant composes.
pub const A2UI_CATALOG: u32 = 2;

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
const BUNDLED: [&str; 3] = [
    include_str!("../../../../packages/screens/layouts/timers.json"),
    include_str!("../../../../packages/screens/layouts/lists.json"),
    include_str!("../../../../packages/screens/layouts/list.json"),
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
pub trait HeldLayoutStore: SendOutsideWasm + SyncOutsideWasm {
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
        if update.layout_version <= current.layout_version || update.min_a2ui_catalog > A2UI_CATALOG
        {
            return false;
        }
        if !has_layout_shape(&update.a2ui_layout) {
            return false;
        }
        self.store.put(update.into());
        true
    }
}

/// Whether a layout has the shape of A2UI 1.0 messages: a non-empty array of
/// objects, each with exactly the keys `version` ("1.0") and one known
/// message kind, and at least one `createSurface`.
fn has_layout_shape(layout: &serde_json::Value) -> bool {
    const KINDS: [&str; 4] = [
        "createSurface",
        "updateComponents",
        "updateDataModel",
        "deleteSurface",
    ];
    let Some(messages) = layout.as_array().filter(|messages| !messages.is_empty()) else {
        return false;
    };
    let every_message_fits = messages.iter().all(|message| {
        message.as_object().is_some_and(|object| {
            object.len() == 2
                && object.get("version").and_then(|version| version.as_str()) == Some("1.0")
                && KINDS
                    .iter()
                    .filter(|kind| object.contains_key(**kind))
                    .count()
                    == 1
        })
    });
    if !every_message_fits {
        return false;
    }
    let Some(table) = SurfaceTable::build(messages) else {
        return false;
    };
    table.has_created_surface_with_root() && table.every_child_is_defined()
}

/// The component definitions of each surface: the components of its
/// `createSurface` and of every `updateComponents`, across all messages. A
/// later definition replaces an earlier one with the same id. Every check of
/// the layout reads only this table.
struct SurfaceTable<'a> {
    created: std::collections::HashSet<&'a str>,
    definitions: HashMap<&'a str, HashMap<&'a str, &'a serde_json::Value>>,
}

impl<'a> SurfaceTable<'a> {
    /// None when an `updateComponents` has no surface id or no component list.
    fn build(messages: &'a [serde_json::Value]) -> Option<Self> {
        let mut table = Self {
            created: Default::default(),
            definitions: HashMap::new(),
        };
        for message in messages {
            if let Some(created) = message.get("createSurface")
                && let Some(surface) = created.get("surfaceId").and_then(|id| id.as_str())
            {
                table.created.insert(surface);
                let definitions = table.definitions.entry(surface).or_default();
                let components = created.get("components").and_then(|list| list.as_array());
                Self::define(definitions, components.map(Vec::as_slice).unwrap_or(&[]));
            }
            let Some(update) = message.get("updateComponents") else {
                continue;
            };
            let surface = update.get("surfaceId").and_then(|id| id.as_str())?;
            let components = update.get("components").and_then(|list| list.as_array())?;
            Self::define(table.definitions.entry(surface).or_default(), components);
        }
        Some(table)
    }

    fn define(
        definitions: &mut HashMap<&'a str, &'a serde_json::Value>,
        components: &'a [serde_json::Value],
    ) {
        for component in components {
            if let Some(id) = component.get("id").and_then(|id| id.as_str()) {
                definitions.insert(id, component);
            }
        }
    }

    /// Some created surface has a component with the id "root".
    fn has_created_surface_with_root(&self) -> bool {
        self.created.iter().any(|surface| {
            self.definitions
                .get(surface)
                .is_some_and(|definitions| definitions.contains_key("root"))
        })
    }

    /// Whether every component id that a component refers to as a child is
    /// defined in the same surface. The references of the basic catalog are
    /// `children` (an array of ids, or a template with a `componentId`),
    /// `child` (Card, Button), `trigger` and `content` (Modal) and
    /// `tabs[].child` (Tabs).
    fn every_child_is_defined(&self) -> bool {
        self.definitions.values().all(|definitions| {
            definitions
                .values()
                .all(|component| Self::children_are_defined(definitions, component))
        })
    }

    fn children_are_defined(
        defined: &HashMap<&str, &serde_json::Value>,
        component: &serde_json::Value,
    ) -> bool {
        {
            let mut referred: Vec<&serde_json::Value> = Vec::new();
            match component.get("children") {
                Some(serde_json::Value::Array(ids)) => referred.extend(ids),
                Some(template) => referred.extend(template.get("componentId")),
                None => {}
            }
            for key in ["child", "trigger", "content"] {
                referred.extend(component.get(key));
            }
            if let Some(tabs) = component.get("tabs").and_then(|tabs| tabs.as_array()) {
                referred.extend(tabs.iter().filter_map(|tab| tab.get("child")));
            }
            referred
                .iter()
                .all(|id| id.as_str().is_some_and(|id| defined.contains_key(id)))
        }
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
            a2ui_layout: valid_layout(),
        }
    }

    fn valid_layout() -> serde_json::Value {
        serde_json::json!([
            {"version": "1.0", "createSurface": {"surfaceId": "s"}},
            {"version": "1.0", "updateComponents": {
                "surfaceId": "s",
                "components": [{"id": "root", "component": "Column"}]
            }}
        ])
    }

    #[test]
    fn layout_without_a_root_is_not_kept() {
        let layouts = Layouts::in_memory();
        let mut rootless = update("timers", 4, 1);
        rootless.a2ui_layout = serde_json::json!([
            {"version": "1.0", "createSurface": {"surfaceId": "s"}},
            {"version": "1.0", "updateComponents": {
                "surfaceId": "s",
                "components": [{"id": "title", "component": "Text"}]
            }}
        ]);
        assert!(!layouts.on_update(rootless));
        let mut only_created = update("timers", 4, 1);
        only_created.a2ui_layout =
            serde_json::json!([{"version": "1.0", "createSurface": {"surfaceId": "s"}}]);
        assert!(!layouts.on_update(only_created));
    }

    #[test]
    fn layout_with_an_undefined_child_is_not_kept() {
        let layouts = Layouts::in_memory();
        let with = |component: serde_json::Value| {
            let mut update = update("timers", 4, 1);
            update.a2ui_layout = serde_json::json!([
                {"version": "1.0", "createSurface": {"surfaceId": "s"}},
                {"version": "1.0", "updateComponents": {
                    "surfaceId": "s",
                    "components": [component]
                }}
            ]);
            update
        };
        assert!(!layouts.on_update(with(
            serde_json::json!({"id": "root", "component": "Column", "children": ["timerCard"]})
        )));
        assert!(!layouts.on_update(with(
            serde_json::json!({"id": "root", "component": "Card", "child": "timerCard"})
        )));
        assert!(layouts.on_update(with(
            serde_json::json!({"id": "root", "component": "Column", "children": []})
        )));
    }

    #[test]
    fn child_defined_in_create_surface_counts() {
        let layouts = Layouts::in_memory();
        let mut kept = update("timers", 4, 1);
        kept.a2ui_layout = serde_json::json!([
            {"version": "1.0", "createSurface": {"surfaceId": "s", "components": [
                {"id": "root", "component": "Column", "children": ["title"]},
                {"id": "title", "component": "Text", "text": "Hi"}
            ]}},
            {"version": "1.0", "updateComponents": {
                "surfaceId": "s",
                "components": [{"id": "root", "component": "Column", "children": ["title"]}]
            }}
        ]);
        assert!(layouts.on_update(kept));
    }

    #[test]
    fn layout_whole_inline_in_create_surface_is_kept() {
        let layouts = Layouts::in_memory();
        for (version, components) in [
            (
                4,
                serde_json::json!([
                    {"id": "root", "component": "Column", "children": ["title"]},
                    {"id": "title", "component": "Text", "text": "Hi"}
                ]),
            ),
            (
                5,
                serde_json::json!([{"id": "root", "component": "Text", "text": "Hi"}]),
            ),
        ] {
            let mut inline = update("timers", version, 1);
            inline.a2ui_layout = serde_json::json!([
                {"version": "1.0", "createSurface": {"surfaceId": "s", "components": components}}
            ]);
            assert!(layouts.on_update(inline));
        }
    }

    #[test]
    fn message_with_a_sibling_key_is_not_kept() {
        let layouts = Layouts::in_memory();
        let mut sneaky = update("timers", 4, 1);
        sneaky.a2ui_layout = serde_json::json!([
            {"version": "1.0", "createSurface": {"surfaceId": "s"}},
            {"version": "1.0", "updateComponents": {
                "surfaceId": "s",
                "components": [{"id": "root", "component": "Note"}]
            }, "messages": [{"version": "1.0", "updateComponents": {
                "surfaceId": "s",
                "components": [{"id": "root", "component": "NoSuchThing"}]
            }}]}
        ]);
        assert!(!layouts.on_update(sneaky));
    }

    #[test]
    fn layout_of_a_wrong_shape_is_not_kept() {
        let layouts = Layouts::in_memory();
        for bad in [
            serde_json::json!([]),
            serde_json::json!({"version": "1.0"}),
            serde_json::json!([null]),
            serde_json::json!([{"version": "1.0", "updateComponents": {}}]),
            serde_json::json!([{"version": "2.0", "createSurface": {}}]),
            serde_json::json!([{"version": "1.0", "createSurface": {}, "updateDataModel": {}}]),
        ] {
            let mut wrong = update("timers", 4, 1);
            wrong.a2ui_layout = bad;
            assert!(!layouts.on_update(wrong));
        }
        assert_eq!(layouts.current("timers").unwrap().layout_version, 3);
    }

    #[test]
    fn bundled_layouts_parse() {
        let screens: Vec<_> = bundled().into_iter().map(|l| l.screen).collect();
        assert_eq!(screens, ["timers", "lists", "list"]);
    }

    #[test]
    fn newer_layout_replaces_bundled() {
        let layouts = Layouts::in_memory();
        assert_eq!(layouts.current("timers").unwrap().layout_version, 3);
        assert!(layouts.on_update(update("timers", 4, 1)));
        let current = layouts.current("timers").unwrap();
        assert_eq!(current.layout_version, 4);
        assert_eq!(current.a2ui_layout, valid_layout());
        let held = layouts.held_message();
        assert_eq!(held.a2ui_catalog, Some(2));
        let timers = held.layouts.iter().find(|l| l.screen == "timers").unwrap();
        assert_eq!(timers.layout_version, 4);
    }

    #[test]
    fn older_or_equal_layout_is_ignored() {
        let layouts = Layouts::in_memory();
        assert!(!layouts.on_update(update("timers", 3, 1)));
        assert!(layouts.on_update(update("timers", 5, 1)));
        assert!(!layouts.on_update(update("timers", 4, 1)));
        assert!(!layouts.on_update(update("timers", 5, 1)));
        assert_eq!(layouts.current("timers").unwrap().layout_version, 5);
    }

    #[test]
    fn layout_needing_a_newer_catalog_is_ignored() {
        let layouts = Layouts::in_memory();
        assert!(!layouts.on_update(update("timers", 4, A2UI_CATALOG + 1)));
        assert_eq!(layouts.current("timers").unwrap().layout_version, 3);
    }

    #[test]
    fn layout_of_an_unknown_screen_is_ignored() {
        let layouts = Layouts::in_memory();
        assert!(!layouts.on_update(update("nothing", 2, 1)));
        assert!(layouts.current("nothing").is_none());
    }
}
