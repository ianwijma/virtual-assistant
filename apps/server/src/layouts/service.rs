//! The layout service: what is newest, and what a device lacks.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use heem_core::ports::PortError;
use heem_protocol::layouts::{LayoutUpdate, ScreenLayoutVersion};

use super::store::SqliteLayoutStore;
use crate::db::Database;

/// The newest layout of one screen.
#[derive(Clone, Debug, PartialEq)]
pub struct ScreenLayout {
    /// Our screen's name.
    pub screen: String,
    /// The version of the layout.
    pub layout_version: u32,
    /// The lowest A2UI catalog version the layout needs.
    pub min_a2ui_catalog: u32,
    /// The layout, as A2UI 1.0 JSON.
    pub a2ui_layout: serde_json::Value,
}

impl ScreenLayout {
    fn update(&self) -> LayoutUpdate {
        LayoutUpdate {
            screen: self.screen.clone(),
            layout_version: self.layout_version,
            min_a2ui_catalog: self.min_a2ui_catalog,
            a2ui_layout: self.a2ui_layout.clone(),
        }
    }
}

/// The layouts that ship in the server build. Empty for now.
pub fn built_in_layouts() -> Vec<ScreenLayout> {
    Vec::new()
}

struct Inner {
    store: SqliteLayoutStore,
    newest: Mutex<HashMap<String, ScreenLayout>>,
}

/// The newest layout of each screen.
#[derive(Clone)]
pub struct LayoutService {
    inner: Arc<Inner>,
}

impl LayoutService {
    /// Load every saved layout.
    pub fn new(db: Database) -> Result<Self, PortError> {
        let store = SqliteLayoutStore::new(db);
        let newest = store
            .load()?
            .into_iter()
            .map(|layout| (layout.screen.clone(), layout))
            .collect();
        Ok(Self {
            inner: Arc::new(Inner {
                store,
                newest: Mutex::new(newest),
            }),
        })
    }

    /// A device reported its A2UI catalog version and the layouts it holds.
    /// Returns one update for each reported screen the server has a higher
    /// version of, whose catalog floor the device meets. Nothing is kept.
    pub fn held(
        &self,
        a2ui_catalog: Option<u32>,
        layouts: Vec<ScreenLayoutVersion>,
    ) -> Vec<LayoutUpdate> {
        let Some(catalog) = a2ui_catalog else {
            return Vec::new();
        };
        // One entry per screen: the highest version the device reported.
        let mut versions: HashMap<String, u32> = HashMap::new();
        for version in layouts {
            let held = versions.entry(version.screen).or_insert(0);
            *held = (*held).max(version.layout_version);
        }
        let newest = self.inner.newest.lock().unwrap();
        versions
            .into_iter()
            .filter_map(|(screen, held)| {
                let layout = newest.get(&screen)?;
                (layout.layout_version > held && layout.min_a2ui_catalog <= catalog)
                    .then(|| layout.update())
            })
            .collect()
    }

    /// Make `layout` the newest of its screen. Returns `false`, and does
    /// nothing, when its version is not higher than the stored one.
    pub fn publish(&self, layout: ScreenLayout) -> Result<bool, PortError> {
        let mut newest = self.inner.newest.lock().unwrap();
        if newest
            .get(&layout.screen)
            .is_some_and(|stored| stored.layout_version >= layout.layout_version)
        {
            return Ok(false);
        }
        self.inner.store.upsert(&layout, now_ms())?;
        newest.insert(layout.screen.clone(), layout);
        Ok(true)
    }

    /// At server start: store each of `layouts` that is newer than its stored row.
    pub fn publish_built_in(&self, layouts: Vec<ScreenLayout>) -> Result<(), PortError> {
        for layout in layouts {
            self.publish(layout)?;
        }
        Ok(())
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or(0)
}
