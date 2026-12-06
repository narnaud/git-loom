use git2::Oid;

use super::*;
use crate::core::foreign::mark;
use crate::core::test_helpers::TestRepo;

fn boundary(test_repo: &TestRepo) -> Result<Boundary> {
    let repo = &test_repo.repo;
    let integration = Integration::current(repo)?.expect("on an integration branch");
    Boundary::compute(repo, integration, ForeignRefs::read(repo)?)
}

fn base(test_repo: &TestRepo) -> Oid {
    test_repo.find_remote_branch_target("origin/main")
}

/// Push `branch` to `origin` and track it there.
fn publish(test_repo: &TestRepo, branch: &str) {
    crate::git::run_git(
        &test_repo.workdir(),
        &["push", "-q", "-u", "origin", branch],
    )
    .unwrap();
}

/// Point branch `name` at `oid`, keeping its config (the mark).
fn move_ref(test_repo: &TestRepo, name: &str, oid: Oid) {
    test_repo
        .repo
        .reference(&format!("refs/heads/{name}"), oid, true, "test")
        .unwrap();
}

fn err(result: Result<Boundary>) -> String {
    result.unwrap_err().to_string()
}

#[test]
fn a_foreign_ref_at_the_merged_tip_pins_it() {
    let test_repo = TestRepo::new_with_remote();
    let tip = test_repo.branch_with_commits("theirs", base(&test_repo), &["T1", "T2"]);
    mark(&test_repo.workdir(), "theirs").unwrap();
    test_repo.merge_no_ff("theirs");

    let b = boundary(&test_repo).unwrap();

    assert_eq!(b.pins.len(), 1);
    let pin = &b.pins[0];
    assert_eq!((pin.tip, pin.owner.as_str()), (tip, "theirs"));
    assert_eq!(pin.commits.len(), 2);
    assert_eq!(pin.merges, vec![test_repo.head_oid()]);
    assert!(pin.refresh);
}

#[test]
fn a_foreign_branch_based_on_an_old_upstream_is_pinned_above_the_base() {
    let test_repo = TestRepo::new_with_remote();
    let old = base(&test_repo);
    test_repo.add_remote_commits(&["U1"]);
    test_repo.fetch_remote();
    test_repo.branch_with_commits("theirs", old, &["T1", "T2"]);
    mark(&test_repo.workdir(), "theirs").unwrap();
    test_repo.merge_no_ff("theirs");

    let b = boundary(&test_repo).unwrap();

    assert_eq!(b.pins[0].commits.len(), 2);
}

#[test]
fn a_ref_moved_on_past_the_merged_tip_still_pins_it() {
    let test_repo = TestRepo::new_with_remote();
    let woven = test_repo.branch_with_commits("theirs", base(&test_repo), &["T1"]);
    mark(&test_repo.workdir(), "theirs").unwrap();
    test_repo.merge_no_ff("theirs");
    let moved = test_repo.branch_with_commits("scratch", woven, &["T2"]);
    move_ref(&test_repo, "theirs", moved);

    let b = boundary(&test_repo).unwrap();

    let pin = &b.pins[0];
    assert_eq!(pin.tip, woven);
    assert_eq!(pin.foreign_at_tip, vec!["theirs".to_string()]);
    assert!(pin.refresh);
}

#[test]
fn a_ref_moved_back_inside_the_merged_tip_still_pins_it() {
    let test_repo = TestRepo::new_with_remote();
    let tip = test_repo.branch_with_commits("theirs", base(&test_repo), &["T1", "T2"]);
    let first = test_repo.find_commit(tip).parent_id(0).unwrap();
    mark(&test_repo.workdir(), "theirs").unwrap();
    test_repo.merge_no_ff("theirs");
    move_ref(&test_repo, "theirs", first);

    let b = boundary(&test_repo).unwrap();

    let pin = &b.pins[0];
    assert_eq!(pin.tip, tip);
    assert_eq!(pin.inner_foreign, vec!["theirs".to_string()]);
}

