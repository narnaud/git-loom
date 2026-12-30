use std::collections::HashSet;

use super::*;
use crate::core::test_helpers::{
    TestRepo, repo_with_a_branch_rewritten_since_its_push as pushed_then_rewritten,
};
use crate::session::snapshot::load_snapshot;
use crate::session::tree;

fn run(t: &TestRepo, args: &[&str]) {
    git::run_git(&t.workdir(), args).unwrap();
}

/// The snapshot of `t` and its rows, every commit open onto its files.
fn rows_of(t: &TestRepo) -> (Snapshot, Vec<Row>) {
    let snapshot = t.in_dir(|| load_snapshot(1)).unwrap();
    let rows = |open: &HashSet<String>| {
        let sections = snapshot.sections(None);
        tree::build_rows(&sections, &snapshot.ids, &snapshot.cwd_prefix, open)
    };
    let commits = rows(&HashSet::new()).into_iter().map(|row| row.key);
    let rows = rows(&commits.collect());
    (snapshot, rows)
}

fn row(rows: &[Row], is: impl Fn(&RowKind) -> bool) -> &Row {
    rows.iter().find(|row| is(&row.kind)).expect("the row")
}

fn branch_row(rows: &[Row]) -> &Row {
    row(rows, |kind| matches!(kind, RowKind::BranchName { .. }))
}

fn file_row<'a>(rows: &'a [Row], name: &str) -> &'a Row {
    row(
        rows,
        |kind| matches!(kind, RowKind::CommitFile { path, .. } if path == name),
    )
}

fn compared(comparisons: &mut Comparisons, snapshot: &Snapshot, row: &Row) -> String {
    let target = Target::of(snapshot, row).expect("a row with a pushed version");
    comparisons.text(snapshot, row, &target)
}

#[test]
fn only_a_branch_and_what_it_owns_has_a_pushed_version() {
    let t = pushed_then_rewritten();
    let (snapshot, rows) = rows_of(&t);
    let feature = "feature".to_string();
    let mine = t.repo.revparse_single("feature").unwrap().id();

    let targets: Vec<(String, Option<Target>)> = rows
        .iter()
        .filter(|row| row.focusable)
        .map(|row| {
            let what = match &row.kind {
                RowKind::LocalChanges { .. } => "local changes".to_string(),
                RowKind::BranchName { .. } => "branch".to_string(),
                RowKind::Commit { message, .. } => message.clone(),
                RowKind::CommitFile { path, .. } => path.clone(),
                RowKind::Upstream { .. } => "upstream".to_string(),
                _ => "other".to_string(),
            };
            (what, Target::of(&snapshot, row))
        })
        .collect();

    let commit = Some(Target::Commit(feature.clone(), mine));
    let expected = vec![
        ("local changes".to_string(), None),
        ("Loose".to_string(), None),
        ("loose.txt".to_string(), None),
        ("branch".to_string(), Some(Target::Branch(feature))),
        ("Mine".to_string(), commit.clone()),
        ("mine.txt".to_string(), commit.clone()),
        ("other.txt".to_string(), commit),
        ("upstream".to_string(), None),
    ];
    assert_eq!(targets, expected);
}

#[test]
fn a_branch_shows_what_changed_since_it_was_pushed_and_a_file_its_own_part() {
    let t = pushed_then_rewritten();
    let (snapshot, rows) = rows_of(&t);
    let mut comparisons = Comparisons::default();

    let branch = compared(&mut comparisons, &snapshot, branch_row(&rows));
    assert!(branch.starts_with("diff --git a/mine.txt"), "{branch}");
    assert!(branch.contains("-old\n+new"), "{branch}");
    assert!(!branch.contains("upstream.txt"), "{branch}");

    let mine = compared(&mut comparisons, &snapshot, file_row(&rows, "mine.txt"));
    assert!(mine.contains("-old\n+new"), "{mine}");
    let other = compared(&mut comparisons, &snapshot, file_row(&rows, "other.txt"));
    assert_eq!(other, "no changes since it was pushed");
}

#[test]
fn what_cannot_be_compared_says_why_in_one_line_without_backticks() {
    let t = pushed_then_rewritten();
    run(&t, &["update-ref", "-d", "refs/remotes/origin/feature"]);
    let (snapshot, rows) = rows_of(&t);
    let mut comparisons = Comparisons::default();

    let text = compared(&mut comparisons, &snapshot, branch_row(&rows));

    assert_eq!(text, "Nothing of feature is on origin");
}

#[test]
fn a_push_since_the_last_comparison_is_compared_with() {
    let t = pushed_then_rewritten();
    let (snapshot, rows) = rows_of(&t);
    let mut comparisons = Comparisons::default();
    let before = compared(&mut comparisons, &snapshot, branch_row(&rows));
    assert!(before.contains("-old\n+new"), "{before}");

    run(&t, &["push", "-f", "origin", "feature"]);

    let after = compared(&mut comparisons, &snapshot, branch_row(&rows));
    assert_eq!(after, "no changes since it was pushed");
}

/// Fetching would hold the screen for as long as the server takes.
#[test]
fn a_patch_set_that_is_not_here_is_not_fetched() {
    let t = pushed_then_rewritten();
    t.set_config("loom.remoteType", "gerrit");
    let key = crate::core::gerrit::key("feature");
    t.set_config(&key, &"1".repeat(40));
    let (snapshot, rows) = rows_of(&t);

    let text = compared(&mut Comparisons::default(), &snapshot, branch_row(&rows));

    let expected = "The patch set 1111111 is not here: run loom diff --remote, then reload";
    assert_eq!(text, expected);
}

#[test]
fn a_conflict_is_warned_of_on_the_branch_and_the_file_it_is_in_alone() {
    let t = pushed_then_rewritten();
    let upstream = t.repo.revparse_single("origin/main").unwrap().id();
    t.reset_hard(upstream);
    t.commit_multi(&[("mine.txt", "theirs\n")], "Takes mine.txt");
    run(&t, &["push", "origin", "HEAD:main"]);
    let message = format!("Mine\n\nChange-Id: I{}", "1".repeat(40));
    t.commit_multi(&[("mine.txt", "new\n"), ("other.txt", "same\n")], &message);
    run(&t, &["branch", "-f", "feature"]);
    let (snapshot, rows) = rows_of(&t);
    let mut comparisons = Comparisons::default();
    let mut text = |row| compared(&mut comparisons, &snapshot, row);

    let warning = "resolved in: mine.txt\n";
    assert!(text(branch_row(&rows)).contains(warning));
    assert!(text(file_row(&rows, "mine.txt")).contains(warning));
    let other = text(file_row(&rows, "other.txt"));
    assert_eq!(other, "no changes since it was pushed");
}
