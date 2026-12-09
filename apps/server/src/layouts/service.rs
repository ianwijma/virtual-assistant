//! The layout service: what is newest, and who holds what.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use heem_core::ports::PortError;
use heem_protocol::layouts::{LayoutUpdate, ScreenLayoutVersion};
use heem_protocol::{Envelope, MessageId};
use tokio::sync::mpsc::UnboundedSender;

use super::store::SqliteLayoutStore;
use crate::connection::{Command, ConnectionId};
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

/// What one live connection holds. In memory only: sent and forgotten, the
/// device reports it again on every connect.
pub struct HeldLayouts {
    /// The connection's command queue, to push a newer layout to it.
    pub commands: UnboundedSender<Command>,
    /// The A2UI catalog version of the device. `None`: it did not say.
    pub a2ui_catalog: Option<u32>,
    /// The layout version the device holds of each screen it reported.
    pub versions: HashMap<String, u32>,
}

/// For each screen the device reported and the server has a higher version of,
/// whose catalog floor the device meets: one update.
pub fn newer_for(
    newest: &HashMap<String, ScreenLayout>,
    held: &[ScreenLayoutVersion],
    a2ui_catalog: Option<u32>,
) -> Vec<LayoutUpdate> {
    let Some(catalog) = a2ui_catalog else {
        return Vec::new();
    };
    held.iter()
        .filter_map(|version| {
            let layout = newest.get(&version.screen)?;
            (layout.layout_version > version.layout_version && layout.min_a2ui_catalog <= catalog)
                .then(|| layout.update())
        })
        .collect()
}

struct Inner {
    store: SqliteLayoutStore,
    newest: Mutex<HashMap<String, ScreenLayout>>,
    held: Mutex<HashMap<ConnectionId, HeldLayouts>>,
}

/// The newest layouts, and the live connections that hold older ones.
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
                held: Mutex::new(HashMap::new()),
            }),
        })
    }

    /// A device reported the layouts it holds. Replaces what the connection held,
    /// and returns the updates to send now. The versions sent count as held.
    pub fn held(
        &self,
        connection: ConnectionId,
        commands: UnboundedSender<Command>,
        a2ui_catalog: Option<u32>,
        layouts: Vec<ScreenLayoutVersion>,
    ) -> Vec<LayoutUpdate> {
        // Held across the insert below, so a `publish` cannot slip in between.
        let newest = self.inner.newest.lock().unwrap();
        // One entry per screen: the highest version the device reported.
        let mut versions: HashMap<String, u32> = HashMap::new();
        for version in layouts {
            let held = versions.entry(version.screen).or_insert(0);
            *held = (*held).max(version.layout_version);
        }
        let reported: Vec<ScreenLayoutVersion> = versions
            .iter()
            .map(|(screen, layout_version)| ScreenLayoutVersion {
                screen: screen.clone(),
                layout_version: *layout_version,
            })
            .collect();
        let updates = newer_for(&newest, &reported, a2ui_catalog);
        for update in &updates {
            versions.insert(update.screen.clone(), update.layout_version);
        }
        self.inner.held.lock().unwrap().insert(
            connection,
            HeldLayouts {
                commands,
                a2ui_catalog,
                versions,
            },
        );
        updates
    }

    /// The device's A2UI catalog version changed: later pushes use the new one.
    pub fn catalog_changed(&self, connection: ConnectionId, a2ui_catalog: Option<u32>) {
        if let Some(entry) = self.inner.held.lock().unwrap().get_mut(&connection) {
            entry.a2ui_catalog = a2ui_catalog;
        }
    }

    /// A connection ended.
    pub fn connection_closed(&self, connection: ConnectionId) {
        self.inner.held.lock().unwrap().remove(&connection);
    }

    /// Make `layout` the newest of its screen, and push it to the connected
    /// devices that hold an older version and meet its catalog floor. Returns
    /// `false`, and does nothing, when its version is not higher than the stored one.
    pub fn publish(&self, layout: ScreenLayout) -> Result<bool, PortError> {
        let mut newest = self.inner.newest.lock().unwrap();
        if newest
            .get(&layout.screen)
            .is_some_and(|stored| stored.layout_version >= layout.layout_version)
        {
            return Ok(false);
        }
        self.inner.store.upsert(&layout, now_ms())?;
        newest.insert(layout.screen.clone(), layout.clone());

        // Locked in the same order as in `held`: newest, then held.
        let mut held = self.inner.held.lock().unwrap();
        held.retain(|_, entry| {
            let Some(version) = entry.versions.get(&layout.screen).copied() else {
                return true;
            };
            let meets_floor = entry
                .a2ui_catalog
                .is_some_and(|catalog| catalog >= layout.min_a2ui_catalog);
            if version >= layout.layout_version || !meets_floor {
                return true;
            }
            let Ok(envelope) = Envelope::new(MessageId(0), &layout.update()) else {
                return true;
            };
            if entry.commands.send(Command::Send(envelope)).is_err() {
                return false;
            }
            entry
                .versions
                .insert(layout.screen.clone(), layout.layout_version);
            true
        });
        Ok(true)
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or(0)
}
