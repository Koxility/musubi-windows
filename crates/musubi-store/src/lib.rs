//! Configuration, secrets and the local database.

pub mod config;
pub mod db;
pub mod paths;
pub mod secrets;

pub use config::*;
pub use db::{
    Db, DbError, OutboxItem, OutboxOp, ReviewCandidate, ReviewItem, SyncLogEntry, WatchState,
};
pub use paths::Paths;
pub use secrets::{SecretError, SecretKey, SecretStore, open_secret_store};

use std::io::Write;
use std::path::Path;

/// Writes a file atomically: a temporary file that is then renamed.
pub(crate) fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| std::io::Error::other("path has no parent directory"))?;
    let file_name = path
        .file_name()
        .ok_or_else(|| std::io::Error::other("path has no file name"))?
        .to_string_lossy();
    let tmp = dir.join(format!(".{file_name}.{}.tmp", std::process::id()));
    let _ = std::fs::remove_file(&tmp);
    let result = (|| {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        std::fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}