#[test]
fn only_a_remote_tracking_tip_names_a_merge_no_local_ref_holds() {
    let test_repo = TestRepo::new_with_remote();
    let tip = test_repo.branch_with_commits("theirs", base(&test_repo), &["T1"]);
    publish(&test_repo, "theirs");
    mark(&test_repo.workdir(), "theirs").unwrap();
    test_repo.merge_no_ff("theirs");
    // The ref moved by hand to a commit off its history.
    let elsewhere = test_repo.branch_with_commits("scratch", base(&test_repo), &["S1"]);
    move_ref(&test_repo, "theirs", elsewhere);

    let b = boundary(&test_repo).unwrap();

    let pin = &b.pins[0];
    assert_eq!((pin.tip, pin.owner.as_str()), (tip, "theirs"));
}

/// `own` (O1) stacked on foreign `theirs` (T1), merged once at `own`.
fn stacked_on_foreign() -> (TestRepo, Oid, Oid) {
    let test_repo = TestRepo::new_with_remote();
    let theirs = test_repo.branch_with_commits("theirs", base(&test_repo), &["T1"]);
    let own = test_repo.branch_with_commits("own", theirs, &["O1"]);
    mark(&test_repo.workdir(), "theirs").unwrap();
    test_repo.merge_no_ff("own");
    (test_repo, theirs, own)
}

#[test]
fn an_own_section_stacked_on_a_foreign_tip_floors_on_it() {
    let (test_repo, theirs, own) = stacked_on_foreign();

    let b = boundary(&test_repo).unwrap();

    let pin = &b.pins[0];
    assert_eq!(pin.tip, theirs);
    assert!(pin.merges.is_empty());
    assert_eq!(pin.stacked, vec![own]);
    assert_eq!(b.section_floor(own).map(|p| p.tip), Some(theirs));
    assert!(!b.is_pinned(own));
}

#[test]
fn an_own_chain_floors_on_the_foreign_tip_below_its_lower_layer() {
    let (test_repo, theirs, own) = stacked_on_foreign();
    let top = test_repo.branch_with_commits("top", own, &["P1"]);
    test_repo.reset_hard(test_repo.get_oid(1));
    test_repo.merge_no_ff("top");

    let b = boundary(&test_repo).unwrap();

    assert_eq!(b.section_floor(top).map(|p| p.tip), Some(theirs));
}

/// A fetched remote tip never re-partitions the weave: the colleague's remote
/// branch taking the lower own layer leaves it own.
#[test]
fn a_remote_tip_holding_an_own_layer_never_moves_the_floor() {
    let (test_repo, theirs, own) = stacked_on_foreign();
    let top = test_repo.branch_with_commits("top", own, &["P1"]);
    test_repo.reset_hard(test_repo.get_oid(1));
    test_repo.merge_no_ff("top");
    let remote_tip = test_repo.branch_with_commits("scratch", own, &["T2"]);
    publish(&test_repo, "theirs");
    test_repo
        .repo
        .reference("refs/remotes/origin/theirs", remote_tip, true, "test")
        .unwrap();

    let b = boundary(&test_repo).unwrap();

    assert_eq!(b.section_floor(top).map(|p| p.tip), Some(theirs));
    assert!(!b.is_pinned(own));
}

#[test]
fn a_foreign_branch_built_on_a_woven_own_branch_is_refused() {
    let test_repo = TestRepo::new_with_remote();
    let mine = test_repo.branch_with_commits("mine", base(&test_repo), &["A"]);
    test_repo.branch_with_commits("theirs", mine, &["B"]);
    test_repo.merge_no_ff("mine");
    mark(&test_repo.workdir(), "theirs").unwrap();
    test_repo.merge_no_ff("theirs");

    assert_eq!(
        err(boundary(&test_repo)),
        "Foreign branch `theirs` is built on branch `mine`, which loom does not support\nClear its mark: `git config --unset branch.theirs.loomForeign`"
    );
}

