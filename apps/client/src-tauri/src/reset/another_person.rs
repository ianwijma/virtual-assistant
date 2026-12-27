//! Another person pairs a device that still holds someone's data, such as after
//! an admin removed it. The relay asks the gate here about each sign-in grant,
//! before the new credential is kept or anybody hears of it. For another person
//! the store closes, a marker is written, the new sign-in is put in the old
//! database, and the app restarts. The next start clears everything but that
//! sign-in (`wipe.rs`).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use heem_core::ports::PortError;
use heem_core::ports::storage::KeptSignIn;
use heem_protocol::signin::Granted;

use super::{Marker, ResetKind, ServerRemoval, read_marker, write_marker};
use crate::storage::DeviceStore;

/// The gate for `RelayCore::with_grant_gate`: true when the grant is for whom
/// the device's data is of. It never says yes after an error, nor while a
/// reset or a sign-out waits for its restart: that one is carried out, also
/// for the same person. On a no `end_rings` comes before anything is written.
/// `restart` must not block.
pub fn grant_gate(
    data_dir: PathBuf,
    store: Arc<DeviceStore>,
    removal: ServerRemoval,
    end_rings: impl Fn() + Send + Sync + 'static,
    restart: impl Fn() + Send + Sync + 'static,
) -> impl Fn(&KeptSignIn, &Granted) -> bool + Send + Sync + 'static {
    move |sign_in, granted| {
        // No reset begins while this decides.
        let _marker = removal.lock();
        let decided = decide(&data_dir, &store, granted);
        if matches!(decided, Ok(Decision::GoOn)) {
            return true;
        }
        store.close();
        end_rings();
        let done = match decided {
            Ok(Decision::Clear) => ask_for_wipe(&data_dir, &store, sign_in, granted),
            Ok(_) => Ok(()),
            // Clear nothing. The old sign-in is still the kept one, which home
            // rejects.
            Err(error) => Err(error),
        };
        if let Err(error) = done {
            eprintln!("heem: could not hand this device to another person: {error}");
        }
        restart();
        false
    }
}

enum Decision {
    /// What the device holds may stay.
    GoOn,
    /// A reset or a sign-out waits for its restart: it clears this too.
    LeaveToReset,
    /// It is another person's: clear all but the new sign-in.
    Clear,
}

fn decide(data_dir: &Path, store: &DeviceStore, granted: &Granted) -> Result<Decision, String> {
    match read_marker(data_dir).map_err(|error| error.to_string())? {
        Marker::Missing => {}
        Marker::Pending(pending) if pending.kind == ResetKind::AnotherPerson => {
            return Ok(Decision::Clear);
        }
        Marker::Pending(_) | Marker::Damaged(_) => return Ok(Decision::LeaveToReset),
    }
    let may_stay = may_stay(store, granted).map_err(|error| error.to_string())?;
    Ok(if may_stay {
        Decision::GoOn
    } else {
        Decision::Clear
    })
}

/// Whether what the store holds may stay for whom the grant names: nobody was
/// signed in, or it is the same person, or a household device again.
fn may_stay(store: &DeviceStore, granted: &Granted) -> Result<bool, PortError> {
    if store.last_kept_sign_in()?.is_none() {
        return Ok(true);
    }
    let person = granted
        .person
        .as_ref()
        .map_or("", |person| person.0.as_str());
    Ok(store.last_person_id()?.is_some_and(|last| last == person))
}

