//! One app at a time: a lock on a small file beside the database.

use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};

use crate::{Error, Result};

/// Held by an app while it has the database open. The system lets go of the
/// lock when this is dropped, and also when the app crashes or is killed.
#[derive(Debug)]
pub struct InUse {
    /// `None` where no lock can be made, as in a folder that can't be written
    /// to. The database is then opened without one.
    _file: Option<File>,
}

impl InUse {
    /// Takes the lock of the database at `path`, which must exist. The lock
    /// file is empty and stays there.
    ///
    /// # Errors
    /// `InUse` if another app has the database open.
    pub fn take(path: &Path) -> Result<Self> {
        let Ok(file) = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(lock_file(path))
        else {
            return Ok(Self { _file: None });
        };
        match file.try_lock() {
            Ok(()) => Ok(Self { _file: Some(file) }),
            Err(TryLockError::WouldBlock) => Err(Error::InUse),
            Err(TryLockError::Error(_)) => Ok(Self { _file: None }),
        }
    }
}

/// `<database>.lock`. The same one whichever way the path is written. Not the
/// database itself: SQLite has locks of its own on that.
fn lock_file(path: &Path) -> PathBuf {
    let path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let mut name = path.into_os_string();
    name.push(".lock");
    name.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_app_at_a_time() {
        let name = format!("lv-lock-{}.db", std::process::id());
        let path = std::env::temp_dir().join(name);
        std::fs::write(&path, "").unwrap();
        let first = InUse::take(&path).unwrap();
        assert!(matches!(InUse::take(&path), Err(Error::InUse)));
        // The same file by another path.
        let other = path
            .parent()
            .unwrap()
            .join(".")
            .join(path.file_name().unwrap());
        assert!(matches!(InUse::take(&other), Err(Error::InUse)));
        drop(first);
        InUse::take(&path).unwrap();
        // No place for a lock: the database can still be opened.
        InUse::take(Path::new("/nowhere/at-all.db")).unwrap();
        std::fs::remove_file(lock_file(&path)).unwrap();
        std::fs::remove_file(&path).unwrap();
    }
}
