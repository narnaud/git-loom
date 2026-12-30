use git2::Oid;

use super::versions;
use crate::core::interdiff::Version;
use crate::core::repo::gather_commit_graph;
use crate::core::test_helpers::TestRepo;
use crate::git;

fn commit_with_id(t: &TestRepo, message: &str, file: &str, digit: char) -> Oid {
    let id = digit.to_string().repeat(40);
    t.commit(&format!("{message}\n\nChange-Id: I{id}"), file)
}

fn run(t: &TestRepo, args: &[&str]) {
    git::run_git(&t.workdir(), args).unwrap();
}

/// Woven `feature` of two commits, pushed, then rewritten on a newer upstream.
struct Rewritten {
    t: TestRepo,
    old_base: Oid,
    old: [Oid; 2],
    new_base: Oid,
    new: [Oid; 2],
}

fn rewritten() -> Rewritten {
    let t = TestRepo::new_with_remote();
    t.set_config("loom.remoteType", "plain");
    let commits = || {
        let first = commit_with_id(&t, "First", "first.txt", '1');
        let second = commit_with_id(&t, "Second", "second.txt", '2');
        run(&t, &["branch", "-f", "feature"]);
        [first, second]
    };
    let old_base = t.head_oid();
    let old = commits();
    run(&t, &["push", "origin", "feature"]);
    t.reset_hard(old_base);
    let new_base = t.commit("Upstream", "upstream.txt");
    run(&t, &["push", "origin", "HEAD:main"]);
    let new = commits();
    Rewritten {
        t,
        old_base,
        old,
        new_base,
        new,
    }
}

fn found(t: &TestRepo, commit: Option<Oid>) -> anyhow::Result<(Version, Version)> {
    versions(
        &t.repo,
        &gather_commit_graph(&t.repo)?,
        "feature",
        commit,
        true,
    )
}

fn version(base: Oid, tip: Oid) -> Version {
    Version { base, tip }
}

#[test]
fn each_version_of_a_branch_starts_where_it_left_the_upstream() {
    let r = rewritten();
    let expected = (version(r.old_base, r.old[1]), version(r.new_base, r.new[1]));
    assert_eq!(found(&r.t, None).unwrap(), expected);
}

/// `lower` of one commit and `upper` of two on it, pushed, then rewritten on a
/// newer upstream, `lower` with or without a Change-Id.
fn stacked(lower_has_id: bool) -> ([Oid; 4], [Oid; 4], TestRepo) {
    let t = TestRepo::new_with_remote();
    t.set_config("loom.remoteType", "plain");
    let commits = |base: Oid| {
        let lower = match lower_has_id {
            true => commit_with_id(&t, "Lower", "lower.txt", '1'),
            false => t.commit("Lower", "lower.txt"),
        };
        run(&t, &["branch", "-f", "lower"]);
        let first = commit_with_id(&t, "First", "first.txt", '2');
        let second = commit_with_id(&t, "Second", "second.txt", '3');
        run(&t, &["branch", "-f", "upper"]);
        [base, lower, first, second]
    };
    let old = commits(t.head_oid());
    run(&t, &["push", "origin", "lower", "upper"]);
    t.reset_hard(old[0]);
    let new_base = t.commit("Upstream", "upstream.txt");
    run(&t, &["push", "origin", "HEAD:main"]);
    let new = commits(new_base);
    (old, new, t)
}

fn upper(t: &TestRepo) -> (Version, Version) {
    versions(
        &t.repo,
        &gather_commit_graph(&t.repo).unwrap(),
        "upper",
        None,
        true,
    )
    .unwrap()
}

#[test]
fn a_stacked_branch_is_the_commits_it_owns_in_both_versions() {
    let (old, new, t) = stacked(true);
    let own = (version(old[1], old[3]), version(new[1], new[3]));
    assert_eq!(upper(&t), own);
}

#[test]
fn a_commit_below_a_stacked_branch_needs_no_change_id_while_it_is_the_pushed_one() {
    let (old, _, t) = stacked(false);
    t.reset_hard(old[1]);
    run(&t, &["branch", "-f", "lower"]);
    let first = commit_with_id(&t, "First", "first.txt", '2');
    run(&t, &["branch", "-f", "upper"]);
    let own = (version(old[1], old[3]), version(old[1], first));
    assert_eq!(upper(&t), own);
}

