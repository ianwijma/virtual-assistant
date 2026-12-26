//! Android's search for servers. Kotlin browses with the system's
//! `NsdManager` (`search/ServerSearch.kt`) and tells here what it hears.
//!
//! Each search has a number. What Kotlin tells of an ended search carries an
//! old number and is ignored.

use std::collections::BTreeMap;
use std::net::IpAddr;
use std::sync::Mutex;

use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use tokio::sync::oneshot;

use super::{FoundServer, SERVERS_EVENT, announced_server, found, gone, sorted};
use crate::{app_settings, lock};

struct Search {
    number: u32,
    servers: BTreeMap<String, FoundServer>,
    /// The app, while a search runs or is about to.
    app: Option<AppHandle>,
    /// Who waits to hear whether the search runs.
    answer: Option<oneshot::Sender<bool>>,
}

impl Search {
    /// Ends the search there is. A dropped answer tells its start it failed.
    fn end(&mut self) {
        self.number = self.number.wrapping_add(1);
        self.servers.clear();
        self.app = None;
        self.answer = None;
    }
}

static SEARCH: Mutex<Search> = Mutex::new(Search {
    number: 0,
    servers: BTreeMap::new(),
    app: None,
    answer: None,
});

/// The set-up page starts the search; the list of servers comes as events.
#[tauri::command]
pub async fn discovery_start(window: WebviewWindow) -> Result<(), String> {
    let (sender, answer) = oneshot::channel();
    let number = {
        let mut search = lock(&SEARCH);
        search.end();
        search.app = Some(window.app_handle().clone());
        search.answer = Some(sender);
        search.number
    };
    app_settings::call_activity_or(&window, "updateServerSearch", move || {
        server_search_started(number, false);
    })?;
    match answer.await {
        Ok(true) => Ok(()),
        _ => Err("could not search the home network".to_owned()),
    }
}

/// The set-up page ends the search.
#[tauri::command]
pub async fn discovery_stop(window: WebviewWindow) -> Result<(), String> {
    lock(&SEARCH).end();
    app_settings::call_activity(&window, "updateServerSearch")
}

/// The number of the search that is to run; none after a stop. Kotlin asks on
/// every `updateServerSearch`, so the order of those calls does not matter.
#[uniffi::export]
pub fn wanted_server_search() -> Option<u32> {
    let search = lock(&SEARCH);
    search.app.is_some().then_some(search.number)
}

/// Kotlin tells whether the search runs.
#[uniffi::export]
pub fn server_search_started(number: u32, running: bool) {
    let mut search = lock(&SEARCH);
    if search.number != number {
        return;
    }
    if let Some(answer) = search.answer.take() {
        let _ = answer.send(running);
    }
}

/// One address of a resolved service, without its zone.
#[derive(uniffi::Record)]
pub struct ServerAddress {
    pub address: String,
    /// The interface of a link-local address; 0 when there is none.
    pub interface_index: u32,
}

/// A `_heem._tcp` service as Android resolved it.
#[derive(uniffi::Record)]
pub struct ResolvedServer {
    pub instance_name: String,
    pub addresses: Vec<ServerAddress>,
    pub port: u16,
    pub fingerprint: Option<String>,
    pub household_name: Option<String>,
    pub protocol_version: Option<String>,
}

#[uniffi::export]
pub fn server_search_resolved(number: u32, service: ResolvedServer) {
    let addresses: Vec<(IpAddr, u32)> = service
        .addresses
        .iter()
        .filter_map(|entry| Some((entry.address.parse().ok()?, entry.interface_index)))
        .collect();
    let server = announced_server(
        &service.instance_name,
        &addresses,
        service.port,
        service.fingerprint.as_deref(),
        service.household_name.as_deref(),
        service.protocol_version.as_deref(),
    );
    change(number, |servers| {
        found(servers, service.instance_name, server)
    });
}

#[uniffi::export]
pub fn server_search_gone(number: u32, instance_name: String) {
    change(number, |servers| gone(servers, &instance_name));
}

/// Changes the list of search `number`, and tells the page when it changed.
fn change(number: u32, apply: impl FnOnce(&mut BTreeMap<String, FoundServer>) -> bool) {
    let (app, list) = {
        let mut search = lock(&SEARCH);
        if search.number != number || !apply(&mut search.servers) {
            return;
        }
        (search.app.clone(), sorted(&search.servers))
    };
    if let Some(app) = app {
        let _ = app.emit(SERVERS_EVENT, list);
    }
}