#[test]
fn an_own_branch_that_merged_a_foreign_one_in_is_refused() {
    let test_repo = TestRepo::new_with_remote();
    test_repo.branch_with_commits("theirs", base(&test_repo), &["T1"]);
    test_repo.branch_with_commits("mine", base(&test_repo), &["O1"]);
    test_repo.switch_branch("mine");
    test_repo.merge_no_ff("theirs");
    test_repo.commit("O2", "o2.txt");
    test_repo.switch_branch("integration");
    mark(&test_repo.workdir(), "theirs").unwrap();
    test_repo.merge_no_ff("mine");

    assert_eq!(
        err(boundary(&test_repo)),
        "Branch `mine` has foreign branch `theirs` merged in, which loom does not support\nClear its mark: `git config --unset branch.theirs.loomForeign`"
    );
}

/// Refused whichever merge claims the foreign ref: replaying the own branch
/// would lose its internal merge and the edit made in it.
#[test]
fn an_own_branch_that_merged_a_separately_woven_foreign_one_is_refused() {
    let test_repo = TestRepo::new_with_remote();
    test_repo.branch_with_commits("theirs", base(&test_repo), &["T1"]);
    test_repo.branch_with_commits("mine", base(&test_repo), &["O1"]);
    mark(&test_repo.workdir(), "theirs").unwrap();
    test_repo.merge_no_ff("theirs");
    test_repo.switch_branch("mine");
    test_repo.merge_no_ff("theirs");
    test_repo.switch_branch("integration");
    test_repo.merge_no_ff("mine");

    assert_eq!(
        err(boundary(&test_repo)),
        "Branch `mine` has foreign branch `theirs` merged in, which loom does not support\nClear its mark: `git config --unset branch.theirs.loomForeign`"
    );
}

#[test]
fn a_foreign_commit_on_the_integration_line_is_refused() {
    let test_repo = TestRepo::new_with_remote();
    let loose = test_repo.commit("Loose", "loose.txt");
    test_repo.create_branch_at("theirs", &loose.to_string());
    mark(&test_repo.workdir(), "theirs").unwrap();

    assert_eq!(
        err(boundary(&test_repo)),
        format!(
            "Commit `{}` on `integration` belongs to foreign branch `theirs`, which loom does not support\nClear its mark: `git config --unset branch.theirs.loomForeign`",
            crate::git::short_hash(&loose.to_string())
        )
    );
}

#[test]
fn the_pin_at_the_local_ref_refreshes_of_two_merges() {
    let test_repo = TestRepo::new_with_remote();
    let first = test_repo.branch_with_commits("theirs", base(&test_repo), &["T1"]);
    mark(&test_repo.workdir(), "theirs").unwrap();
    test_repo.merge_no_ff("theirs");
    test_repo.switch_branch("theirs");
    let second = test_repo.commit("T2", "t2.txt");
    test_repo.switch_branch("integration");
    test_repo.merge_no_ff("theirs");

    let b = boundary(&test_repo).unwrap();

    let refresh: Vec<Oid> = b.pins.iter().filter(|p| p.refresh).map(|p| p.tip).collect();
    assert_eq!(refresh, vec![second]);
    assert_eq!(b.pins_of("theirs").count(), 2);
    assert_eq!(b.pinned_owner(first), Some("theirs"));
}

#[test]
fn the_newest_pin_refreshes_once_the_ref_moved_past_both() {
    let test_repo = TestRepo::new_with_remote();
    test_repo.branch_with_commits("theirs", base(&test_repo), &["T1"]);
    mark(&test_repo.workdir(), "theirs").unwrap();
    test_repo.merge_no_ff("theirs");
    test_repo.switch_branch("theirs");
    let second = test_repo.commit("T2", "t2.txt");
    test_repo.switch_branch("integration");
    test_repo.merge_no_ff("theirs");
    test_repo.switch_branch("theirs");
    test_repo.commit("T3", "t3.txt");
    test_repo.switch_branch("integration");

    let b = boundary(&test_repo).unwrap();

    let refresh: Vec<Oid> = b.pins.iter().filter(|p| p.refresh).map(|p| p.tip).collect();
    assert_eq!(refresh, vec![second]);
}

