//! What an author changed between two versions of a branch, without what the
//! rebase between them brought in (Spec 016).

use std::collections::BTreeMap;
use std::ops::Range;
use std::path::Path;
use std::time::Instant;

use anyhow::{Context, Result, bail};
use git2::build::TreeUpdateBuilder;
use git2::{FileMode, ObjectType, Oid, Repository};

use crate::core::trace_log;
use crate::git;

/// One version of a branch: the commits `base..tip`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Version {
    pub base: Oid,
    pub tip: Oid,
}

/// The two trees whose diff is the author's own change from one version to
/// the next.
#[derive(Debug, PartialEq, Eq)]
pub struct Interdiff {
    /// `old` as it reads on the base of `new`.
    pub carried: Oid,
    pub new: Oid,
    /// The files where carrying it over conflicts, so that their diff also
    /// holds how the author resolved that.
    pub conflicts: Vec<String>,
}

impl Interdiff {
    /// What to warn of the conflicts in the files under `paths`, or in any
    /// without paths: their diff holds how they were resolved too.
    pub fn conflict_warning(&self, paths: &[String]) -> Option<String> {
        // The root is `.`, which no path starts with.
        let among = |f: &String, path: &str| f == "." || Path::new(path).starts_with(f);
        let asked = |path: &&String| paths.is_empty() || paths.iter().any(|f| among(f, path));
        let conflicts: Vec<&str> = self
            .conflicts
            .iter()
            .filter(asked)
            .map(String::as_str)
            .collect();
        (!conflicts.is_empty()).then(|| {
            format!(
                "The rebase conflicted, so the diff also shows how that was resolved in: `{}`",
                conflicts.join("`, `")
            )
        })
    }
}

pub fn between(repo: &Repository, old: Version, new: Version) -> Result<Interdiff> {
    let new_tree = repo.find_commit(new.tip)?.tree_id();
    let mut interdiff = Interdiff {
        carried: repo.find_commit(old.tip)?.tree_id(),
        new: new_tree,
        conflicts: vec![],
    };
    if repo.find_commit(old.base)?.tree_id() == repo.find_commit(new.base)?.tree_id() {
        return Ok(interdiff);
    }
    let (onto, rest) = replay(repo, old, new.base)?;
    let Some(rest) = rest else {
        interdiff.carried = repo.find_commit(onto)?.tree_id();
        return Ok(interdiff);
    };
    let merge = merge_tree(repo.workdir().unwrap_or(repo.path()), rest, onto)?;
    interdiff.carried = if merge.conflicts.is_empty() {
        merge.tree
    } else {
        settle(repo, &merge, new_tree)?
    };
    interdiff.conflicts = merge.conflicts.into_keys().collect();
    Ok(interdiff)
}

/// Replay `old` commit by commit onto `onto`, as a rebase does, up to the first
/// commit that conflicts: the commit holding what replayed, and what is left
/// to merge onto it as one. Upstream may have the first commits of a stack
/// already: merged as one, they conflict with it, or it keeps what a later
/// commit took back.
fn replay(repo: &Repository, old: Version, onto: Oid) -> Result<(Oid, Option<Version>)> {
    let mut commits = vec![];
    let mut tip = old.tip;
    while tip != old.base {
        let commit = repo.find_commit(tip)?;
        if commit.parent_count() != 1 {
            return Ok((onto, Some(old)));
        }
        let base = commit.parent_id(0)?;
        commits.push(Version { base, tip });
        tip = base;
    }
    // One commit replays as it merges.
    if commits.len() < 2 {
        return Ok((onto, Some(old)));
    }
    let dir = repo.workdir().unwrap_or(repo.path());
    let mut onto = repo.find_commit(onto)?;
    for commit in commits.into_iter().rev() {
        let merge = merge_tree(dir, commit, onto.id())?;
        if !merge.conflicts.is_empty() {
            let base = commit.base;
            return Ok((onto.id(), Some(Version { base, ..old })));
        }
        // Git before 2.45 merges commits only, not trees.
        let author = onto.author().to_owned();
        let tree = repo.find_tree(merge.tree)?;
        let replayed = repo.commit(None, &author, &author, "", &tree, &[])?;
        onto = repo.find_commit(replayed)?;
    }
    Ok((onto.id(), None))
}

/// A conflicted path's blob and mode on each side: base, ours, theirs.
type Stages = [Option<(Oid, u32)>; 3];

struct Merge {
    tree: Oid,
    conflicts: BTreeMap<String, Stages>,
}

/// Merge `old` onto `onto` as a rebase would, in the object database only.
fn merge_tree(dir: &Path, old: Version, onto: Oid) -> Result<Merge> {
    let base = format!("--merge-base={}", old.base);
    let (onto, tip) = (onto.to_string(), old.tip.to_string());
    let args = [
        "merge-tree",
        "--write-tree",
        "-z",
        "--no-messages",
        &base,
        &onto,
        &tip,
    ];
    let start = Instant::now();
    let output = git::captured_command(dir, &args).output()?;
    // 1 is a merge with conflicts, whose tree is written all the same.
    let ok = matches!(output.status.code(), Some(0 | 1));
    trace_log::log_command(
        "git",
        &args.join(" "),
        start.elapsed().as_millis(),
        ok,
        &String::from_utf8_lossy(&output.stderr),
    );
    if !ok {
        bail!("git merge-tree failed");
    }
    parse_merge(&git::raw_text::decode(&output.stdout))
}

