//! Auto-reload: polls a cheap fingerprint of the repo, watches the working
//! tree, and says when the view is stale (Spec 020).

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use crate::session::paused::PausedId;
use crate::session::tree_watch::TreeWatch;

const INTERVAL: Duration = Duration::from_secs(2);

/// Polls a fingerprint at a fixed interval while on, so a reload is due at most once per interval.
pub(crate) struct Watch<T> {
    loaded: T,
    on: bool,
    next_poll: Instant,
}

impl<T: PartialEq> Watch<T> {
    pub(crate) fn new(loaded: T, on: bool, now: Instant) -> Self {
        Watch {
            loaded,
            on,
            next_poll: now + INTERVAL,
        }
    }

    pub(crate) fn is_on(&self) -> bool {
        self.on
    }

    /// Flip on/off and return the new state; the fingerprint kept meanwhile is still compared.
    pub(crate) fn toggle(&mut self, now: Instant) -> bool {
        self.on = !self.on;
        self.next_poll = now + INTERVAL;
        self.on
    }

    pub(crate) fn due(&mut self, now: Instant, read: impl FnOnce() -> T) -> bool {
        if !self.on || now < self.next_poll {
            return false;
        }
        self.next_poll = now + INTERVAL;
        read() != self.loaded
    }

    /// Whether `stamp` is not the one taken before the last load.
    pub(crate) fn differs(&self, stamp: &T) -> bool {
        *stamp != self.loaded
    }

    /// Record the fingerprint taken just before a load.
    pub(crate) fn loaded(&mut self, stamp: T, now: Instant) {
        self.loaded = stamp;
        self.restart(now);
    }

    /// Poll next a whole interval after `now`.
    pub(crate) fn restart(&mut self, now: Instant) {
        self.next_poll = now + INTERVAL;
    }
}

/// How one file is fingerprinted; `None` in [`FsStamp`] when it is missing.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Stamp {
    /// A ref keeps its length when it moves, so only its value tells.
    Content(Vec<u8>),
    /// Large files: reading them every poll would cost more than a rare miss.
    Meta(SystemTime, u64),
}

pub(crate) type FsStamp = Vec<(PathBuf, Option<Stamp>)>;

/// Content of `HEAD` and every file under `refs/`; modification time and size
/// of the index and `packed-refs`. Linked worktrees keep refs in the common dir.
fn fs_stamp(git_dir: &Path) -> FsStamp {
    let common = std::fs::read_to_string(git_dir.join("commondir"))
        .map(|rel| git_dir.join(rel.trim()))
        .unwrap_or_else(|_| git_dir.to_path_buf());
    let mut out = vec![
        content(git_dir.join("HEAD")),
        meta(git_dir.join("index")),
        meta(common.join("packed-refs")),
    ];
    walk(&common.join("refs"), &mut out);
    out
}

fn content(path: PathBuf) -> (PathBuf, Option<Stamp>) {
    let stamp = std::fs::read(&path).ok().map(Stamp::Content);
    (path, stamp)
}

fn meta(path: PathBuf) -> (PathBuf, Option<Stamp>) {
    let stamp = std::fs::metadata(&path)
        .ok()
        .and_then(|m| Some(Stamp::Meta(m.modified().ok()?, m.len())));
    (path, stamp)
}

fn walk(dir: &Path, out: &mut FsStamp) {
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<_> = read.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            walk(&path, out);
        } else {
            out.push(content(path));
        }
    }
}

/// What auto-reload compares: the repo files a reload reads, and the paused operation.
pub(crate) type RepoStamp = (FsStamp, Option<PausedId>);

pub(crate) fn repo_stamp(git_dir: &Path) -> RepoStamp {
    (fs_stamp(git_dir), PausedId::load(git_dir))
}

/// Why a read is due.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Due {
    /// The repo moved: its refs, its index or its paused operation.
    Repo,
    /// Only files of the working tree changed.
    Tree,
}

