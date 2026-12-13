use std::path::{Path, PathBuf};

use super::{WorktreeCheckout, parse_worktree_list};
use crate::core::test_helpers::{BREAK_FIRST, TestRepo, mentions_path};
use crate::core::weave;
use crate::core::weave::Weave;
use crate::git::{self, RebaseOutcome};

/// The check as `weave::run_rebase` makes it, with the git dir git reports.
fn ensure_not_checked_out_elsewhere(workdir: &Path, branches: &[String]) -> anyhow::Result<()> {
    let git_dir = git::absolute_git_dir(workdir).unwrap();
    git::ensure_not_checked_out_elsewhere(workdir, &git_dir, branches)
}

#[test]
fn name_of_strips_main_dir_prefix() {
    assert_eq!(super::name_of("work-foo", "work"), "foo");
    assert_eq!(super::name_of("work-foo-bar", "work"), "foo-bar");
    assert_eq!(super::name_of("other", "work"), "other");
    assert_eq!(super::name_of("work-", "work"), "work-");
}

#[test]
fn parse_worktree_list_filters_special_worktrees() {
    let porcelain = "\
worktree /repo
HEAD 1111111111111111111111111111111111111111
branch refs/heads/main

worktree /repo-wt
HEAD 2222222222222222222222222222222222222222
branch refs/heads/feature

worktree /repo-detached
HEAD 3333333333333333333333333333333333333333
detached

worktree /repo-bare
bare

worktree /repo-gone
HEAD 4444444444444444444444444444444444444444
branch refs/heads/gone
prunable gitdir file points to non-existent location
";
    let list = parse_worktree_list(porcelain);
    assert_eq!(
        list,
        vec![
            WorktreeCheckout {
                path: PathBuf::from("/repo"),
                branch: "main".to_string(),
                updated_by_rebase: false,
            },
            WorktreeCheckout {
                path: PathBuf::from("/repo-wt"),
                branch: "feature".to_string(),
                updated_by_rebase: false,
            },
        ]
    );
}

#[test]
fn current_worktree_is_exempt() {
    let t = TestRepo::new_with_remote();
    t.commit("C1", "c1.txt");
    // The integration branch is checked out right here, and the rebase moves
    // its ref, index and files together — that must not be refused.
    ensure_not_checked_out_elsewhere(&t.workdir(), &["integration".to_string()]).unwrap();
}

/// Weave setup: `feature` (a1.txt) woven into `integration`, plus a `newbase`
/// branch to rebase onto so the rewrite produces different OIDs.
fn setup_weave_repo() -> (TestRepo, String) {
    let t = TestRepo::new_with_remote();
    let base = t.find_remote_branch_target("origin/main").to_string();
    t.create_branch_at("feature", &base);
    t.switch_branch("feature");
    t.commit("A1", "a1.txt");
    t.switch_branch("integration");
    t.commit("Int", "int.txt");
    t.merge_no_ff("feature");

    t.create_branch_at("newbase", &base);
    t.switch_branch("newbase");
    t.commit("N1", "u1.txt");
    let newbase = t.head_oid().to_string();
    t.switch_branch("integration");
    (t, newbase)
}

fn add_worktree(t: &TestRepo, name: &str, opts: &[&str], committish: &str) -> PathBuf {
    let path = t.workdir().parent().unwrap().join(name);
    let mut argv = vec!["worktree", "add"];
    argv.extend_from_slice(opts);
    argv.push(path.to_str().unwrap());
    argv.push(committish);
    git::run_git(&t.workdir(), &argv).unwrap();
    path
}

fn weave_rebase(t: &TestRepo, newbase: &str) -> anyhow::Result<RebaseOutcome> {
    let graph = Weave::from_repo(&t.repo).unwrap();
    let todo = graph.to_todo();
    weave::run_rebase(&t.workdir(), Some(newbase), &todo)
}

fn wt_status(wt: &Path) -> String {
    git::run_git_stdout(wt, &["status", "--porcelain"]).unwrap()
}

