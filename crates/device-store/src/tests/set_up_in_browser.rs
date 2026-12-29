//! What a browser needs to be set up and cleared: the registration that waits,
//! a sign-in that is stored later, another person, and a damaged copy.

use heem_protocol::device_copy::{DeviceCopySaveFailure, WaitingRegistration};
use rusqlite::Connection;

use super::*;
use crate::StoreError;

fn sign_in(credential: &str) -> KeptSignIn {
    KeptSignIn {
        address: "wss://home/connection".to_owned(),
        server_key_fingerprint: None,
        credential: Credential(credential.to_owned()),
    }
}

fn registration(token: &str) -> WaitingRegistration {
    WaitingRegistration {
        waiting_token: token.to_owned(),
        device_name: "Kitchen".to_owned(),
        room_name: Some("Kitchen".to_owned()),
    }
}

/// A store in a place that takes this many saves, and clears when it may.
fn store_in_browser(path: &Path, saves: usize, clears: bool) -> DeviceStore {
    let mut store = DeviceStore::open(path).unwrap();
    store.place = Arc::new(RefusingPlace {
        saves_taken: AtomicUsize::new(saves),
        clears_file: clears.then(|| path.to_owned()),
        ..RefusingPlace::default()
    });
    store
}

#[test]
fn a_registration_waits_over_a_restart_until_a_sign_in_is_kept() {
    let (_dir, path) = store_file();
    block_on(async {
        let store = open(&path);
        assert_eq!(store.waiting_registration().unwrap(), None);
        store
            .keep_waiting_registration(&registration("t1"))
            .await
            .unwrap();
        let without_room = WaitingRegistration {
            room_name: None,
            ..registration("t2")
        };
        store
            .keep_waiting_registration(&without_room)
            .await
            .unwrap();
        drop(store);

        let store = open(&path);
        assert_eq!(store.waiting_registration().unwrap(), Some(without_room));
        store.forget_waiting_registration().await.unwrap();
        assert_eq!(store.waiting_registration().unwrap(), None);

        store
            .keep_waiting_registration(&registration("t3"))
            .await
            .unwrap();
        store.keep_person_with_sign_in(None);
        SignInStore::keep(&*store, sign_in("c")).await.unwrap();
        assert_eq!(store.waiting_registration().unwrap(), None);
        // The approval came first.
        let late = store.keep_waiting_registration(&registration("t3")).await;
        assert!(late.is_err());

        // Home removed the device: it may ask again, and a reset forgets that.
        store.mark_home_removed_device().unwrap();
        store
            .keep_waiting_registration(&registration("t4"))
            .await
            .unwrap();
        SignInStore::forget(&*store).await.unwrap();
        assert_eq!(store.waiting_registration().unwrap(), None);
    });
}

#[test]
fn a_registration_that_is_not_stored_is_an_error() {
    let (_dir, path) = store_file();
    let store = store_in_browser(&path, 0, false);
    assert!(block_on(store.keep_waiting_registration(&registration("t1"))).is_err());
    assert!(block_on(store.forget_waiting_registration()).is_err());
}

#[test]
fn a_sign_in_that_was_not_stored_is_kept_later_with_its_person_and_device() {
    let (_dir, path) = store_file();
    let mut store = store_in_browser(&path, 0, false);
    store.keep_person_with_sign_in(Some(&person()));
    store.keep_device_with_sign_in(&DeviceId("d1".to_owned()));
    assert!(block_on(SignInStore::keep(&store, sign_in("c"))).is_err());
    // As the browser does, and this place does not.
    store
        .lock()
        .unwrap()
        .execute_batch(
            "DELETE FROM kept_sign_in; DELETE FROM signed_in_person; \
             DELETE FROM signed_in_device;",
        )
        .unwrap();

    store.place = Arc::new(RefusingPlace {
        saves_taken: AtomicUsize::new(1),
        ..RefusingPlace::default()
    });
    block_on(SignInStore::keep(&store, sign_in("c"))).unwrap();
    assert_eq!(store.kept_now().unwrap(), Some(sign_in("c")));
    assert_eq!(store.signed_in_person().unwrap(), Some(person()));
    let device = store.signed_in_generation().unwrap().unwrap().device;
    assert_eq!(device, DeviceId("d1".to_owned()));
}

/// Sam's store, closed, with a list change that waits and a registration.
fn sams_closed_store(path: &Path, saves: usize, clears: bool) -> DeviceStore {
    let store = open(path);
    block_on(async {
        store.keep_person_with_sign_in(Some(&PersonId("sam".to_owned())));
        store.keep_device_with_sign_in(&DeviceId("d1".to_owned()));
        SignInStore::keep(&*store, sign_in("old")).await.unwrap();
        store.add(change("c1")).await.unwrap();
        store.mark_home_removed_device().unwrap();
        store
            .keep_waiting_registration(&registration("t1"))
            .await
            .unwrap();
    });
    drop(store);
    let store = store_in_browser(path, saves, clears);
    store.close();
    store
}