#[test]
fn refs_at_inside_and_beside_a_pin_have_their_roles() {
    let test_repo = TestRepo::new_with_remote();
    let lower = test_repo.branch_with_commits("lower", base(&test_repo), &["L1"]);
    let upper = test_repo.branch_with_commits("upper", lower, &["U1"]);
    mark(&test_repo.workdir(), "lower").unwrap();
    mark(&test_repo.workdir(), "upper").unwrap();
    test_repo.merge_no_ff("upper");
    test_repo.create_branch_at("mine", &upper.to_string());

    let b = boundary(&test_repo).unwrap();

    assert_eq!(b.pins.len(), 1);
    let role = |name| b.pin_of_ref(name).map(|(p, role)| (p.tip, role));
    assert_eq!(role("upper"), Some((upper, RefRole::AtTip)));
    assert_eq!(role("mine"), Some((upper, RefRole::OwnAtTip)));
    assert_eq!(role("lower"), Some((upper, RefRole::Inner)));
    // Nearest: the tip that holds it with the fewest commits above.
    assert_eq!(b.pinned_owner(lower), Some("lower"));
    assert_eq!(b.pinned_owner(upper), Some("upper"));
}

#[test]
fn no_foreign_ref_walks_nothing() {
    let test_repo = TestRepo::new_with_remote();
    test_repo.branch_with_commits("mine", base(&test_repo), &["A"]);
    test_repo.merge_no_ff("mine");

    let b = boundary(&test_repo).unwrap();

    assert!(b.pins.is_empty());
}

#[test]
fn check_new_tip_refuses_a_tip_holding_a_woven_own_commit() {
    let test_repo = TestRepo::new_with_remote();
    let mine = test_repo.branch_with_commits("mine", base(&test_repo), &["A"]);
    let theirs = test_repo.branch_with_commits("theirs", mine, &["B"]);
    test_repo.merge_no_ff("mine");

    let b = boundary(&test_repo).unwrap();

    assert_eq!(
        b.check_new_tip(&test_repo.repo, "theirs", theirs, &[])
            .unwrap_err()
            .to_string(),
        "Foreign branch `theirs` is built on branch `mine`, which loom does not support"
    );
    b.check_new_tip(&test_repo.repo, "theirs", theirs, &[mine])
        .unwrap();
}

/// The colleague's `theirs` is built on upstream commit U1, which the
/// integration branch has not taken yet. Local `main` fast-forwarded to it.
fn theirs_on_a_newer_upstream(test_repo: &TestRepo) -> Oid {
    let up1 = test_repo.add_remote_commits(&["U1"]);
    test_repo.fetch_remote();
    move_ref(test_repo, "main", up1);
    test_repo.branch_with_commits("theirs", up1, &["T1"]);
    up1
}

/// U1 is the upstream's, not the colleague's: no ref there is an own one
/// `theirs` is built on, and the pin holds T1 alone.
#[test]
fn a_foreign_branch_on_a_newer_upstream_holds_none_of_it() {
    let test_repo = TestRepo::new_with_remote();
    let up1 = theirs_on_a_newer_upstream(&test_repo);
    mark(&test_repo.workdir(), "theirs").unwrap();
    test_repo.merge_no_ff("theirs");
    test_repo.create_branch_at("snapshot", &up1.to_string());

    let b = boundary(&test_repo).unwrap();

    assert_eq!(
        b.pins[0].commits,
        vec![test_repo.get_branch_target("theirs")]
    );
    assert!(!b.is_pinned(up1) && !b.is_held(up1));
    assert_eq!(b.owner_of(&test_repo.repo, up1), None);
}

/// `mine` and `theirs` both start on U1: `mine` is stacked on the upstream,
/// not on the colleague's branch, whichever was woven first.
#[test]
fn an_own_branch_on_a_newer_upstream_is_not_stacked_on_a_foreign_one_there() {
    let test_repo = TestRepo::new_with_remote();
    let up1 = theirs_on_a_newer_upstream(&test_repo);
    let theirs = test_repo.get_branch_target("theirs");
    let mine = test_repo.branch_with_commits("mine", up1, &["O1"]);
    test_repo.merge_no_ff("mine");

    let b = boundary(&test_repo).unwrap();
    b.check_new_tip(&test_repo.repo, "theirs", theirs, &[])
        .unwrap();
    b.check_merge(&test_repo.repo, Some("theirs"), theirs)
        .unwrap();

    mark(&test_repo.workdir(), "theirs").unwrap();
    test_repo.merge_no_ff("theirs");
    let b = boundary(&test_repo).unwrap();
    assert_eq!(b.section_floor(mine).map(|p| p.tip), None);
    assert_eq!(
        b.floor_of(&test_repo.repo, mine).unwrap().map(|p| p.tip),
        None
    );
    assert_eq!(b.pins.len(), 1);
}