#[test]
fn feature_branch_checked_out_elsewhere_refuses_the_rewrite() {
    let (t, newbase) = setup_weave_repo();
    let wt = add_worktree(&t, "wt", &[], "feature");
    let old_feature = t.get_branch_target("feature");
    let old_head = t.head_oid();

    let err = weave_rebase(&t, &newbase).unwrap_err().to_string();
    assert!(err.contains("feature"), "{err}");
    assert!(mentions_path(&err, &wt), "{err}");

    // Nothing was rewritten, and the worktree is untouched.
    assert_eq!(t.get_branch_target("feature"), old_feature);
    assert_eq!(t.head_oid(), old_head);
    assert!(wt_status(&wt).trim().is_empty());
}

#[test]
fn integration_branch_checked_out_twice_refuses_the_rewrite() {
    let (t, newbase) = setup_weave_repo();
    // `--force` is the only way to check the same branch out twice, and it is
    // exactly what leaves the second worktree behind when the rebase moves the
    // branch: HEAD's own branch never appears in an `update-ref` line.
    let wt = add_worktree(&t, "wt", &["--force"], "integration");
    let old_head = t.head_oid();

    let err = weave_rebase(&t, &newbase).unwrap_err().to_string();
    assert!(err.contains("integration"), "{err}");
    assert!(mentions_path(&err, &wt), "{err}");
    assert_eq!(t.head_oid(), old_head);
}

#[test]
fn detached_worktree_is_unaffected() {
    let (t, newbase) = setup_weave_repo();
    let wt = add_worktree(&t, "wt", &["--detach"], "feature");
    let old_feature = t.get_branch_target("feature");

    // A detached worktree holds no branch, so the rewrite goes ahead.
    let outcome = weave_rebase(&t, &newbase).unwrap();
    assert!(matches!(outcome, RebaseOutcome::Completed));
    assert_ne!(t.get_branch_target("feature"), old_feature);
    assert!(wt.exists());
}

#[test]
fn worktree_with_a_gone_directory_is_ignored() {
    let (t, newbase) = setup_weave_repo();
    let wt = add_worktree(&t, "wt", &[], "feature");
    // Removing the directory without pruning leaves a stale registration; it
    // must not block the rewrite.
    std::fs::remove_dir_all(&wt).unwrap();

    let outcome = weave_rebase(&t, &newbase).unwrap();
    assert!(matches!(outcome, RebaseOutcome::Completed));
}

/// A superproject with a real submodule at `sub`, whose git dir has been moved
/// under `.git/modules/sub` the way `git submodule add` leaves it.
fn setup_submodule_repo() -> (TestRepo, PathBuf) {
    let t = TestRepo::new();
    t.add_submodule("sub");
    git::run_git(&t.workdir(), &["submodule", "absorbgitdirs", "sub"]).unwrap();
    let sub = t.workdir().join("sub");
    git::run_git(&sub, &["checkout", "-q", "-b", "integration"]).unwrap();
    (t, sub)
}

#[test]
fn submodule_own_worktree_is_exempt() {
    // git lists a submodule's worktree at its git dir (`.git/modules/<path>`),
    // not at the directory it is checked out in, so the exemption for the
    // current worktree must not compare paths alone.
    let (_t, sub) = setup_submodule_repo();

    ensure_not_checked_out_elsewhere(&sub, &["integration".to_string()]).unwrap();
}

/// Add a linked worktree of the submodule, on a branch of its own.
///
/// It goes inside the superproject checkout: `TestRepo::new()` is the temp dir
/// itself, so a sibling path would leak outside it and break re-runs.
fn add_submodule_worktree(t: &TestRepo, sub: &Path) -> PathBuf {
    let wt = t.workdir().join("subwt");
    git::run_git(
        sub,
        &["worktree", "add", "-q", "-b", "other", wt.to_str().unwrap()],
    )
    .unwrap();
    wt
}

