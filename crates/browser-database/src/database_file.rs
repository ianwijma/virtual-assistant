//! The database's file, as SQLite and the saves share it: who waits for which
//! write, and what SQLite may do after an undo.
//!
//! One write runs at a time. Saves that are asked for meanwhile share the next
//! one.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use futures::channel::oneshot;
use rsqlite_vfs::LockLevel;

use crate::DatabaseError;
use crate::block_file::{BlockFile, BlocksToStore, OutOfMemory};

type SaveResult = Result<(), DatabaseError>;

/// The file, held by the open database and by SQLite's handle.
pub type SharedFile = Arc<Mutex<DatabaseFile>>;

/// Lock the file. It is only held within one step, never while waiting.
pub fn lock_file(file: &SharedFile) -> MutexGuard<'_, DatabaseFile> {
    file.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The answer to a save.
pub enum SaveRequest {
    /// Known at once.
    Answered(SaveResult),
    /// Comes when the write that this save depends on has ended.
    Waits(oneshot::Receiver<SaveResult>),
}

/// Answers for the saves that waited. They are told after the file is
/// unlocked, since telling one may run its code.
#[must_use]
pub struct Answers(Vec<oneshot::Sender<SaveResult>>, SaveResult);

impl Answers {
    pub fn tell(self) {
        for waiter in self.0 {
            // A caller that stopped waiting is no fault.
            let _ = waiter.send(self.1.clone());
        }
    }
}

/// Why SQLite may not use the file now.
#[derive(Debug, PartialEq, Eq)]
pub enum FileRefusal {
    PlaceTaken,
    /// An undo came in the middle of SQLite's transaction. Every step of it is
    /// refused, so that SQLite rolls back and forgets what it holds.
    ChangedUnderTransaction,
    OutOfMemory,
}

impl From<OutOfMemory> for FileRefusal {
    fn from(_: OutOfMemory) -> Self {
        Self::OutOfMemory
    }
}

pub struct DatabaseFile {
    blocks: BlockFile,
    is_connected: bool,
    lock_level: LockLevel,
    changed_under_transaction: bool,
    place_taken: bool,
    /// Told once when the place is taken.
    place_taken_waiters: Vec<oneshot::Sender<()>>,
    /// Writes that no save had asked for were undone, for this reason. Told to
    /// every save until SQLite writes again.
    unasked_undo: Option<DatabaseError>,
    /// The saves that wait for the write that runs.
    storing_waiters: Vec<oneshot::Sender<SaveResult>>,
    /// The saves that wait for the next write.
    sealed_waiters: Vec<oneshot::Sender<SaveResult>>,
}

impl DatabaseFile {
    pub fn new(blocks: BlockFile) -> Self {
        Self {
            blocks,
            is_connected: false,
            lock_level: LockLevel::None,
            changed_under_transaction: false,
            place_taken: false,
            place_taken_waiters: Vec::new(),
            unasked_undo: None,
            storing_waiters: Vec::new(),
            sealed_waiters: Vec::new(),
        }
    }

    // SQLite's side.

    /// Take the one connection. SQLite's locks do nothing here, so a second
    /// connection would spoil the first one's cache. `false` when it is taken.
    pub fn connect(&mut self) -> bool {
        !std::mem::replace(&mut self.is_connected, true)
    }

    pub fn disconnect(&mut self) {
        self.is_connected = false;
        self.unlock(LockLevel::None);
    }

    fn check(&self) -> Result<(), FileRefusal> {
        if self.place_taken {
            Err(FileRefusal::PlaceTaken)
        } else if self.changed_under_transaction {
            Err(FileRefusal::ChangedUnderTransaction)
        } else {
            Ok(())
        }
    }

    pub fn read(&self, target: &mut [u8], offset: u64) -> Result<usize, FileRefusal> {
        self.check()?;
        Ok(self.blocks.read(target, offset))
    }

    pub fn write(&mut self, bytes: &[u8], offset: u64) -> Result<(), FileRefusal> {
        self.check()?;
        self.unasked_undo = None;
        Ok(self.blocks.write(bytes, offset)?)
    }

    pub fn truncate(&mut self, size: u64) -> Result<(), FileRefusal> {
        self.check()?;
        self.unasked_undo = None;
        Ok(self.blocks.truncate(size)?)
    }

    pub fn size(&self) -> Result<u64, FileRefusal> {
        self.check()?;
        Ok(self.blocks.size())
    }

    pub fn lock_level(&self) -> LockLevel {
        self.lock_level
    }

    pub fn lock(&mut self, level: LockLevel) -> Result<(), FileRefusal> {
        self.check()?;
        self.lock_level = self.lock_level.max(level);
        Ok(())
    }