/// `check_new_tip` sees only commits woven before the merge; S1 comes in
/// with it.
#[test]
fn check_merge_refuses_what_the_weave_would_refuse_after_the_merge() {
    let test_repo = TestRepo::new_with_remote();
    let tip = test_repo.branch_with_commits("theirs", base(&test_repo), &["S1", "T1"]);
    let s1 = test_repo.find_commit(tip).parent_id(0).unwrap();
    let objects = || {
        let mut count = 0;
        test_repo
            .repo
            .odb()
            .unwrap()
            .foreach(|_| {
                count += 1;
                true
            })
            .unwrap();
        count
    };
    let before = objects();

    boundary(&test_repo)
        .unwrap()
        .check_merge(&test_repo.repo, Some("theirs"), tip)
        .unwrap();

    test_repo.create_branch_at("snapshot", &s1.to_string());
    let b = boundary(&test_repo).unwrap();
    b.check_new_tip(&test_repo.repo, "theirs", tip, &[])
        .unwrap();
    assert_eq!(
        b.check_merge(&test_repo.repo, Some("theirs"), tip)
            .unwrap_err()
            .to_string(),
        "Foreign branch `theirs` is built on branch `snapshot`, which loom does not support"
    );
    assert_eq!(objects(), before);
    assert!(!crate::core::foreign::is_foreign(&test_repo.repo, "theirs"));
}

/// `theirs` is woven foreign into `integration`, which tracks `origin/main`,
/// and built on `M` there. Worktree `rel` holds `integration-rel` on
/// `origin/release`, which lacks `M`, with own branch `fix` cut from `M`:
///
/// ```text
/// integration-rel:  base ── merge
///                      \     /
///                       M ─ Fix   (fix)
///                        \
///                         T1      (theirs, woven into integration)
/// ```
#[test]
fn a_foreign_branch_woven_into_another_worktree_claims_nothing_here() {
    let test_repo = TestRepo::new_with_remote();
    let workdir = test_repo.workdir();
    let run = |dir: &std::path::Path, args: &[&str]| crate::git::run_git(dir, args).unwrap();
    run(&workdir, &["push", "-q", "origin", "main:release"]);
    run(&workdir, &["fetch", "-q", "origin"]);
    let m = test_repo.add_remote_commits(&["M"]);
    test_repo.fetch_remote();
    test_repo.reset_hard(m);
    test_repo.branch_with_commits("theirs", m, &["T1"]);
    mark(&workdir, "theirs").unwrap();
    test_repo.merge_no_ff("theirs");

    let rel = test_repo.add_worktree("rel", &["-b", "integration-rel", "origin/release"]);
    run(&rel, &["switch", "-q", "-c", "fix", &m.to_string()]);
    std::fs::write(rel.join("fix.txt"), "fix").unwrap();
    run(&rel, &["add", "fix.txt"]);
    run(&rel, &["commit", "-q", "-m", "Fix"]);
    run(&rel, &["switch", "-q", "integration-rel"]);
    run(&rel, &["merge", "-q", "--no-ff", "--no-edit", "fix"]);

    let repo = Repository::open(&rel).unwrap();
    let integration = Integration::current(&repo).unwrap().unwrap();
    let b = Boundary::compute(&repo, integration, ForeignRefs::read(&repo).unwrap()).unwrap();

    assert!(b.refs.is_empty());
    assert!(b.pins.is_empty());
    assert_eq!(b.owner_of(&repo, m), None);
    assert_eq!(boundary(&test_repo).unwrap().pins.len(), 1);
}
