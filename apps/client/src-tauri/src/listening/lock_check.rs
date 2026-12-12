//! Whether the computer is locked. On Linux the login manager says so, on the
//! system bus. Another system has no check yet, so it counts as locked and
//! the microphone stays closed.

use super::ListeningControl;

/// Start watching the lock state and tell the control of every change. The
/// first state read is always reported.
pub fn start_lock_check(control: ListeningControl) {
    #[cfg(target_os = "linux")]
    linux::start(control);
    #[cfg(not(target_os = "linux"))]
    {
        let _ = control;
        eprintln!("heem: no lock check on this system yet, so the computer counts as locked");
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use std::time::Duration;

    use dbus::blocking::Connection;
    use dbus::blocking::stdintf::org_freedesktop_dbus::Properties;

    use super::ListeningControl;

    /// How often the lock state is read.
    const POLL: Duration = Duration::from_millis(500);
    /// How long one read may take.
    const READ_TIMEOUT: Duration = Duration::from_secs(2);

    /// The lock hint of this session, as the login manager keeps it. The
    /// connection is opened once and opened again after a failed read.
    fn read_locked(kept: &mut Option<Connection>) -> Result<bool, dbus::Error> {
        let connection = match kept.take() {
            Some(connection) => connection,
            None => Connection::new_system()?,
        };
        let locked = connection
            .with_proxy(
                "org.freedesktop.login1",
                "/org/freedesktop/login1/session/auto",
                READ_TIMEOUT,
            )
            .get("org.freedesktop.login1.Session", "LockedHint")?;
        *kept = Some(connection);
        Ok(locked)
    }

    pub fn start(control: ListeningControl) {
        let spawned = std::thread::Builder::new()
            .name("heem-lock-check".to_owned())
            .spawn(move || {
                let mut reported: Option<Option<bool>> = None;
                let mut failed_before = false;
                let mut connection: Option<Connection> = None;
                loop {
                    // A state that cannot be read counts as locked.
                    let locked = match read_locked(&mut connection) {
                        Ok(locked) => {
                            failed_before = false;
                            Some(locked)
                        }
                        Err(error) => {
                            if !failed_before {
                                eprintln!("heem: could not read the lock state: {error}");
                                failed_before = true;
                            }
                            None
                        }
                    };
                    if reported != Some(locked) {
                        reported = Some(locked);
                        match locked {
                            Some(locked) => control.on_lock_changed(locked),
                            None => control.on_lock_unreadable(),
                        }
                    }
                    std::thread::sleep(POLL);
                }
            });
        if let Err(error) = spawned {
            eprintln!("heem: could not start the lock check: {error}");
        }
    }
}