#[test]
fn a_submodules_linked_worktree_still_blocks_the_rewrite() {
    // The exemption above must not stretch to every worktree of the submodule.
    let (t, sub) = setup_submodule_repo();
    let wt = add_submodule_worktree(&t, &sub);

    let err = ensure_not_checked_out_elsewhere(&sub, &["other".to_string()])
        .unwrap_err()
        .to_string();
    assert!(err.contains("other"), "{err}");
    assert!(mentions_path(&err, &wt), "{err}");
}

#[test]
fn a_submodules_linked_worktree_does_not_exempt_the_submodule_itself() {
    // What the exemption rests on: from a linked worktree the git dir is
    // `<common>/worktrees/<name>` and matches no listed path, so the
    // submodule's own checkout stays blocked. The common dir would exempt it.
    let (t, sub) = setup_submodule_repo();
    let wt = add_submodule_worktree(&t, &sub);

    let err = ensure_not_checked_out_elsewhere(&wt, &["integration".to_string()])
        .unwrap_err()
        .to_string();
    assert!(err.contains("integration"), "{err}");
}

/// A `git init --separate-git-dir` checkout: the work tree under `parent`,
/// with its git dir at `git_dir`, whose parent directory must already exist.
fn init_separate_git_dir(parent: &Path, git_dir: &Path) -> PathBuf {
    let work = parent.join("work");
    git::run_git(
        parent,
        &[
            "init",
            "-q",
            "-b",
            "integration",
            "--separate-git-dir",
            git_dir.to_str().unwrap(),
            work.to_str().unwrap(),
        ],
    )
    .unwrap();
    work
}

#[test]
fn separate_git_dir_worktree_is_exempt() {
    // Same listing quirk as a submodule, and here `core.worktree` is not set.
    let tmp = tempfile::tempdir().unwrap();
    let work = init_separate_git_dir(tmp.path(), &tmp.path().join("gitdir"));

    ensure_not_checked_out_elsewhere(&work, &["integration".to_string()]).unwrap();
}

#[test]
fn separate_git_dir_named_dot_git_is_exempt() {
    // git strips the trailing `/.git`, so this one is listed at `elsewhere` —
    // neither the checkout nor the git dir.
    let tmp = tempfile::tempdir().unwrap();
    let elsewhere = tmp.path().join("elsewhere");
    std::fs::create_dir(&elsewhere).unwrap();
    let work = init_separate_git_dir(tmp.path(), &elsewhere.join(".git"));

    ensure_not_checked_out_elsewhere(&work, &["integration".to_string()]).unwrap();
}

/// `branch` is listed once, at `wt`, and a rewrite moving it is refused with
/// the advice that frees it.
fn assert_checked_out_at(t: &TestRepo, newbase: &str, branch: &str, wt: &Path) {
    let checkouts = super::worktree_checkouts(&t.workdir()).unwrap();
    let listed: Vec<_> = checkouts.iter().filter(|c| c.branch == branch).collect();
    assert_eq!(listed.len(), 1, "{checkouts:?}");
    assert_eq!(
        listed[0].path.canonicalize().unwrap(),
        wt.canonicalize().unwrap()
    );
    assert!(!listed[0].updated_by_rebase);

    let old_tip = t.get_branch_target(branch);
    let err = weave_rebase(t, newbase).unwrap_err().to_string();
    assert!(
        err.contains(&format!("Cannot rewrite branch `{branch}`")),
        "{err}"
    );
    assert!(mentions_path(&err, wt), "{err}");
    assert!(
        err.contains(
            "End any rebase or bisect there (`loom continue`, `loom abort`, `git bisect \
             reset`) and check out another branch there (or remove the worktree), then retry"
        ),
        "{err}"
    );
    assert_eq!(t.get_branch_target(branch), old_tip);
}