    /// Always works. SQLite compares the file's change counter with its cache
    /// at the next lock, so with the last lock gone it sees an undo by itself.
    pub fn unlock(&mut self, level: LockLevel) {
        self.lock_level = self.lock_level.min(level);
        if self.lock_level == LockLevel::None {
            self.changed_under_transaction = false;
        }
    }

    // The side of the saves.

    /// Nothing may be saved, or cleared, halfway a transaction.
    fn check_no_write_transaction(&self) -> SaveResult {
        if self.lock_level >= LockLevel::Reserved {
            return Err(DatabaseError::Other(
                "a transaction on the database is still open".into(),
            ));
        }
        Ok(())
    }

    /// Ask for everything written so far to be stored.
    pub fn request_save(&mut self) -> SaveRequest {
        if self.place_taken {
            return SaveRequest::Answered(Err(DatabaseError::PlaceTaken));
        }
        if let Err(error) = self.check_no_write_transaction() {
            return SaveRequest::Answered(Err(error));
        }
        if let Some(error) = &self.unasked_undo {
            return SaveRequest::Answered(Err(error.clone()));
        }
        self.blocks.seal();
        let waiters = if self.blocks.has_sealed_changes() {
            &mut self.sealed_waiters
        } else if self.blocks.is_storing() {
            &mut self.storing_waiters
        } else {
            return SaveRequest::Answered(Ok(()));
        };
        let (sender, receiver) = oneshot::channel();
        waiters.push(sender);
        SaveRequest::Waits(receiver)
    }

    /// Empty the database and the kept files, and ask for that to be stored.
    /// It is undone like any other change when it cannot be.
    pub fn request_clear(&mut self) -> SaveRequest {
        if self.place_taken {
            return SaveRequest::Answered(Err(DatabaseError::PlaceTaken));
        }
        if let Err(error) = self.check_no_write_transaction() {
            return SaveRequest::Answered(Err(error));
        }
        if self.blocks.clear().is_err() {
            return SaveRequest::Answered(Err(DatabaseError::Other(
                "there is no memory left to empty the database".into(),
            )));
        }
        self.unasked_undo = None;
        self.note_change_under_transaction();
        self.request_save()
    }

    /// Wait for a clear that has not begun, so that a kept file written after
    /// it is not emptied with it. `None` when there is none to wait for.
    pub fn wait_for_clear(&mut self) -> Option<oneshot::Receiver<SaveResult>> {
        if !self.blocks.clear_is_waiting() {
            return None;
        }
        let (sender, receiver) = oneshot::channel();
        self.sealed_waiters.push(sender);
        Some(receiver)
    }

