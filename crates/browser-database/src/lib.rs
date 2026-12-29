//! The place where a SQLite database is kept in a browser.
//!
//! SQLite works on a file in memory, through a small VFS. The blocks that
//! changed are written to IndexedDB, all or nothing, and are undone in memory
//! when the browser refuses them. The newest opener of a database has it: an
//! older one can no longer read or write.
//!
//! [`BrowserDatabase`] exists only in the browser build. Everything that does
//! not touch the browser is also built for the tests.

mod error;

#[cfg(any(test, target_arch = "wasm32"))]
mod block_file;
#[cfg(any(test, target_arch = "wasm32"))]
mod database_file;
#[cfg(any(test, target_arch = "wasm32"))]
mod vfs;

#[cfg(target_arch = "wasm32")]
mod browser;
#[cfg(target_arch = "wasm32")]
mod indexed_db;

pub use error::DatabaseError;

#[cfg(target_arch = "wasm32")]
pub use browser::BrowserDatabase;
#[cfg(target_arch = "wasm32")]
pub use vfs::VFS_NAME;
