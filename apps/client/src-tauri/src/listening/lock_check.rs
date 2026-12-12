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

    /// The lock hint of this session, as the login manager keeps it.
    fn read_locked() -> Result<bool, dbus::Error> {
        let connection = Connection::new_system()?;
        let session = connection.with_proxy(
            "org.freedesktop.login1",
            "/org/freedesktop/login1/session/auto",
            READ_TIMEOUT,
        );
        session.get("org.freedesktop.login1.Session", "LockedHint")
    }

    pub fn start(control: ListeningControl) {
        let spawned = std::thread::Builder::new()
            .name("heem-lock-check".to_owned())
            .spawn(move || {
                let mut reported: Option<bool> = None;
                let mut failed_before = false;
                loop {
                    // A state that cannot be read counts as locked.
                    let locked = match read_locked() {
                        Ok(locked) => {
                            failed_before = false;
                            locked
                        }
                        Err(error) => {
                            if !failed_before {
                                eprintln!("heem: could not read the lock state: {error}");
                                failed_before = true;
                            }
                            true
                        }
                    };
                    if reported != Some(locked) {
                        reported = Some(locked);
                        control.on_lock_changed(locked);
                    }
                    std::thread::sleep(POLL);
                }
            });
        if let Err(error) = spawned {
            eprintln!("heem: could not start the lock check: {error}");
        }
    }
}