fn clear_for(store: &DeviceStore, person: Option<&str>) -> Result<(), StoreError> {
    let person = person.map(|id| PersonId(id.to_owned()));
    let device = DeviceId("d2".to_owned());
    block_on(store.clear_for_next_start(&sign_in("new"), &device, person.as_ref(), 5))
}

#[test]
fn only_the_new_sign_in_stays_for_another_person() {
    for person in [Some("robin"), None] {
        let (_dir, path) = store_file();
        let store = sams_closed_store(&path, 1, true);
        clear_for(&store, person).unwrap();
        // It stays closed: the page loads anew.
        assert!(store.lock().is_err());
        drop(store);

        let store = open(&path);
        assert_eq!(store.kept_now().unwrap(), Some(sign_in("new")));
        assert_eq!(
            store.last_person_id().unwrap().as_deref(),
            Some(person.unwrap_or(""))
        );
        assert_eq!(store.signed_in_household().unwrap(), person.is_none());
        let device = store.signed_in_generation().unwrap().unwrap().device;
        assert_eq!(device, DeviceId("d2".to_owned()));
        assert!(block_on(store.waiting()).unwrap().is_empty());
        assert_eq!(store.waiting_registration().unwrap(), None);
    }
}

#[test]
fn a_failure_never_leaves_the_new_sign_in_next_to_what_the_first_person_had() {
    // The clear is refused: Sam's copy is whole, and still hidden.
    let (_dir, path) = store_file();
    let store = sams_closed_store(&path, 1, false);
    let refused = clear_for(&store, Some("robin")).unwrap_err();
    assert_eq!(refused.reason, DeviceCopySaveFailure::Full);
    drop(store);
    let store = open(&path);
    assert_eq!(store.last_kept_sign_in().unwrap(), Some(sign_in("old")));
    assert_eq!(store.kept_now().unwrap(), None);
    assert_eq!(block_on(store.waiting()).unwrap().len(), 1);

    // The save after it is refused: that is told, and nothing of Sam is left.
    let (_dir, path) = store_file();
    let store = sams_closed_store(&path, 0, true);
    let refused = clear_for(&store, Some("robin")).unwrap_err();
    assert_eq!(refused.reason, DeviceCopySaveFailure::Full);
    drop(store);
    assert!(block_on(open(&path).waiting()).unwrap().is_empty());
}

#[test]
fn what_a_device_holds_stays_only_for_whom_it_is_of() {
    // Whose the kept sign-in is (none: not known), whom the grant names, and
    // whether it stays. No person is a household device.
    let cases = [
        (Some(Some("sam")), Some("sam"), true),
        (Some(Some("sam")), Some("robin"), false),
        (Some(Some("sam")), None, false),
        (Some(None), Some("sam"), false),
        (Some(None), None, true),
        (None, Some("sam"), false),
        (None, None, false),
    ];
    let person = |id: Option<&str>| id.map(|id| PersonId(id.to_owned()));
    for (last, granted, stays) in cases {
        let (_dir, path) = store_file();
        let store = open(&path);
        let granted = person(granted);
        assert!(store.may_stay_for(granted.as_ref()).unwrap());
        block_on(SignInStore::keep(&*store, sign_in("old"))).unwrap();
        if let Some(last) = last {
            store.keep_signed_in_person(person(last).as_ref()).unwrap();
        }
        let case = format!("{last:?} {granted:?}");
        assert_eq!(
            store.may_stay_for(granted.as_ref()).unwrap(),
            stays,
            "{case}"
        );
        store.mark_home_removed_device().unwrap();
        assert_eq!(
            store.may_stay_for(granted.as_ref()).unwrap(),
            stays,
            "{case}"
        );
    }
}

/// Undo the mark of a removal, as the browser does when it refuses the save.
fn undo_mark(path: &Path) {
    let connection = Connection::open(path).unwrap();
    let undo = "UPDATE signed_in_person SET home_removed_device = 0";
    connection.execute(undo, []).unwrap();
}

/// How many rows name a file that home can send again, and one that it cannot.
fn named_files_of(store: &DeviceStore) -> (usize, usize) {
    let named = super::super::place::named_files(&store.lock().unwrap()).unwrap();
    let contents = |(folder, _): &&(String, String)| folder == "clipboard_contents";
    let not_fetched = named.iter().filter(contents).count();
    (named.len() - not_fetched, not_fetched)
}

/// Sam's store with a photo, a copied file and a change, all kept. Then the
/// browser is full, and once room was made it refuses so many saves and then
/// takes so many.
fn sams_full_store(path: &Path, refusals_in_new_room: usize, saves: usize) -> DeviceStore {
    let mut store = DeviceStore::open(path).unwrap();
    block_on(async {
        store.keep_person_with_sign_in(Some(&PersonId("sam".to_owned())));
        SignInStore::keep(&store, sign_in("c")).await.unwrap();
        store.add(change("c1")).await.unwrap();
        let photo = store.keep_person_photo(None, "sam", "image/png", &[1]);
        assert!(photo.await.unwrap());
    });
    store
        .lock()
        .unwrap()
        .execute_batch(
            "PRAGMA foreign_keys = OFF; \
             INSERT INTO device_clipboard_item_contents \
             (clipboard_item_id, media_type, size_bytes, content_sha256, local_file_name) \
             VALUES ('copy', 'image/png', 1, 'ab', 'copy.bin'); \
             PRAGMA foreign_keys = ON;",
        )
        .unwrap();
    store.place = Arc::new(RefusingPlace {
        saves_in_new_room: AtomicUsize::new(saves),
        refusals_in_new_room: AtomicUsize::new(refusals_in_new_room),
        ..RefusingPlace::default()
    });
    store
}

