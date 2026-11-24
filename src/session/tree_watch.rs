//! Which files of the working tree changed, as the OS tells it: the
//! fingerprint auto-reload polls leaves the working tree out (Spec 020).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use notify::event::ModifyKind;
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};

/// How long the working tree stays still before a change is taken up: an
/// editor's save, or a build, is several events.
pub(crate) const QUIET: Duration = Duration::from_millis(300);

/// inotify watches a directory at a time, out of a count every program of
/// the user shares: the directories git ignores, a build's output, take
/// none. Elsewhere one watch takes the whole tree.
const BY_DIRECTORY: bool = cfg!(any(target_os = "linux", target_os = "android"));

/// A watch of the working tree, for as long as it lives.
pub(crate) struct TreeWatch {
    /// When the last file git sees changed, until taken.
    last: Arc<Mutex<Option<Instant>>>,
    watcher: RecommendedWatcher,
    /// Directories made since the last look, to watch too.
    made: Receiver<PathBuf>,
    sight: Sight,
}

/// What git sees of the working tree: not its own directory, nor what it
/// ignores.
struct Sight {
    repo: git2::Repository,
    root: PathBuf,
    git_dir: PathBuf,
    exclude: PathBuf,
    /// Whether git ignores each directory a change was told in, asked once:
    /// a build's burst shares a few, and Windows drops, untold, what a slow
    /// look leaves waiting. Forgotten once a file of ignore rules changes.
    ignored: HashMap<PathBuf, bool>,
}

impl Sight {
    fn open(workdir: &Path) -> Option<Sight> {
        let repo = git2::Repository::open(workdir).ok()?;
        let git_dir = repo.path().to_path_buf();
        Some(Sight {
            repo,
            root: workdir.to_path_buf(),
            exclude: git_dir.join("info").join("exclude"),
            git_dir,
            ignored: HashMap::new(),
        })
    }

    fn sees(&mut self, path: &Path) -> bool {
        if path.starts_with(&self.git_dir) || self.under_ignored(path) {
            return false;
        }
        let relative = path.strip_prefix(&self.root).unwrap_or(path);
        let repo = &self.repo;
        let ignored = |path: &Path| repo.is_path_ignored(path).unwrap_or(false);
        // Outermost first: what an ignored one holds, a build's ever new
        // directories, is never kept.
        let unknown: Vec<&Path> = dirs(relative)
            .filter(|dir| !self.ignored.contains_key(*dir))
            .collect();
        for dir in unknown.into_iter().rev() {
            let is_ignored = ignored(dir);
            // Gone, a directory reads as a file to a pattern for directories.
            if self.root.join(dir).is_dir() {
                self.ignored.insert(dir.to_path_buf(), is_ignored);
            }
            if is_ignored {
                return false;
            }
        }
        !ignored(relative)
    }

    /// Whether a directory known ignored holds `path`: git ignores all of it.
    fn under_ignored(&self, path: &Path) -> bool {
        let relative = path.strip_prefix(&self.root).unwrap_or(path);
        dirs(relative).any(|dir| self.ignored.get(dir) == Some(&true))
    }

    /// Whether `path` holds rules of what git ignores; not one in an ignored
    /// directory, which git never reads.
    fn rules(&self, path: &Path) -> bool {
        let named = path.file_name().is_some_and(|name| name == ".gitignore");
        (named && !self.under_ignored(path)) || path == self.exclude
    }
}

/// The directories holding `relative`, innermost first.
fn dirs(relative: &Path) -> impl Iterator<Item = &Path> {
    relative
        .ancestors()
        .skip(1)
        .filter(|dir| !dir.as_os_str().is_empty())
}