/// `feature`, woven into `integration`, gets a `top` branch at `wt`, whose
/// rebase is paused with `feature` in its `update-refs`.
fn rebase_updating_feature(t: &TestRepo) -> PathBuf {
    let wt = add_worktree(t, "wt", &["-b", "top"], "feature");
    std::fs::write(wt.join("t1.txt"), "T1").unwrap();
    git::run_git(&wt, &["add", "t1.txt"]).unwrap();
    git::run_git(&wt, &["commit", "-q", "-m", "T1"]).unwrap();
    let rebase = ["-c", BREAK_FIRST, "rebase", "-i", "--update-refs", "HEAD~2"];
    git::run_git(&wt, &rebase).unwrap();
    wt
}

/// Every loom rebase passes `--update-refs`, so a worktree paused in a loom
/// operation holds each branch woven into its integration branch this way.
#[test]
fn a_branch_a_rebase_elsewhere_updates_counts_as_checked_out() {
    let (t, newbase) = setup_weave_repo();
    let wt = rebase_updating_feature(&t);

    let checkouts = super::worktree_checkouts(&t.workdir()).unwrap();
    let listed: Vec<_> = checkouts.iter().filter(|c| c.branch == "feature").collect();
    assert_eq!(listed.len(), 1, "{checkouts:?}");
    assert!(listed[0].updated_by_rebase);

    let old_tip = t.get_branch_target("feature");
    let err = weave_rebase(&t, &newbase).unwrap_err().to_string();
    assert!(
        err.contains("Cannot rewrite branch `feature` — a rebase at `"),
        "{err}"
    );
    assert!(mentions_path(&err, &wt), "{err}");
    assert!(
        err.ends_with(
            "That rebase could no longer write it. Finish it there with `loom continue` or \
             `loom abort`, then retry"
        ),
        "{err}"
    );
    assert_eq!(t.get_branch_target("feature"), old_tip);
}

#[test]
fn branches_held_in_different_ways_are_listed_together() {
    let (t, _newbase) = setup_weave_repo();
    let wt = rebase_updating_feature(&t);
    let other = add_worktree(&t, "other", &[], "newbase");

    let branches = ["feature".to_string(), "newbase".to_string()];
    let err = ensure_not_checked_out_elsewhere(&t.workdir(), &branches)
        .unwrap_err()
        .to_string();

    // git lists linked worktrees in directory order, which varies.
    let line = |branch: &str| {
        let prefix = format!("  `{branch}` at `");
        err.lines()
            .find(|l| l.starts_with(&prefix))
            .unwrap_or_else(|| panic!("{err}"))
    };
    assert!(mentions_path(line("feature"), &wt), "{err}");
    assert!(
        line("feature").ends_with("` (a rebase there updates it)"),
        "{err}"
    );
    assert!(mentions_path(line("newbase"), &other), "{err}");
    assert!(line("newbase").ends_with('`'), "{err}");
}

/// A rebase detaches HEAD in its worktree, yet git counts the branch it
/// started from as checked out there, and finishing it writes that branch.
#[test]
fn a_branch_rebasing_elsewhere_counts_as_checked_out() {
    let (t, newbase) = setup_weave_repo();
    let wt = add_worktree(&t, "wt", &[], "feature");
    git::run_git(&wt, &["-c", BREAK_FIRST, "rebase", "-i", "HEAD~1"]).unwrap();
    git::run_git(&wt, &["symbolic-ref", "-q", "HEAD"]).unwrap_err();

    assert_checked_out_at(&t, &newbase, "feature", &wt);
}

/// A bisect keeps HEAD on its branch until it checks out a commit, and then
/// still counts that branch as checked out: either way it is listed once.
#[test]
fn a_branch_bisecting_elsewhere_counts_as_checked_out() {
    let (t, newbase) = setup_weave_repo();
    let wt = add_worktree(&t, "wt", &[], "feature");
    git::run_git(&wt, &["bisect", "start"]).unwrap();
    assert_checked_out_at(&t, &newbase, "feature", &wt);

    git::run_git(&wt, &["switch", "-q", "--detach", "HEAD~1"]).unwrap();
    git::run_git(&wt, &["symbolic-ref", "-q", "HEAD"]).unwrap_err();
    assert_checked_out_at(&t, &newbase, "feature", &wt);
}
