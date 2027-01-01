//! Who is who: people, their roles, their devices, and what each may do.

mod browser_devices;
mod clock;
mod device_forms;
mod devices;
mod household;
mod household_people;
mod names;
mod people;
mod permission;
mod rooms;
pub mod secrets;

use std::sync::Arc;

use heem_core::ports::clock::Clock;

pub use clock::SystemClock;
pub use device_forms::{desktops_in, phone_in, web_apps_in};
pub(crate) use device_forms::{form_from_text, form_of_device, form_text};
pub use devices::{Device, DeviceRecord, NewDevice};
pub use household::DEFAULT_HOUSEHOLD_NAME;
pub use names::{LONGEST_NAME, name_fits, person_name_in};
pub use people::{Person, PersonChange, normalize_email};
pub use permission::{Permissions, area_of_kind};
pub use rooms::{RoomChange, RoomRemoval};

use crate::db::Database;

/// The people, devices and household name kept in the database.
#[derive(Clone)]
pub struct Identity {
    db: Database,
    clock: Arc<dyn Clock>,
}

impl Identity {
    /// Identity on top of the database. `clock` stamps what is stored.
    pub fn new(db: Database, clock: Arc<dyn Clock>) -> Self {
        Self { db, clock }
    }
}