/// The marker first, and safely on the disk: a crash right after it clears the
/// device without a sign-in, never the other way round.
fn ask_for_wipe(
    data_dir: &Path,
    store: &DeviceStore,
    sign_in: &KeptSignIn,
    granted: &Granted,
) -> Result<(), String> {
    write_marker(data_dir, ResetKind::AnotherPerson, Some(&granted.device))
        .map_err(|error| error.to_string())?;
    store
        .keep_for_next_start(
            sign_in,
            &granted.device,
            granted.person.as_ref(),
            crate::timers::now().0,
        )
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use futures::executor::block_on;
    use heem_core::ports::storage::{LastPageStore, SignInStore};
    use heem_protocol::ids::{Credential, DeviceId, PersonId};

    use super::super::marker_path;
    use super::*;
    use crate::storage::VOICE_STEP_PAGE;

    fn sign_in(credential: &str) -> KeptSignIn {
        KeptSignIn {
            address: "wss://home/connection".to_owned(),
            server_key_fingerprint: Some("ab12".to_owned()),
            credential: Credential(credential.to_owned()),
        }
    }

    fn open(dir: &Path) -> Arc<DeviceStore> {
        Arc::new(DeviceStore::open(dir.join("device.sqlite")).unwrap())
    }

    /// Ask the gate about a grant for this person. Gives its answer and how
    /// often it restarted the app.
    fn ask(dir: &Path, store: &Arc<DeviceStore>, person: Option<&str>) -> (bool, usize) {
        let restarts = Arc::new(AtomicUsize::new(0));
        let counted = restarts.clone();
        let marker = || std::fs::read(marker_path(dir)).ok();
        let (marker_before, folder) = (marker(), dir.to_owned());
        let gate = grant_gate(
            dir.to_owned(),
            store.clone(),
            ServerRemoval::default(),
            // The rings end before the marker is written.
            move || {
                let marker = std::fs::read(marker_path(&folder)).ok();
                assert_eq!(marker, marker_before);
            },
            move || {
                counted.fetch_add(1, Ordering::SeqCst);
            },
        );
        let granted = Granted {
            credential: Credential("new".to_owned()),
            device: DeviceId("d2".to_owned()),
            person: person.map(|id| PersonId(id.to_owned())),
            role: None,
        };
        let go_on = gate(&sign_in("new"), &granted);
        (go_on, restarts.load(Ordering::SeqCst))
    }

    #[test]
    fn only_the_same_person_goes_on() {
        // Whose the kept sign-in is (none: not known), whom the grant names,
        // and whether it goes on. No person is a household device.
        let cases = [
            (Some(Some("sam")), Some("sam"), true),
            (Some(Some("sam")), Some("robin"), false),
            (Some(Some("sam")), None, false),
            (Some(None), Some("sam"), false),
            (Some(None), None, true),
            (None, Some("sam"), false),
            (None, None, false),
        ];
        for (last, person, goes_on) in cases {
            for removed in [false, true] {
                let case = format!("{last:?} {person:?} {removed}");
                let dir = tempfile::tempdir().unwrap();
                let dir = dir.path();
                let store = open(dir);
                block_on(SignInStore::keep(&*store, sign_in("old"))).unwrap();
                if let Some(last) = last {
                    let last = last.map(|id| PersonId(id.to_owned()));
                    store.keep_signed_in_person(last.as_ref()).unwrap();
                }
                if removed {
                    store.mark_home_removed_device().unwrap();
                    assert_eq!(store.signed_in_person().unwrap(), None, "{case}");
                    assert!(!store.signed_in_household().unwrap(), "{case}");
                }

                let (went_on, restarts) = ask(dir, &store, person);

                assert_eq!(went_on, goes_on, "{case}");
                assert_eq!(store.lock().is_ok(), goes_on, "{case}");
                assert_eq!(restarts, usize::from(!goes_on), "{case}");
                assert_eq!(marker_path(dir).exists(), !goes_on, "{case}");
                drop(store);
                // The relay keeps the credential of a grant that goes on.
                let store = open(dir);
                let kept = store.last_kept_sign_in().unwrap();
                let credential = if goes_on { "old" } else { "new" };
                assert_eq!(kept, Some(sign_in(credential)), "{case}");
                if !goes_on {
                    let device = store.signed_in_generation().unwrap().unwrap().device;
                    assert_eq!(device.0, "d2", "{case}");
                    let last = store.last_person_id().unwrap();
                    assert_eq!(last.as_deref(), Some(person.unwrap_or("")), "{case}");
                    let page = block_on(LastPageStore::kept(&*store)).unwrap();
                    // Only a person's own device has the voice step.
                    let wanted = person.map_or("main", |_| VOICE_STEP_PAGE);
                    assert_eq!(page.as_deref(), Some(wanted), "{case}");
                }
            }
        }
    }

    #[test]
    fn a_device_without_a_sign_in_pairs_as_always() {
        let dir = tempfile::tempdir().unwrap();
        let store = open(dir.path());
        assert_eq!(ask(dir.path(), &store, Some("robin")), (true, 0));
        assert!(!marker_path(dir.path()).exists());
    }

    /// The first person's store, and the gate's no when `person` pairs.
    fn refused(dir: &Path, person: &str) {
        let store = open(dir);
        block_on(SignInStore::keep(&*store, sign_in("old"))).unwrap();
        store
            .keep_signed_in_person(Some(&PersonId("sam".to_owned())))
            .unwrap();
        assert_eq!(ask(dir, &store, Some(person)), (false, 1));
        assert!(store.lock().is_err());
    }

    #[test]
    fn without_a_marker_the_new_sign_in_is_not_kept() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        // A folder where the marker is first written.
        std::fs::create_dir(marker_path(dir).with_extension("json.tmp")).unwrap();
        refused(dir, "robin");
        assert!(!marker_path(dir).exists());
        assert_eq!(open(dir).kept_now().unwrap(), Some(sign_in("old")));
    }

    #[cfg(unix)]
    #[test]
    fn a_marker_that_may_not_last_commits_nothing() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let allow = |mode| {
            std::fs::set_permissions(dir, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        // Files can be made in the folder, but it cannot be opened to sync it.
        allow(0o300);
        if std::fs::File::open(dir).is_ok() {
            // Root opens it all the same.
            return;
        }
        refused(dir, "robin");
        allow(0o700);
        assert_eq!(open(dir).kept_now().unwrap(), Some(sign_in("old")));
    }

    #[test]
    fn a_reset_that_waits_wins_also_over_the_same_person() {
        for (kind, person) in [
            (ResetKind::Reset, "robin"),
            (ResetKind::SignOut, "robin"),
            (ResetKind::SignOut, "sam"),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let dir = dir.path();
            write_marker(dir, kind, None).unwrap();
            refused(dir, person);
            assert!(matches!(
                read_marker(dir),
                Ok(Marker::Pending(pending)) if pending.kind == kind
            ));
            assert_eq!(open(dir).kept_now().unwrap(), Some(sign_in("old")));
        }
    }
}
