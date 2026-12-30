//! A row beside what is pushed of it (Spec 016): which rows have a pushed
//! version, and what they hold that it does not.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::mpsc::channel;

use anyhow::Result;
use git2::{Oid, Repository};

use crate::core::graph;
use crate::core::interdiff::{self, Interdiff, Version};
use crate::core::pushed;
use crate::core::ui;
use crate::git;
use crate::session::snapshot::{NEW_BRANCH_NAME, Snapshot};
use crate::session::tree::{PENDING_COMMIT_OID, Row, RowKind, branch_key};

/// Which diff a session shows of its rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum DiffView {
    #[default]
    Full,
    /// What a row with a [`Target`] holds that what is pushed of it does not;
    /// any other row keeps its full diff.
    Remote,
}

impl DiffView {
    pub(crate) fn flipped(self) -> Self {
        match self {
            DiffView::Full => DiffView::Remote,
            DiffView::Remote => DiffView::Full,
        }
    }
}

/// What is compared with what is pushed of it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Target {
    /// The commits a woven branch owns.
    Branch(String),
    /// One commit of the branch named, alone.
    Commit(String, Oid),
}

impl Target {
    /// What `row` is compared as: a branch, a commit of one or a file of such
    /// a commit. No other row has a pushed version.
    pub(crate) fn of(snapshot: &Snapshot, row: &Row) -> Option<Target> {
        let commit = |oid: Oid| {
            let branch = graph::branch_of(&snapshot.info, oid)?;
            Some(Target::Commit(branch, oid))
        };
        match &row.kind {
            RowKind::BranchName { name, .. } if row.key != branch_key(NEW_BRANCH_NAME) => {
                Some(Target::Branch(name.clone()))
            }
            RowKind::Commit { oid, .. } | RowKind::CommitFile { oid, .. }
                if *oid != PENDING_COMMIT_OID =>
            {
                commit(*oid)
            }
            _ => None,
        }
    }
}

/// The comparisons of a session, each made once: the two versions alone decide
/// what comes out.
#[derive(Default)]
pub(crate) struct Comparisons {
    done: HashMap<(Version, Version), Interdiff>,
}

impl Comparisons {
    /// What `row` holds that what is pushed of `target` does not, as a diff
    /// under a warning of what conflicted; or why nothing compares.
    pub(crate) fn text(&mut self, snapshot: &Snapshot, row: &Row, target: &Target) -> String {
        let plain = |text: &str| text.replace('`', "");
        let trees = match self.trees(snapshot, target) {
            Ok(trees) => trees,
            // The first line: the rest hints at commands, in the CLI's words.
            Err(e) => return plain(e.to_string().lines().next().unwrap_or_default()),
        };
        let path = match &row.kind {
            RowKind::CommitFile { path, .. } => Some(path),
            _ => None,
        };
        let paths: Vec<String> = path.into_iter().cloned().collect();
        let warning = trees.conflict_warning(&paths);
        let mut out = warning.map_or(String::new(), |warning| plain(&warning) + "\n\n");
        let workdir = &snapshot.workdir;
        let (from, to) = (trees.carried.to_string(), trees.new.to_string());
        let diff = match path {
            Some(path) => git::diff_range_file(workdir, &from, &to, path),
            None => git::diff_range(workdir, &from, &to),
        };
        out.push_str(&match diff {
            Ok(text) if text.trim().is_empty() => "no changes since it was pushed".to_string(),
            Ok(text) => text,
            Err(e) => format!("error: {}", e),
        });
        out
    }

    /// `loom diff --remote` of `target`, up to the two trees it diffs, from
    /// what is here alone.
    fn trees(&mut self, snapshot: &Snapshot, target: &Target) -> Result<&Interdiff> {
        let repo = Repository::open(&snapshot.workdir)?;
        let (branch, commit) = match target {
            Target::Branch(name) => (name, None),
            Target::Commit(branch, oid) => (branch, Some(*oid)),
        };
        // A sink nobody reads: `msg` would print onto what this thread draws.
        ui::install(channel().0, |_| "");
        let versions = pushed::versions(&repo, &snapshot.info, branch, commit, false);
        ui::uninstall();
        let versions = versions?;
        Ok(match self.done.entry(versions) {
            Entry::Occupied(done) => done.into_mut(),
            Entry::Vacant(new) => new.insert(interdiff::between(&repo, versions.0, versions.1)?),
        })
    }
}

#[cfg(test)]
#[path = "compare_test.rs"]
mod tests;