/// Read `merge-tree -z` output: the tree, then `<mode> <oid> <stage>\t<path>`
/// for each side of each conflicted path.
fn parse_merge(output: &str) -> Result<Merge> {
    let mut fields = output.split('\0');
    let tree = Oid::from_str(fields.next().unwrap_or_default())?;
    let mut conflicts: BTreeMap<String, Stages> = BTreeMap::new();
    for field in fields.take_while(|f| !f.is_empty()) {
        let (info, path) = field.split_once('\t').context("no path in merge-tree")?;
        let mut info = info.split(' ');
        let (Some(mode), Some(oid), Some(stage)) = (info.next(), info.next(), info.next()) else {
            bail!("unreadable merge-tree entry");
        };
        let side = Some((Oid::from_str(oid)?, u32::from_str_radix(mode, 8)?));
        *conflicts
            .entry(path.to_string())
            .or_default()
            .get_mut(stage.parse::<usize>()?.wrapping_sub(1))
            .context("unknown merge stage")? = side;
    }
    Ok(Merge { tree, conflicts })
}

/// The merged tree with each conflicted file read as both sides' changes,
/// instead of between conflict markers.
fn settle(repo: &Repository, merge: &Merge, new_tree: Oid) -> Result<Oid> {
    let new_tree = repo.find_tree(new_tree)?;
    let mut update = TreeUpdateBuilder::new();
    for (path, stages) in &merge.conflicts {
        let bytes = git::raw_text::encode(path);
        let result = new_tree
            .get_path(Path::new(path))
            .ok()
            .filter(|e| e.kind() == Some(ObjectType::Blob));
        let result = match &result {
            Some(entry) => Some(repo.find_blob(entry.id())?),
            None => None,
        };
        let result = result.as_ref().map(|b| b.content());
        let [_, ours, theirs] = stages;
        let Some((oid, _)) = theirs.or(*ours) else {
            continue;
        };
        let mode = file_mode(settled_mode(stages));
        let deleted = matches!(stages, [Some(_), _, None]);
        let settled = settle_file(repo, stages, result.unwrap_or_default())?;
        match settled {
            Some(text) if result.is_none() && (text.is_empty() || deleted) => {
                update.remove(bytes)?;
            }
            Some(text) => {
                update.upsert(bytes, repo.blob(&text)?, mode)?;
            }
            None if deleted => {
                update.remove(bytes)?;
            }
            None => {
                update.upsert(bytes, oid, mode)?;
            }
        }
    }
    Ok(update.create_updated(repo, &repo.find_tree(merge.tree)?)?)
}

/// The mode of the side that changed it, the pushed one's unless both are files.
fn settled_mode(stages: &Stages) -> u32 {
    let is_file = |mode| matches!(mode, 0o100644 | 0o100755);
    match stages.map(|side| side.map(|(_, mode)| mode)) {
        [Some(base), Some(ours), Some(theirs)]
            if theirs == base && is_file(ours) && is_file(theirs) =>
        {
            ours
        }
        [_, ours, theirs] => theirs.or(ours).unwrap_or(0o100644),
    }
}

fn file_mode(mode: u32) -> FileMode {
    match mode {
        0o100755 => FileMode::BlobExecutable,
        0o120000 => FileMode::Link,
        0o160000 => FileMode::Commit,
        _ => FileMode::Blob,
    }
}

/// `None` for what has no lines to settle: a binary file, a link, a submodule.
fn settle_file(repo: &Repository, stages: &Stages, result: &[u8]) -> Result<Option<Vec<u8>>> {
    let mut blobs = vec![];
    for side in stages {
        blobs.push(match side {
            Some((_, 0o120000 | 0o160000)) => return Ok(None),
            Some((oid, _)) => Some(repo.find_blob(*oid)?),
            None => None,
        });
    }
    if blobs.iter().flatten().any(|b| b.is_binary()) || result.contains(&0) {
        return Ok(None);
    }
    let [base, ours, theirs] =
        [0, 1, 2].map(|i| blobs[i].as_ref().map_or(&[][..], |b| b.content()));
    Ok(Some(settle_text(base, ours, theirs, result)))
}

/// A line one side added, and where the new version has it.
#[derive(Clone, Copy)]
struct Added<'a> {
    line: &'a [u8],
    at: Option<usize>,
}

/// One side of a merge, as its changes to the base.
struct Side<'a> {
    kept: Vec<bool>,
    /// What it added ahead of each base line, and after the last.
    added: Vec<Vec<Added<'a>>>,
}

