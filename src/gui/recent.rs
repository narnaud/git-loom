//! The repositories the window was on, kept in a file of the user from one
//! run to the next (Spec 024).

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::worktree::canonical;

/// How many repositories the file keeps: the ones opened last.
const MOST: usize = 50;

/// A repository the window was on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Entry {
    /// The working tree to open: the main worktree, else, in a bare
    /// repository, the one the window was last on.
    pub path: PathBuf,
    /// The git directory all its worktrees share, which tells one repository
    /// from another: as [`resolved`] spells it, so that no disk is read to
    /// compare two.
    pub repository: PathBuf,
    /// When, in seconds since the epoch.
    pub opened: i64,
}

/// Where the list is: no file, as in the tests, keeps nothing.
#[derive(Debug, Clone, Default)]
pub(crate) struct Recent {
    file: Option<PathBuf>,
}

impl Recent {
    pub(crate) fn of_user() -> Recent {
        let file = user_dir().map(|dir| dir.join("git-loom").join("repositories.json"));
        Recent { file }
    }

    #[cfg(test)]
    pub(crate) fn at(file: &Path) -> Recent {
        Recent {
            file: Some(file.to_path_buf()),
        }
    }

    /// Every repository, the one opened last first; none where the file
    /// cannot be read.
    pub(crate) fn list(&self) -> Vec<Entry> {
        self.read().unwrap_or_default()
    }

    /// Put `entry` first, in place of what was kept of its repository.
    pub(crate) fn remember(&self, entry: Entry) -> io::Result<()> {
        self.change(|entries| {
            entries.retain(|other| other.repository != entry.repository);
            entries.insert(0, entry);
            entries.truncate(MOST);
        })
    }

    pub(crate) fn forget(&self, repository: &Path) -> io::Result<()> {
        self.change(|entries| entries.retain(|entry| entry.repository != repository))
    }

    /// Read again before each change: another window may have made one.
    fn change(&self, change: impl FnOnce(&mut Vec<Entry>)) -> io::Result<()> {
        let Some(file) = &self.file else {
            return Ok(());
        };
        let mut entries = self.read()?;
        change(&mut entries);
        let dir = file.parent().unwrap_or(Path::new("."));
        std::fs::create_dir_all(dir)?;
        // Renamed into place: another window reads all of it or the last one.
        let mut written = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer_pretty(&mut written, &entries)?;
        written.persist(file)?;
        Ok(())
    }

    /// What the file holds; nothing for one that is not there yet, or that
    /// holds no such list, which the next change writes anew. An error for
    /// one that could not be read, which no change may overwrite.
    fn read(&self) -> io::Result<Vec<Entry>> {
        let Some(file) = &self.file else {
            return Ok(Vec::new());
        };
        match std::fs::read(file) {
            Ok(text) => Ok(serde_json::from_slice(&text).unwrap_or_default()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(e) => Err(e),
        }
    }
}

/// The one spelling of `path`, without the `\\?\` Windows starts it with,
/// so that the file keeping it holds a plain path.
pub(crate) fn resolved(path: &Path) -> PathBuf {
    let path = canonical(path);
    let Some(plain) = path.to_str().and_then(|path| path.strip_prefix(r"\\?\")) else {
        return path;
    };
    match plain.strip_prefix(r"UNC\") {
        Some(share) => PathBuf::from(format!(r"\\{share}")),
        None => PathBuf::from(plain),
    }
}

/// Where the platform keeps what a program remembers of this machine.
fn user_dir() -> Option<PathBuf> {
    let set = |name| {
        let dir = std::env::var_os(name).map(PathBuf::from);
        dir.filter(|dir| dir.is_absolute())
    };
    let home = |dir| std::env::home_dir().map(|home| home.join(dir));
    if cfg!(windows) {
        set("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        home("Library/Application Support")
    } else {
        set("XDG_STATE_HOME").or_else(|| home(".local/state"))
    }
}

#[cfg(test)]
#[path = "recent_test.rs"]
mod tests;