#[test]
fn a_commit_moved_down_a_stack_is_below_the_pushed_branch_too() {
    let (old, new, t) = stacked(true);
    run(&t, &["branch", "-f", "lower", &new[2].to_string()]);
    let moved = (version(old[2], old[3]), version(new[2], new[3]));
    assert_eq!(upper(&t), moved);
}

#[test]
fn a_stacked_branch_nothing_finds_the_start_of_is_all_that_is_pushed() {
    let (old, new, t) = stacked(false);
    let whole = (version(old[0], old[3]), version(new[1], new[3]));
    assert_eq!(upper(&t), whole);
}

#[test]
fn a_commit_is_compared_alone_with_the_one_of_its_change_id() {
    let r = rewritten();
    let second = (version(r.old[0], r.old[1]), version(r.new[0], r.new[1]));
    assert_eq!(found(&r.t, Some(r.new[1])).unwrap(), second);
    let first = (version(r.old_base, r.old[0]), version(r.new_base, r.new[0]));
    assert_eq!(found(&r.t, Some(r.new[0])).unwrap(), first);
}

#[test]
fn a_commit_is_found_under_any_name_at_the_tip_of_its_branch() {
    let r = rewritten();
    run(&r.t, &["branch", "alias", "feature"]);
    let info = gather_commit_graph(&r.t.repo).unwrap();
    let (pushed, _) = versions(&r.t.repo, &info, "alias", Some(r.new[1]), true).unwrap();
    assert_eq!(pushed.tip, r.old[1]);
    let err = versions(&r.t.repo, &info, "alias", None, true).unwrap_err();
    assert!(
        err.to_string()
            .contains("Nothing of `alias` is on `origin`")
    );
}

#[test]
fn a_commit_that_was_not_pushed_is_an_error() {
    let r = rewritten();
    let added = commit_with_id(&r.t, "Third", "third.txt", '3');
    run(&r.t, &["branch", "-f", "feature"]);
    let err = found(&r.t, Some(added)).unwrap_err();
    assert!(err.to_string().contains("not in the pushed `feature`"));
}

#[test]
fn a_branch_never_pushed_or_gone_is_an_error() {
    let r = rewritten();
    run(&r.t, &["update-ref", "-d", "refs/remotes/origin/feature"]);
    let err = found(&r.t, None).unwrap_err();
    assert!(
        err.to_string()
            .contains("Nothing of `feature` is on `origin`")
    );
}

#[test]
fn a_renamed_branch_is_found_by_its_upstream() {
    let r = rewritten();
    run(&r.t, &["branch", "-u", "origin/feature", "feature"]);
    run(&r.t, &["branch", "-m", "feature", "renamed"]);
    let info = gather_commit_graph(&r.t.repo).unwrap();
    let (pushed, _) = versions(&r.t.repo, &info, "renamed", None, true).unwrap();
    assert_eq!(pushed.tip, r.old[1]);
}

#[test]
fn in_a_fork_workflow_the_branch_is_on_the_push_remote() {
    let r = rewritten();
    let old = r.old[1].to_string();
    run(&r.t, &["update-ref", "-d", "refs/remotes/origin/feature"]);
    run(
        &r.t,
        &["remote", "add", "fork", "https://example.com/fork.git"],
    );
    run(&r.t, &["update-ref", "refs/remotes/fork/feature", &old]);
    r.t.set_config("loom.pushRemote", "fork");
    assert_eq!(found(&r.t, None).unwrap().0.tip, r.old[1]);
}

#[test]
fn on_gerrit_the_saved_revision_is_what_is_pushed_until_its_change_is_closed() {
    let r = rewritten();
    run(&r.t, &["update-ref", "-d", "refs/remotes/origin/feature"]);
    r.t.set_config("loom.remoteType", "gerrit");
    let key = crate::core::gerrit::key("feature");
    r.t.set_config(&key, &r.old[1].to_string());

    let branch = version(r.old_base, r.old[1]);
    assert_eq!(found(&r.t, None).unwrap().0, branch);
    let first = version(r.old_base, r.old[0]);
    assert_eq!(found(&r.t, Some(r.new[0])).unwrap().0, first);

    r.t.set_config(&key, crate::core::gerrit::CLOSED);
    let err = found(&r.t, None).unwrap_err().to_string();
    assert_eq!(err, "The Gerrit change of `feature` is merged or abandoned");
}