impl<'a> Side<'a> {
    fn new(base: &[u8], text: &'a [u8], result: &[u8]) -> Self {
        let len = lines(base).len();
        let mut side = Side {
            kept: vec![true; len],
            added: vec![vec![]; len + 1],
        };
        let placed = places(text, result);
        for change in changes(base, text) {
            side.kept[change.old.clone()].fill(false);
            side.added[change.old.start].extend_from_slice(&placed[change.new]);
        }
        side
    }
}

/// `base` with the lines either side removed left out and those either side
/// added put in, in the order `result` has them.
fn settle_text(base: &[u8], ours: &[u8], theirs: &[u8], result: &[u8]) -> Vec<u8> {
    let sides = [ours, theirs].map(|text| Side::new(base, text, result));
    let (base, result) = (lines(base), lines(result));
    let mut out: Vec<&[u8]> = vec![];
    let mut start = 0;
    for end in 0..=base.len() {
        if end < base.len() && sides.iter().any(|side| !side.kept[end]) {
            continue;
        }
        let [ours, theirs] = [0, 1].map(|i| sides[i].added[start..=end].concat());
        match both_whole(&ours, &theirs, &result) {
            Some(both) => out.extend(both),
            None => weave(&ours, &theirs, &mut out),
        }
        out.extend(base.get(end));
        start = end + 1;
    }
    // A last line without a newline may no longer be the last.
    let last = out.len().saturating_sub(1);
    let mut text = vec![];
    for (i, line) in out.into_iter().enumerate() {
        text.extend_from_slice(line);
        if i < last && !line.ends_with(b"\n") {
            text.push(b'\n');
        }
    }
    text
}

/// What both sides added, one after the other, when the new version has it so.
fn both_whole<'a>(
    ours: &[Added<'a>],
    theirs: &[Added<'a>],
    result: &[&[u8]],
) -> Option<Vec<&'a [u8]>> {
    let [ours, theirs] = [ours, theirs].map(|side| side.iter().map(|a| a.line).collect::<Vec<_>>());
    if ours.is_empty() || theirs.is_empty() || ours == theirs {
        return None;
    }
    [[&ours[..], &theirs].concat(), [&theirs[..], &ours].concat()]
        .into_iter()
        .find(|both| result.windows(both.len()).any(|run| run == both))
}

/// Merge two runs of added lines in the order the new version has them. A line
/// it lacks stays behind the one before it. A line next in both is taken once,
/// even if the new version has it twice: the second then shows, while one too
/// many here could hide a line the author added.
fn weave<'a>(ours: &[Added<'a>], theirs: &[Added<'a>], out: &mut Vec<&'a [u8]>) {
    let (mut i, mut j) = (0, 0);
    let (mut ours_at, mut theirs_at) = (0, 0);
    while let (Some(a), Some(b)) = (ours.get(i), theirs.get(j)) {
        ours_at = a.at.unwrap_or(ours_at);
        theirs_at = b.at.unwrap_or(theirs_at);
        if a.line == b.line {
            i += 1;
            j += 1;
            out.push(a.line);
        } else if ours_at <= theirs_at {
            i += 1;
            out.push(a.line);
        } else {
            j += 1;
            out.push(b.line);
        }
    }
    out.extend(ours[i..].iter().map(|a| a.line));
    out.extend(theirs[j..].iter().map(|b| b.line));
}

/// The lines of `text`, each with its place in `result`.
fn places<'a>(text: &'a [u8], result: &[u8]) -> Vec<Added<'a>> {
    let lines = lines(text);
    let mut at = vec![None; lines.len()];
    let (mut i, mut j) = (0, 0);
    for change in changes(text, result) {
        for (k, at) in at[i..change.old.start].iter_mut().enumerate() {
            *at = Some(j + k);
        }
        (i, j) = (change.old.end, change.new.end);
    }
    for (k, at) in at[i..].iter_mut().enumerate() {
        *at = Some(j + k);
    }
    lines
        .into_iter()
        .zip(at)
        .map(|(line, at)| Added { line, at })
        .collect()
}

fn lines(text: &[u8]) -> Vec<&[u8]> {
    text.split_inclusive(|b| *b == b'\n').collect()
}

struct Change {
    old: Range<usize>,
    new: Range<usize>,
}

fn changes(old: &[u8], new: &[u8]) -> Vec<Change> {
    let mut options = git2::DiffOptions::new();
    options.context_lines(0).interhunk_lines(0).force_text(true);
    let Ok(patch) = git2::Patch::from_buffers(old, None, new, None, Some(&mut options)) else {
        return vec![];
    };
    // An empty range starts at the line before it.
    let range = |start: u32, len: u32| {
        let start = (start + u32::from(len == 0)).saturating_sub(1) as usize;
        start..start + len as usize
    };
    (0..patch.num_hunks())
        .filter_map(|i| patch.hunk(i).ok())
        .map(|(hunk, _)| Change {
            old: range(hunk.old_start(), hunk.old_lines()),
            new: range(hunk.new_start(), hunk.new_lines()),
        })
        .collect()
}

#[cfg(test)]
#[path = "interdiff_test.rs"]
mod tests;
