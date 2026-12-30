//! The list of repositories the window can open: its start page while it is
//! on none, else over its panes (Spec 024).

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};

use crate::core::layout::PaneLayout;
use crate::core::repo;
use crate::core::ui::Level;
use crate::git::git_worktree::dir_name;
use crate::gui::recent::{Entry, Recent};
use crate::gui::state::State;
use crate::session;
use crate::worktree;

pub(crate) struct Repositories {
    pub entries: Vec<Listed>,
    /// Which one the keys act on.
    pub cursor: usize,
    /// Why the last thing asked of the list was not done.
    pub refused: Option<Refused>,
}

pub(crate) struct Listed {
    pub entry: Entry,
    /// The one the window is on.
    pub here: bool,
}

impl Listed {
    /// The name of its folder, then where that is.
    pub(crate) fn names(&self) -> (String, String) {
        let folder = &self.entry.path;
        let parent = folder.parent().map(shown).unwrap_or_default();
        (name(folder), parent)
    }
}

pub(crate) struct Refused {
    pub title: String,
    pub why: String,
}

impl Refused {
    fn new(title: impl Into<String>, why: impl ToString) -> Refused {
        Refused {
            title: title.into(),
            why: why.to_string(),
        }
    }

    fn opening(folder: &Path, why: impl ToString) -> Refused {
        Refused::new(format!("{} cannot be opened", name(folder)), why)
    }
}

/// How a folder is called: its own name, or its path for the root of a
/// drive.
fn name(folder: &Path) -> String {
    match dir_name(folder) {
        name if name.is_empty() => shown(folder),
        name => name,
    }
}

/// `path` as the platform writes it: git has `/` everywhere, and one ending
/// a working tree.
fn shown(path: &Path) -> String {
    let path = path.components().as_path().display().to_string();
    match cfg!(windows) {
        true => path.replace('/', "\\"),
        false => path,
    }
}