impl TreeWatch {
    /// Watch the working tree at `workdir`; none when the OS cannot.
    pub(crate) fn start(workdir: &Path) -> Option<TreeWatch> {
        let mut events = Sight::open(workdir)?;
        let (tell_made, made) = mpsc::channel();
        let last = Arc::new(Mutex::new(None));
        let seen = Arc::clone(&last);
        let watcher = notify::recommended_watcher(move |event: notify::Result<Event>| {
            let changed = match event {
                // The OS lost track of what changed: everything may have.
                Err(_) => true,
                Ok(event) if event.need_rescan() => true,
                Ok(event) => changes(&event, &mut events, |dir| {
                    let _ = tell_made.send(dir.to_path_buf());
                }),
            };
            if changed {
                *seen.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
            }
        })
        .ok()?;
        let mut watch = TreeWatch {
            last,
            watcher,
            made,
            sight: Sight::open(workdir)?,
        };
        watch.add(workdir)?;
        Some(watch)
    }

    /// Watch `dir`, and under inotify each directory in it git sees; none
    /// when `dir` itself cannot be.
    fn add(&mut self, dir: &Path) -> Option<()> {
        if !BY_DIRECTORY {
            return self.watcher.watch(dir, RecursiveMode::Recursive).ok();
        }
        self.watcher.watch(dir, RecursiveMode::NonRecursive).ok()?;
        let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
        for entry in entries {
            // Not through a link: what it leads to may be anywhere.
            let is_dir = entry.file_type().is_ok_and(|kind| kind.is_dir());
            let path = entry.path();
            if is_dir && self.sight.sees(&path) {
                // One gone or unreadable leaves the others watched.
                let _ = self.add(&path);
            }
        }
        Some(())
    }

    /// Watch the directories made since the last look. Never with `last`
    /// locked: inotify's `watch` waits on the thread whose callback takes it.
    fn watch_made(&mut self) {
        while let Ok(dir) = self.made.try_recv() {
            // Best effort: a directory left unwatched is read on the next
            // change elsewhere, or on F5.
            let _ = self.add(&dir);
        }
    }

    /// Whether a file changed, the tree still since `QUIET` at `now`; a
    /// change is told once.
    pub(crate) fn settled(&mut self, now: Instant) -> bool {
        self.watch_made();
        let mut last = self.last.lock().unwrap_or_else(|e| e.into_inner());
        match *last {
            Some(at) if at + QUIET <= now => {
                *last = None;
                true
            }
            _ => false,
        }
    }

    /// The repository is being read: what changed until now is in it. The
    /// directories made until now are watched first, or what they get next
    /// would go untold.
    pub(crate) fn forget(&mut self) {
        self.watch_made();
        *self.last.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    /// Count the tree changed now, for a check to read it again.
    pub(crate) fn changed(&self) {
        *self.last.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
    }
}

/// Whether `event` changed a file `sight` sees; a directory it made or
/// moved in goes to `made`, to be watched under inotify, which forgets one
/// moved away. A read is no change, nor, where the OS tells them apart, a
/// timestamp; and a directory is told modified for what changed in it,
/// which is told on its own.
fn changes(event: &Event, sight: &mut Sight, mut made: impl FnMut(&Path)) -> bool {
    if event.paths.iter().any(|path| sight.rules(path)) {
        sight.ignored.clear();
    }
    match event.kind {
        EventKind::Create(_) | EventKind::Modify(ModifyKind::Name(_)) => {
            if BY_DIRECTORY {
                // Not through a link, as the first walk.
                let is_dir = |path: &&PathBuf| path.symlink_metadata().is_ok_and(|m| m.is_dir());
                let dirs = event.paths.iter().filter(is_dir);
                dirs.filter(|dir| sight.sees(dir)).for_each(|dir| made(dir));
            }
            event.paths.iter().any(|path| sight.sees(path))
        }
        EventKind::Remove(_) => event.paths.iter().any(|path| sight.sees(path)),
        EventKind::Modify(ModifyKind::Metadata(_)) => false,
        EventKind::Modify(_) => event
            .paths
            .iter()
            .any(|path| sight.sees(path) && !path.is_dir()),
        EventKind::Access(_) | EventKind::Any | EventKind::Other => false,
    }
}

#[cfg(test)]
#[path = "tree_watch_test.rs"]
mod tests;