#[test]
fn a_removal_without_room_takes_the_place_of_what_home_can_send_again() {
    let (_dir, path) = store_file();
    // The room comes a little later: the second try is stored.
    let store = sams_full_store(&path, 1, 1);
    assert_eq!(named_files_of(&store), (1, 1));
    assert!(store.mark_home_removed_device().unwrap());
    undo_mark(&path);
    assert!(block_on(store.store_home_removal()).unwrap());

    // The next start knows it without home, and nothing that waits is lost.
    drop(store);
    let store = open(&path);
    assert!(store.home_removed_device().unwrap());
    assert_eq!(named_files_of(&store), (0, 1));
    assert_eq!(block_on(store.waiting()).unwrap().len(), 1);
}

#[test]
fn a_removal_that_is_refused_goes_along_with_a_later_write() {
    let (_dir, path) = store_file();
    let store = sams_full_store(&path, 0, 0);
    store.mark_home_removed_device().unwrap();
    undo_mark(&path);
    let refused = block_on(store.store_home_removal()).unwrap_err();
    assert_eq!(refused.reason, DeviceCopySaveFailure::Full);
    undo_mark(&path);
    // Hidden in this run all the same.
    assert!(store.home_removed_device().unwrap());
    assert_eq!(store.kept_now().unwrap(), None);
    assert_eq!(store.signed_in_person().unwrap(), None);
    assert_eq!(block_on(LastPageStore::kept(&store)).unwrap(), None);
    assert!(!open(&path).home_removed_device().unwrap());

    let _refused = block_on(store.keep_waiting_registration(&registration("t1")));
    assert!(open(&path).home_removed_device().unwrap());

    // The page asks this to hear that the mark is stored: it goes along although
    // nothing waits.
    let _refused = block_on(store.forget_waiting_registration());
    undo_mark(&path);
    assert!(block_on(store.forget_waiting_registration()).is_err());
    assert!(open(&path).home_removed_device().unwrap());

    // Sam pairs it again: no later write marks it.
    store.keep_person_with_sign_in(Some(&PersonId("sam".to_owned())));
    let _refused = block_on(SignInStore::keep(&store, sign_in("new")));
    let _refused = block_on(store.add(change("c2")));
    assert!(!store.home_removed_device().unwrap());
    assert!(!open(&path).home_removed_device().unwrap());
}

#[test]
fn a_row_whose_file_is_gone_goes_unless_home_cannot_send_it() {
    let (_dir, path) = store_file();
    let store = sams_full_store(&path, 0, 0);
    super::super::place::drop_rows_without_file(&store.lock().unwrap(), &Default::default())
        .unwrap();
    assert_eq!(named_files_of(&store), (0, 1));
}

/// Fill the page this table begins at with nonsense.
fn damage(path: &Path, table: &str) {
    let connection = Connection::open(path).unwrap();
    let (first_page, page_size): (i64, i64) = connection
        .query_row(
            "SELECT rootpage, (SELECT page_size FROM pragma_page_size) \
             FROM sqlite_schema WHERE name = ?1",
            [table],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    // The last connection to close moves everything into the file.
    connection.close().unwrap();
    let mut file = std::fs::read(path).unwrap();
    let start = ((first_page - 1) * page_size) as usize;
    file[start..start + page_size as usize].fill(0x77);
    std::fs::write(path, file).unwrap();
}

#[test]
fn a_damaged_copy_is_told_apart_from_any_other_failure() {
    let start = |path: &Path| {
        let mut connection = Connection::open(path).map_err(StoreError::from)?;
        crate::migrate(&mut connection)?;
        crate::read_what_a_start_needs(&connection)
    };
    let reason = |path: &Path| start(path).unwrap_err().reason;

    let (_dir, path) = store_file();
    std::fs::write(&path, vec![7; 16 * 1024]).unwrap();
    assert_eq!(reason(&path), DeviceCopySaveFailure::Damaged);

    let (_dir, path) = store_file();
    drop(open(&path));
    start(&path).unwrap();
    damage(&path, "kept_sign_in");
    assert_eq!(reason(&path), DeviceCopySaveFailure::Damaged);

    // Of a newer version: whole, and not to be thrown away.
    let (_dir, path) = store_file();
    drop(open(&path));
    let connection = Connection::open(&path).unwrap();
    connection
        .pragma_update(None, "user_version", 9999)
        .unwrap();
    drop(connection);
    assert_eq!(reason(&path), DeviceCopySaveFailure::Other);
}