/// The working tree of the repository `found`; none where there is none.
fn working_tree(found: Result<git2::Repository, git2::Error>) -> Result<Option<PathBuf>> {
    let repo = match found {
        Ok(repo) => repo,
        Err(e) if e.code() == git2::ErrorCode::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let workdir = repo.workdir().context(
        "A bare repository has no working tree: open the folder of one of its worktrees",
    )?;
    Ok(Some(workdir.to_path_buf()))
}

/// The main worktree of the repository `workdir` is of; none for a bare one.
fn main_worktree(workdir: &Path) -> Option<PathBuf> {
    let repo = git2::Repository::open(workdir).ok()?;
    let main = git2::Repository::open(repo.commondir()).ok()?;
    main.workdir().map(Path::to_path_buf)
}

fn outside(folder: &Path) -> String {
    format!("{} is not in a git repository", shown(folder))
}

impl State {
    /// What a window starts on: the repository the process runs in, else its
    /// start page, which says why. `git` is what the check of git found.
    pub(crate) fn launch(git: Result<()>, flag: Option<PaneLayout>, recent: Recent) -> State {
        let on_none = |refused| State::with_none(flag, recent.clone(), refused);
        if let Err(error) = git {
            return on_none(Some(Refused::new("Git cannot be used", error)));
        }
        let folder = std::env::current_dir().unwrap_or_default();
        let folder = match working_tree(git2::Repository::discover(&folder)) {
            Ok(Some(workdir)) => workdir,
            // Nothing went wrong: a shortcut starts the window anywhere.
            Ok(None) => {
                let mut state = on_none(None);
                state.say(Level::Plain, outside(&folder));
                return state;
            }
            Err(error) => return on_none(Some(Refused::opening(&folder, error))),
        };
        match State::load_with(flag, recent.clone()) {
            Ok(state) => state,
            Err(error) => on_none(Some(Refused::opening(&folder, error))),
        }
    }

    /// Whether the window is on no repository.
    pub(crate) fn on_none(&self) -> bool {
        self.on_none
    }

    pub(crate) fn repositories(&self) -> Option<&Repositories> {
        self.repositories.as_ref()
    }

    /// `Ctrl-O`, or the button of the bar: list the repositories over the
    /// panes, the keys on the last one the window was on before this one.
    pub(crate) fn open_repositories(&mut self) {
        if !self.held() {
            self.list_repositories();
        }
    }

    /// A window on no repository keeps its list: it shows nothing else.
    pub(crate) fn close_repositories(&mut self) {
        if !self.on_none {
            self.repositories = None;
        }
    }

    /// Read the list, the keys on the first one the window is not on.
    pub(super) fn list_repositories(&mut self) {
        let listed = |entry: Entry| Listed {
            here: entry.repository == self.shared_dir,
            entry,
        };
        let entries: Vec<Listed> = self.recent.list().into_iter().map(listed).collect();
        let other = entries.iter().position(|listed| !listed.here);
        self.repositories = Some(Repositories {
            cursor: other.unwrap_or(0),
            entries,
            refused: None,
        });
    }

    pub(crate) fn repository_moved(&mut self, down: bool) {
        let Some(list) = &mut self.repositories else {
            return;
        };
        let last = list.entries.len().saturating_sub(1);
        list.cursor = match down {
            true => (list.cursor + 1).min(last),
            false => list.cursor.saturating_sub(1),
        };
    }

    /// Take the repository at `index` off the list, its folder left as it
    /// is; not the one the window is on.
    pub(crate) fn repository_removed(&mut self, index: usize) {
        let Some(list) = &mut self.repositories else {
            return;
        };
        let listed = list.entries.get(index);
        let Some(listed) = listed.filter(|listed| !listed.here) else {
            return;
        };
        if let Err(error) = self.recent.forget(&listed.entry.repository) {
            list.refused = Some(Refused::new("The list could not be saved", error));
            return;
        }
        list.entries.remove(index);
        list.refused = None;
        // The keys stay on the one they were on.
        let above = usize::from(index < list.cursor);
        let last = list.entries.len().saturating_sub(1);
        list.cursor = (list.cursor - above).min(last);
    }

    /// The repository at `index` was picked: whether the window went to it.
    pub(crate) fn repository_picked(&mut self, index: usize) -> bool {
        let Some(list) = &mut self.repositories else {
            return false;
        };
        let Some(listed) = list.entries.get(index) else {
            return false;
        };
        list.cursor = index;
        if listed.here {
            self.close_repositories();
            return false;
        }
        let folder = listed.entry.path.clone();
        // Not searched for: around a folder that lost its own is another one.
        self.go_or_refuse(&folder, || {
            let workdir = working_tree(git2::Repository::open(&folder))?;
            workdir.with_context(|| format!("{} is not a git repository", shown(&folder)))
        })
    }

    /// Go to the repository `folder` is in, or say over the list why it
    /// cannot be opened, the window staying where it is; whether it went.
    pub(crate) fn folder_picked(&mut self, folder: &Path) -> bool {
        self.go_or_refuse(folder, || {
            working_tree(git2::Repository::discover(folder))?.with_context(|| outside(folder))
        })
    }

    fn go_or_refuse(&mut self, folder: &Path, workdir: impl FnOnce() -> Result<PathBuf>) -> bool {
        // The dialog picking a folder is the system's: what is over the
        // panes may have changed under it.
        if self.repositories.is_none() || self.busy() {
            return false;
        }
        let went = self.go_to(folder, workdir);
        if let (Err(error), Some(list)) = (&went, &mut self.repositories) {
            list.refused = Some(Refused::opening(folder, error));
        }
        went.unwrap_or(false)
    }

    /// Go to `workdir`, the working tree of what `folder` names, asked for
    /// once that is there.
    fn go_to(&mut self, folder: &Path, workdir: impl FnOnce() -> Result<PathBuf>) -> Result<bool> {
        crate::git::check_git_version()?;
        ensure!(folder.is_dir(), "There is no folder {}", shown(folder));
        let workdir = workdir()?;
        if !self.on_none
            && worktree::canonical(&workdir) == worktree::canonical(&self.snapshot.workdir)
        {
            self.close_repositories();
            return Ok(false);
        }
        let opened = session::open_at(&workdir)?;
        let layout = self.flag.unwrap_or_else(|| repo::gui_layout(&opened.repo));
        // Last: until then, every command still acts on the one shown.
        std::env::set_current_dir(&workdir)?;
        self.reopen(opened, layout);
        Ok(true)
    }

    /// Put the repository the window is on first in the list.
    pub(super) fn remember(&mut self) {
        let workdir = &self.snapshot.workdir;
        let entry = Entry {
            path: main_worktree(workdir).unwrap_or_else(|| workdir.clone()),
            repository: self.shared_dir.clone(),
            opened: chrono::Utc::now().timestamp(),
        };
        if self.recent.remember(entry).is_err() {
            self.say(Level::Warn, "could not save the list of repositories");
        }
    }
}

#[cfg(test)]
#[path = "repositories_test.rs"]
mod tests;