/// Auto-reload as both front-ends take it: the fingerprint polled, the
/// working tree watched, a pause shown once it holds still, and a failure
/// told once.
pub(crate) struct AutoReload {
    watch: Watch<RepoStamp>,
    tree: Option<TreeWatch>,
    /// When the working tree is next looked at: once an interval at most, so
    /// a file written on and on does not read the repo each time it pauses.
    next_tree: Instant,
    git_dir: PathBuf,
    /// The fingerprint a check found a new pause at, and when, which a check
    /// an interval later must find still for the pause to show: a rebase
    /// another terminal runs is no pause.
    unsteady: Option<(RepoStamp, Instant)>,
    /// The error of the last read that failed.
    failed: Option<String>,
}

impl AutoReload {
    /// Auto-reload of the repo at `git_dir`, last read at `stamp`; its
    /// working tree is watched once [`AutoReload::watch_tree`] says where.
    pub(crate) fn new(stamp: RepoStamp, git_dir: &Path, on: bool, now: Instant) -> Self {
        AutoReload {
            watch: Watch::new(stamp, on, now),
            tree: None,
            next_tree: now,
            git_dir: git_dir.to_path_buf(),
            unsteady: None,
            failed: None,
        }
    }

    /// Watch the working tree at `workdir`; false where the OS cannot.
    pub(crate) fn watch_tree(&mut self, workdir: &Path) -> bool {
        self.tree = TreeWatch::start(workdir);
        self.tree.is_some()
    }

    pub(crate) fn is_on(&self) -> bool {
        self.watch.is_on()
    }

    pub(crate) fn toggle(&mut self, now: Instant) -> bool {
        self.watch.toggle(now)
    }

    /// Whether a read is due at `now`, and why: the fingerprint every
    /// interval, the working tree once it holds still, at most once an
    /// interval.
    pub(crate) fn due(&mut self, now: Instant) -> Option<Due> {
        if !self.is_on() {
            return None;
        }
        let tree =
            now >= self.next_tree && self.tree.as_mut().is_some_and(|tree| tree.settled(now));
        if tree {
            self.next_tree = now + INTERVAL;
        }
        let git_dir = &self.git_dir;
        if self.watch.due(now, || repo_stamp(git_dir)) {
            return Some(Due::Repo);
        }
        match tree {
            true if self.watch.differs(&repo_stamp(git_dir)) => Some(Due::Repo),
            true => Some(Due::Tree),
            false => None,
        }
    }

    /// A read starts: the fingerprint to record once it lands. What the
    /// working tree changed until now is in it.
    pub(crate) fn reading(&mut self) -> RepoStamp {
        if let Some(tree) = &mut self.tree {
            tree.forget();
        }
        repo_stamp(&self.git_dir)
    }

    /// A read taken at `stamp` landed.
    pub(crate) fn loaded(&mut self, stamp: RepoStamp, now: Instant) {
        self.watch.loaded(stamp, now);
        self.unsteady = None;
        self.failed = None;
    }

    /// A read a check asked for, taken at `stamp`, found a pause the view
    /// does not show at `now`: whether to show it, which the repo holding
    /// still at it a whole interval says. Until then the view stays, and the
    /// next poll reads again.
    pub(crate) fn steady_pause(&mut self, stamp: &RepoStamp, now: Instant) -> bool {
        match &self.unsteady {
            // A check of the working tree may come sooner than the poll.
            Some((seen, since)) if seen == stamp => now >= *since + INTERVAL,
            _ => {
                self.unsteady = Some((stamp.clone(), now));
                self.watch.restart(now);
                false
            }
        }
    }

    /// A read failed with `error`: whether a check's read tells it, which
    /// the same failure again does not, whoever read first. While the
    /// fingerprint is the one loaded, which the poll leaves be, the working
    /// tree counts as changed again, for a check to retry.
    pub(crate) fn failed(&mut self, error: &str) -> bool {
        if let Some(tree) = &self.tree
            && !self.watch.differs(&repo_stamp(&self.git_dir))
        {
            tree.changed();
        }
        if self.failed.as_deref() == Some(error) {
            return false;
        }
        self.failed = Some(error.to_string());
        true
    }
}

#[cfg(test)]
#[path = "watch_test.rs"]
mod tests;