    /// The next write to begin, if one is due and none is running. It must be
    /// followed by [`Self::finish_write`].
    pub fn begin_write(&mut self) -> Option<BlocksToStore<'_>> {
        let write = self.blocks.begin_storing()?;
        self.storing_waiters = std::mem::take(&mut self.sealed_waiters);
        Some(write)
    }

    /// The write has ended. When it failed, everything not stored is undone.
    pub fn finish_write(&mut self, result: SaveResult) -> Answers {
        let mut waiters = std::mem::take(&mut self.storing_waiters);
        match &result {
            Ok(()) => self.blocks.stored(),
            Err(DatabaseError::PlaceTaken) => {
                waiters.append(&mut self.sealed_waiters);
                self.lose_place().tell();
            }
            Err(error) => {
                waiters.append(&mut self.sealed_waiters);
                if self.blocks.has_open_changes() {
                    self.unasked_undo = Some(error.clone());
                }
                self.blocks.undo();
                self.note_change_under_transaction();
            }
        }
        Answers(waiters, result)
    }

    /// A newer opener has the database: refuse everything from now on, and let
    /// go of the memory. A write that runs still gets its own answer.
    pub fn lose_place(&mut self) -> Answers {
        self.place_taken = true;
        self.blocks = BlockFile::default();
        for waiter in self.place_taken_waiters.drain(..) {
            let _ = waiter.send(());
        }
        Answers(
            std::mem::take(&mut self.sealed_waiters),
            Err(DatabaseError::PlaceTaken),
        )
    }

    /// Wait until this side learns that the place is taken, in whatever way.
    /// Cancelled when the file goes before that.
    pub fn wait_for_taken_place(&mut self) -> oneshot::Receiver<()> {
        let (sender, receiver) = oneshot::channel();
        if self.place_taken {
            let _ = sender.send(());
        } else {
            self.place_taken_waiters.push(sender);
        }
        receiver
    }

    pub fn place_is_taken(&self) -> bool {
        self.place_taken
    }

    fn note_change_under_transaction(&mut self) {
        if self.lock_level != LockLevel::None {
            self.changed_under_transaction = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn waits(request: SaveRequest) -> oneshot::Receiver<SaveResult> {
        match request {
            SaveRequest::Waits(receiver) => receiver,
            SaveRequest::Answered(answer) => panic!("answered at once: {answer:?}"),
        }
    }

    fn answered(request: SaveRequest) -> SaveResult {
        match request {
            SaveRequest::Answered(answer) => answer,
            SaveRequest::Waits(_) => panic!("waits"),
        }
    }

    fn first_byte(file: &DatabaseFile) -> u8 {
        let mut byte = [0];
        file.read(&mut byte, 0).unwrap();
        byte[0]
    }

    #[test]
    fn a_save_waits_for_the_write_it_depends_on() {
        let mut file = DatabaseFile::new(BlockFile::default());
        assert_eq!(answered(file.request_save()), Ok(()));

        file.write(&[1], 0).unwrap();
        let mut first = waits(file.request_save());
        file.begin_write().unwrap();
        // Nothing new: it depends on the write that runs.
        let mut same = waits(file.request_save());
        file.write(&[2], 0).unwrap();
        let mut second = waits(file.request_save());
        // A caller that stops waiting changes nothing.
        drop(waits(file.request_save()));
        assert!(file.begin_write().is_none());

        file.finish_write(Ok(())).tell();
        assert_eq!(first.try_recv(), Ok(Some(Ok(()))));
        assert_eq!(same.try_recv(), Ok(Some(Ok(()))));
        assert_eq!(second.try_recv(), Ok(None));

        file.begin_write().unwrap();
        file.finish_write(Err(DatabaseError::Full)).tell();
        assert_eq!(second.try_recv(), Ok(Some(Err(DatabaseError::Full))));
        assert_eq!(first_byte(&file), 1);
        assert_eq!(answered(file.request_save()), Ok(()));
    }

    #[test]
    fn a_failed_write_fails_the_newer_ones_too() {
        let mut file = DatabaseFile::new(BlockFile::default());
        file.write(&[1], 0).unwrap();
        let mut first = waits(file.request_save());
        file.begin_write().unwrap();
        file.write(&[2], 0).unwrap();
        let mut second = waits(file.request_save());
        file.write(&[3], 0).unwrap();
        file.finish_write(Err(DatabaseError::Full)).tell();
        assert_eq!(first.try_recv(), Ok(Some(Err(DatabaseError::Full))));
        assert_eq!(second.try_recv(), Ok(Some(Err(DatabaseError::Full))));
        assert_eq!(file.size(), Ok(0));
        assert!(file.begin_write().is_none());
        // The third write was undone before its save was asked for.
        assert_eq!(answered(file.request_save()), Err(DatabaseError::Full));
        file.write(&[4], 0).unwrap();
        drop(waits(file.request_save()));
    }

    #[test]
    fn a_kept_file_waits_for_a_clear_that_has_not_begun() {
        let mut file = DatabaseFile::new(BlockFile::default());
        file.write(&[1], 0).unwrap();
        drop(waits(file.request_save()));
        file.begin_write().unwrap();
        drop(waits(file.request_clear()));
        let mut clear = file.wait_for_clear().unwrap();
        file.finish_write(Ok(())).tell();
        assert_eq!(clear.try_recv(), Ok(None));
        // Once it has begun, the browser keeps the order.
        assert!(file.begin_write().unwrap().clears_kept_files);
        assert!(file.wait_for_clear().is_none());
        file.finish_write(Ok(())).tell();
        assert_eq!(clear.try_recv(), Ok(Some(Ok(()))));
    }

    #[test]
    fn a_taken_place_ends_everything() {
        let mut file = DatabaseFile::new(BlockFile::default());
        let mut taken = file.wait_for_taken_place();
        file.write(&[1], 0).unwrap();
        let mut first = waits(file.request_save());
        file.begin_write().unwrap();
        file.write(&[2], 0).unwrap();
        let mut second = waits(file.request_save());
        assert_eq!(taken.try_recv(), Ok(None));
        file.finish_write(Err(DatabaseError::PlaceTaken)).tell();
        assert_eq!(taken.try_recv(), Ok(Some(())));
        assert_eq!(file.wait_for_taken_place().try_recv(), Ok(Some(())));
        for receiver in [&mut first, &mut second] {
            assert_eq!(
                receiver.try_recv(),
                Ok(Some(Err(DatabaseError::PlaceTaken)))
            );
        }
        assert_eq!(file.read(&mut [0], 0), Err(FileRefusal::PlaceTaken));
        assert_eq!(file.write(&[3], 0), Err(FileRefusal::PlaceTaken));
        assert_eq!(
            answered(file.request_save()),
            Err(DatabaseError::PlaceTaken)
        );
        assert!(file.begin_write().is_none());
    }
}
