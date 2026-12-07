//! Where plan files are kept: the disk, or for tests, memory.
//! Every read, write, listing and change stamp the planner makes goes
//! through one [`Store`].

use std::fmt;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

/// One entry of a directory: a file or a directory beneath it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Its name within the directory.
    pub name: String,
    /// Whether it is a directory.
    pub is_dir: bool,
}

impl Entry {
    fn file(name: String) -> Self {
        Self {
            name,
            is_dir: false,
        }
    }

    fn directory(name: String) -> Self {
        Self { name, is_dir: true }
    }
}

/// What changes whenever a file does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stamp {
    /// Its modification time on disk.
    Modified(SystemTime),
}

/// Files by path, as the planner reads and writes them.
pub trait Store: fmt::Debug + Send + Sync + 'static {
    /// The file's text.
    ///
    /// # Errors
    ///
    /// Where there is no such file, or it cannot be read.
    fn read(&self, path: &Path) -> io::Result<String>;

    /// The file's text; none where there is no such file.
    ///
    /// # Errors
    ///
    /// Where there is one and it cannot be read.
    fn read_if_present(&self, path: &Path) -> io::Result<Option<String>> {
        match self.read(path) {
            Ok(text) => Ok(Some(text)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Replaces the file's text whole, or leaves it as it was.
    ///
    /// # Errors
    ///
    /// Where it cannot be written, or its directory does not exist.
    fn write(&self, path: &Path, text: &str) -> io::Result<()>;

    /// Makes `directory` and every directory above it that is missing.
    ///
    /// # Errors
    ///
    /// Where one cannot be made.
    fn create_dir_all(&self, directory: &Path) -> io::Result<()>;

    /// The entries of `directory`, in no particular order.
    ///
    /// # Errors
    ///
    /// Where there is no such directory, or it cannot be read.
    fn list(&self, directory: &Path) -> io::Result<Vec<Entry>>;

    /// Whether `path` is a directory.
    fn is_dir(&self, path: &Path) -> bool;

    /// Whether anything is at `path`.
    fn exists(&self, path: &Path) -> bool;

    /// The file's change stamp; none where there is no file.
    fn stamp(&self, path: &Path) -> Option<Stamp>;

    /// The one path the file at `path` is known by, whatever path named
    /// it, as scenario chains are followed and compared by.
    ///
    /// # Errors
    ///
    /// Where nothing is at `path`.
    fn canonical(&self, path: &Path) -> io::Result<PathBuf>;
}

/// The files on the machine's own disk.
#[derive(Debug, Default, Clone, Copy)]
pub struct DiskStore;

impl Store for DiskStore {
    fn read(&self, path: &Path) -> io::Result<String> {
        std::fs::read_to_string(path)
    }

    fn write(&self, path: &Path, text: &str) -> io::Result<()> {
        crate::client::files::write_atomic(path, text)
    }

    fn create_dir_all(&self, directory: &Path) -> io::Result<()> {
        std::fs::create_dir_all(directory)
    }

    // `file_type` is free on most filesystems; only a symlink costs a stat,
    // so a linked directory can be entered.
    fn list(&self, directory: &Path) -> io::Result<Vec<Entry>> {
        let entries = std::fs::read_dir(directory)?
            .filter_map(Result::ok)
            .map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                let is_dir = entry.file_type().is_ok_and(|kind| {
                    kind.is_dir() || (kind.is_symlink() && entry.path().is_dir())
                });
                if is_dir {
                    Entry::directory(name)
                } else {
                    Entry::file(name)
                }
            })
            .collect();
        Ok(entries)
    }

    fn is_dir(&self, path: &Path) -> bool {
        path.is_dir()
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn stamp(&self, path: &Path) -> Option<Stamp> {
        let modified = std::fs::metadata(path)
            .and_then(|meta| meta.modified())
            .ok()?;
        Some(Stamp::Modified(modified))
    }

    fn canonical(&self, path: &Path) -> io::Result<PathBuf> {
        path.canonicalize()
    }
}

/// `path` from the root with `.` dropped and `..` folded, a `..` at the
/// root staying there.
#[must_use]
pub fn normal(path: &Path) -> PathBuf {
    let mut normal = PathBuf::from("/");
    for component in path.components() {
        match component {
            Component::Normal(part) => normal.push(part),
            Component::ParentDir => {
                normal.pop();
            }
            Component::RootDir | Component::CurDir | Component::Prefix(_) => {}
        }
    }
    normal
}

/// Files in memory, for tests of what runs over a store.
#[cfg(test)]
pub mod memory {
    use std::collections::{BTreeMap, BTreeSet};
    use std::io;
    use std::path::{Component, Path, PathBuf};
    use std::sync::{Arc, Mutex, MutexGuard};
    use std::time::{Duration, SystemTime};

    use super::{Entry, Stamp, Store, normal};

    #[derive(Debug, Default)]
    struct Held {
        /// Each file's text and how many times it was written.
        files: BTreeMap<PathBuf, (String, u64)>,
        /// The directories made, so an empty one still lists.
        directories: BTreeSet<PathBuf>,
    }

    /// Files under absolute paths from `/`, stamped by how many times each
    /// was written. A clone shares them, as another tab shares a browser's
    /// storage.
    #[derive(Debug, Default, Clone)]
    pub struct MemoryStore(Arc<Mutex<Held>>);

    impl MemoryStore {
        fn held(&self) -> MutexGuard<'_, Held> {
            self.0.lock().unwrap()
        }
    }

    impl Store for MemoryStore {
        fn read(&self, path: &Path) -> io::Result<String> {
            let text = self
                .held()
                .files
                .get(&normal(path))
                .map(|(text, _)| text.clone());
            text.ok_or_else(|| not_found(path))
        }

        fn write(&self, path: &Path, text: &str) -> io::Result<()> {
            let path = normal(path);
            if !path
                .parent()
                .is_some_and(|directory| self.is_dir(directory))
            {
                return Err(not_found(&path));
            }
            let mut held = self.held();
            let file = held.files.entry(path).or_default();
            *file = (text.to_owned(), file.1 + 1);
            Ok(())
        }

        fn create_dir_all(&self, directory: &Path) -> io::Result<()> {
            let directory = normal(directory);
            let mut held = self.held();
            for made in directory.ancestors().filter(|made| *made != Path::new("/")) {
                if held.files.contains_key(made) {
                    return Err(io::Error::new(
                        io::ErrorKind::AlreadyExists,
                        format!("{} is a file", made.display()),
                    ));
                }
                held.directories.insert(made.to_path_buf());
            }
            Ok(())
        }

        fn list(&self, directory: &Path) -> io::Result<Vec<Entry>> {
            let directory = normal(directory);
            let held = self.held();
            let made = held.directories.iter().map(|path| (path, false));
            let mut is_held = directory == Path::new("/");
            let mut entries: Vec<Entry> = Vec::new();
            for (path, is_file) in made.chain(held.files.keys().map(|path| (path, true))) {
                let Ok(below) = path.strip_prefix(&directory) else {
                    continue;
                };
                is_held = true;
                let mut parts = below.components();
                let Some(Component::Normal(name)) = parts.next() else {
                    continue;
                };
                let name = name.to_string_lossy().into_owned();
                let is_dir = parts.next().is_some() || !is_file;
                if entries.iter().any(|entry| entry.name == name) {
                    continue;
                }
                entries.push(if is_dir {
                    Entry::directory(name)
                } else {
                    Entry::file(name)
                });
            }
            if is_held {
                Ok(entries)
            } else {
                Err(not_found(&directory))
            }
        }

        fn is_dir(&self, path: &Path) -> bool {
            let path = normal(path);
            let held = self.held();
            path == Path::new("/")
                || held.directories.contains(&path)
                || held
                    .files
                    .keys()
                    .any(|kept| *kept != path && kept.starts_with(&path))
        }

        fn exists(&self, path: &Path) -> bool {
            let is_file = self.held().files.contains_key(&normal(path));
            is_file || self.is_dir(path)
        }

        fn stamp(&self, path: &Path) -> Option<Stamp> {
            let writes = self
                .held()
                .files
                .get(&normal(path))
                .map(|(_, writes)| *writes)?;
            Some(Stamp::Modified(
                SystemTime::UNIX_EPOCH + Duration::from_secs(writes),
            ))
        }

        fn canonical(&self, path: &Path) -> io::Result<PathBuf> {
            if self.exists(path) {
                Ok(normal(path))
            } else {
                Err(not_found(path))
            }
        }
    }

    fn not_found(path: &Path) -> io::Error {
        io::Error::new(
            io::ErrorKind::NotFound,
            format!("no such file: {}", path.display()),
        )
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::memory::MemoryStore;
    use super::*;

    fn workspace() -> MemoryStore {
        let store = MemoryStore::default();
        store.create_dir_all(Path::new("/workspace")).unwrap();
        store
    }

    fn names(store: &impl Store, directory: &str) -> Vec<(String, bool)> {
        let mut names: Vec<_> = store
            .list(Path::new(directory))
            .unwrap()
            .into_iter()
            .map(|entry| (entry.name, entry.is_dir))
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_written_file_reads_back_and_its_stamp_moves_only_on_a_write() {
        let store = workspace();
        let path = Path::new("/workspace/plan.toml");
        assert!(store.stamp(path).is_none());
        store.write(path, "one").unwrap();
        let first = store.stamp(path).unwrap();
        assert_eq!(store.read(path).unwrap(), "one");
        assert_eq!(store.stamp(path), Some(first));
        store.write(path, "two").unwrap();
        assert_ne!(store.stamp(path), Some(first));
        assert_eq!(
            store
                .read(Path::new("/workspace/./x/../plan.toml"))
                .unwrap(),
            "two"
        );
    }

    #[test]
    fn a_directory_lists_its_files_and_the_directories_beneath_it() {
        let store = workspace();
        store.create_dir_all(Path::new("/workspace/old")).unwrap();
        store.write(Path::new("/workspace/a.toml"), "").unwrap();
        store.write(Path::new("/workspace/old/b.toml"), "").unwrap();
        assert_eq!(
            names(&store, "/workspace"),
            [("a.toml".to_owned(), false), ("old".to_owned(), true)]
        );
        assert_eq!(names(&store, "/"), [("workspace".to_owned(), true)]);
        assert!(store.list(Path::new("/missing")).is_err());
    }

    #[test]
    fn a_file_is_written_only_into_a_directory_there_is() {
        let store = workspace();
        assert!(store.write(Path::new("/nowhere/plan.toml"), "").is_err());
        assert!(store.stamp(Path::new("/nowhere/plan.toml")).is_none());
        store.write(Path::new("/workspace/plan.toml"), "").unwrap();
        assert!(
            store
                .create_dir_all(Path::new("/workspace/plan.toml"))
                .is_err()
        );
    }

    #[test]
    fn a_path_is_canonical_only_where_something_is() {
        let store = workspace();
        store.write(Path::new("/workspace/plan.toml"), "").unwrap();
        assert_eq!(
            store
                .canonical(Path::new("/workspace/../workspace/plan.toml"))
                .unwrap(),
            PathBuf::from("/workspace/plan.toml")
        );
        assert!(store.canonical(Path::new("/workspace/gone.toml")).is_err());
        assert!(store.exists(Path::new("/workspace")));
    }

    #[test]
    fn another_store_over_the_same_backend_sees_a_write() {
        let mine = MemoryStore::default();
        mine.create_dir_all(Path::new("/workspace")).unwrap();
        let theirs = mine.clone();
        let path = Path::new("/workspace/plan.toml");
        mine.write(path, "one").unwrap();
        let seen = theirs.stamp(path);
        mine.write(path, "two").unwrap();
        assert_ne!(theirs.stamp(path), seen);
    }

    /// A fresh directory on disk for the test `name`.
    pub(crate) fn on_disk(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("scotfree-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_write_to_disk_moves_the_files_stamp() {
        let dir = on_disk("disk-stamp");
        let path = dir.join("plan.toml");
        assert!(DiskStore.stamp(&path).is_none());
        DiskStore.write(&path, "one").unwrap();
        // Backdated, so a second write in the same clock tick still moves it.
        let long_ago = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
        let file = std::fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(long_ago).unwrap();
        assert_eq!(DiskStore.stamp(&path), Some(Stamp::Modified(long_ago)));
        DiskStore.write(&path, "two").unwrap();
        assert_ne!(DiskStore.stamp(&path), Some(Stamp::Modified(long_ago)));
        assert_eq!(DiskStore.read(&path).unwrap(), "two");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_directory_on_disk_lists_its_files_and_enters_a_linked_directory() {
        let dir = on_disk("disk-list");
        DiskStore.create_dir_all(&dir.join("old")).unwrap();
        DiskStore.write(&dir.join("a.toml"), "").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(dir.join("old"), dir.join("linked")).unwrap();
        let mut expected = vec![("a.toml".to_owned(), false), ("old".to_owned(), true)];
        if cfg!(unix) {
            expected.insert(1, ("linked".to_owned(), true));
        }
        assert_eq!(names(&DiskStore, dir.to_str().unwrap()), expected);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
