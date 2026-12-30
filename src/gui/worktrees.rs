//! The worktree the window is on, and going to another (Spec 024).

use std::path::Path;

use crate::core::ui::Level;
use crate::git::git_worktree::dir_name;
use crate::gui::forms::Form;
use crate::gui::state::State;
use crate::session;
use crate::worktree::{self, Entry};

/// What, set in the environment, every git the process starts follows to
/// one repository, working tree or index, whatever directory it runs in.
const HOLDING: [&str; 3] = ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"];

/// The first of [`HOLDING`] that `set` finds in the environment.
pub(super) fn holding(set: impl Fn(&str) -> bool) -> Option<&'static str> {
    HOLDING.into_iter().find(|name| set(name))
}

/// The directory of the worktree at `index`, led by as many of its parents
/// as tell it from the others of that name.
fn label(entries: &[Entry], index: usize) -> String {
    let path = &entries[index].path;
    let name = dir_name(path);
    let namesakes: Vec<String> = entries
        .iter()
        .enumerate()
        .filter(|(i, entry)| *i != index && dir_name(&entry.path) == name)
        .map(|(_, entry)| entry.path.to_string_lossy().into_owned())
        .collect();
    if namesakes.is_empty() {
        return name;
    }
    let path = path.to_string_lossy();
    let alone = |parts: &usize| {
        let own = tail(&path, *parts);
        namesakes.iter().all(|other| tail(other, *parts) != own)
    };
    let parts = (2..=path.split('/').count()).find(alone);
    parts.map_or(&*path, |parts| tail(&path, parts)).to_string()
}

/// The last `parts` parts of `path`, which git lists with `/` everywhere.
fn tail(path: &str, parts: usize) -> &str {
    match path.rmatch_indices('/').nth(parts - 1) {
        Some((at, _)) => &path[at + 1..],
        None => path,
    }
}

impl State {
    /// List the worktrees of the repository again; none where git cannot.
    pub(super) fn list_worktrees(&mut self) {
        self.worktrees = worktree::entries(&self.snapshot.workdir).unwrap_or_default();
    }

    /// Each worktree as the bar's menu lists it, see [`label`], and whether
    /// the window is on it.
    pub(crate) fn worktrees(&self) -> impl Iterator<Item = (String, bool)> + '_ {
        let entries = self.worktrees.iter().enumerate();
        entries.map(|(index, entry)| (label(&self.worktrees, index), entry.current))
    }

    /// Whether the repository has another worktree to go to.
    pub(crate) fn has_worktrees(&self) -> bool {
        self.worktrees.len() > 1
    }

    /// Whether the bar's menu opens: not while the panes start nothing.
    pub(crate) fn offers_worktrees(&self) -> bool {
        !self.held()
    }

    /// The bar asks for the menu of the worktrees, listed anew. False when
    /// it opens none.
    pub(crate) fn worktree_menu(&mut self) -> bool {
        if !self.offers_worktrees() {
            return false;
        }
        self.list_worktrees();
        let opens = self.has_worktrees();
        self.menu_reads = opens.then_some(self.reads());
        opens
    }

    /// The worktree at `index` of the bar's menu was picked: whether the
    /// window went to it. It does not once it read the repository since the
    /// menu opened, which may have listed another there.
    pub(crate) fn worktree_picked(&mut self, index: usize) -> bool {
        if self.menu_reads.take() != Some(self.reads()) {
            self.say(Level::Warn, "The repository changed: open the menu again");
            return false;
        }
        let picked = self.worktrees.get(index).filter(|entry| !entry.current);
        let picked = picked.map(|entry| (label(&self.worktrees, index), entry.path.clone()));
        picked.is_some_and(|(name, path)| self.switch_to(&name, &path))
    }

    /// Go to the worktree `name` at `path`, or say why it cannot be opened,
    /// the window staying where it is; whether it went.
    fn switch_to(&mut self, name: &str, path: &Path) -> bool {
        // A command runs in the directory of the process.
        if self.held() {
            return false;
        }
        // Git would act on the worktree left, over the files of this one.
        if let Some(variable) = self.held_on {
            let why = format!("{variable} holds git on this worktree: start a window in {name}");
            self.say(Level::Warn, &why);
            return false;
        }
        // The directory goes last: until the other worktree opened, every
        // command still acts on the one shown.
        let opened = session::open_at(path).and_then(|opened| {
            std::env::set_current_dir(path)?;
            Ok(opened)
        });
        match opened {
            Ok(opened) => {
                self.reopen(opened);
                true
            }
            Err(error) => {
                let text = error.to_string();
                self.say(Level::Error, text.lines().next().unwrap_or_default());
                self.open_form(Form::notice(&format!("Worktree {name}"), &text));
                false
            }
        }
    }
}

#[cfg(test)]
#[path = "worktrees_test.rs"]
mod tests;
