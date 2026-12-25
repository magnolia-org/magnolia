//! json files in the app data directory.

use serde::{de::DeserializeOwned, Serialize};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{PoisonError, RwLock};

/// a value kept in memory and written back to its file on every change.
pub(crate) struct JsonFile<T> {
    path: PathBuf,
    value: RwLock<T>,
}

impl<T: Serialize + DeserializeOwned + Default> JsonFile<T> {
    /// a missing file starts out empty. an unreadable one does too, but is kept next to the new one.
    pub fn open(path: PathBuf) -> Self {
        let value = match fs::read(&path) {
            Ok(content) => serde_json::from_slice(&content).unwrap_or_else(|e| {
                log::error!("{} is unreadable, starting over: {e}", path.display());
                let _ = fs::rename(&path, path.with_extension("json.broken"));
                T::default()
            }),
            Err(e) => {
                if e.kind() != io::ErrorKind::NotFound {
                    log::error!("failed to read {}: {e}", path.display());
                }
                T::default()
            }
        };
        Self { path, value: RwLock::new(value) }
    }

    pub fn read<R>(&self, read: impl FnOnce(&T) -> R) -> R {
        read(&self.value.read().unwrap_or_else(PoisonError::into_inner))
    }

    pub fn update<R>(&self, change: impl FnOnce(&mut T) -> R) -> R {
        let mut value = self.value.write().unwrap_or_else(PoisonError::into_inner);
        let result = change(&mut value);
        if let Err(e) = self.save(&value) {
            log::error!("failed to save {}: {e}", self.path.display());
        }
        result
    }

    fn save(&self, value: &T) -> io::Result<()> {
        write_atomically(&self.path, &serde_json::to_vec_pretty(value)?)
    }
}

/// replaces a file in one step, so a crash can't leave half of it behind. only the user can
/// read it, since some of these files hold api keys.
pub(crate) fn write_atomically(path: &Path, content: &[u8]) -> io::Result<()> {
    // the file may be a link into someone's dotfiles, which has to stay one
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let mut name = target.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    let temporary = target.with_file_name(name);

    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);

    let mut file = options.open(&temporary)?;
    file.write_all(content)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&temporary, &target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_survive_a_reload() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("numbers.json");
        let file = JsonFile::<Vec<u32>>::open(path.clone());
        file.update(|numbers| numbers.push(7));

        assert_eq!(JsonFile::<Vec<u32>>::open(path).read(Clone::clone), vec![7]);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn a_broken_file_is_set_aside() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("numbers.json");
        fs::write(&path, "[1, 2").unwrap();

        assert!(JsonFile::<Vec<u32>>::open(path).read(Vec::is_empty));
        assert_eq!(fs::read_to_string(dir.path().join("numbers.json.broken")).unwrap(), "[1, 2");
    }

    #[cfg(unix)]
    #[test]
    fn saved_files_are_private() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("keys.json");
        fs::write(&path, "[]").unwrap();
        write_atomically(&path, b"[1]").unwrap();
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
    }
}
