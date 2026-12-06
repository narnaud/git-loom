use crate::core::repo::Target;
use crate::core::test_helpers::TestRepo;

use super::*;

fn owner_of(repo: &Repository, oid: Oid) -> Option<String> {
    owner(&Boundary::scope(repo).unwrap(), repo, oid)
}

#[test]
fn unmarked_branch_is_not_foreign() {
    let test_repo = TestRepo::new_with_remote();
    test_repo.create_branch("feature");
    assert!(!is_foreign(&test_repo.repo, "feature"));
}

#[test]
fn mark_and_unmark_round_trip() {
    let test_repo = TestRepo::new_with_remote();
    test_repo.create_branch("theirs");
    let workdir = test_repo.workdir();

    mark(&workdir, "theirs").unwrap();
    assert!(is_foreign(&test_repo.repo, "theirs"));
    assert_eq!(
        foreign_branches(&test_repo.repo),
        HashSet::from(["theirs".to_string()])
    );

    unmark(&test_repo.repo, &workdir, "theirs").unwrap();
    assert!(!is_foreign(&test_repo.repo, "theirs"));
    // Unmarking twice is a no-op, not a `git config --unset` failure.
    unmark(&test_repo.repo, &workdir, "theirs").unwrap();
}

#[test]
fn owner_of_finds_only_the_foreign_branch_own_commits() {
    let test_repo = TestRepo::new_with_remote();
    let base = test_repo.head_oid();
    let theirs = test_repo.commit("Theirs", "theirs.txt");
    test_repo.create_branch_at_commit("theirs", theirs);
    test_repo.reset_hard(base);
    let ours = test_repo.commit("Ours", "ours.txt");
    mark(&test_repo.workdir(), "theirs").unwrap();
    test_repo.merge_no_ff("theirs");

    assert_eq!(owner_of(&test_repo.repo, theirs).as_deref(), Some("theirs"));
    assert_eq!(owner_of(&test_repo.repo, ours), None);
    // The base is upstream history, nobody's own commit.
    assert_eq!(owner_of(&test_repo.repo, base), None);
}

#[test]
fn refuse_target_names_branch_and_commit() {
    let test_repo = TestRepo::new_with_remote();
    let theirs = test_repo.commit("Theirs", "theirs.txt");
    test_repo.create_branch_at_commit("theirs", theirs);
    mark(&test_repo.workdir(), "theirs").unwrap();

    let err = refuse_target(&test_repo.repo, &Target::Branch("theirs".into())).unwrap_err();
    assert!(
        err.to_string().contains("Branch `theirs` is foreign"),
        "{err}"
    );

    let err = refuse_target(&test_repo.repo, &Target::Commit(theirs.to_string())).unwrap_err();
    assert!(
        err.to_string()
            .contains("belongs to foreign branch `theirs`"),
        "{err}"
    );

    refuse_target(&test_repo.repo, &Target::Unstaged).unwrap();
}

/// `x-a`, stacked on `x-b`, owns none of `x-b`'s commits: the nearest
/// foreign branch owns a commit, not the first by name.
#[test]
fn owner_of_names_the_nearest_foreign_branch() {
    let test_repo = TestRepo::new_with_remote();
    let base = test_repo.head_oid();
    let lower = test_repo.branch_with_commits("x-b", base, &["B0", "B1"]);
    let below = test_repo.find_commit(lower).parent_id(0).unwrap();
    let upper = test_repo.branch_with_commits("x-a", lower, &["A1"]);
    mark(&test_repo.workdir(), "x-a").unwrap();
    mark(&test_repo.workdir(), "x-b").unwrap();
    test_repo.merge_no_ff("x-a");

    assert_eq!(owner_of(&test_repo.repo, lower).as_deref(), Some("x-b"));
    assert_eq!(owner_of(&test_repo.repo, below).as_deref(), Some("x-b"));
    assert_eq!(owner_of(&test_repo.repo, upper).as_deref(), Some("x-a"));
}

#[test]
fn refuse_targets_refuses_a_foreign_commit_among_several() {
    let test_repo = TestRepo::new_with_remote();
    let base = test_repo.find_remote_branch_target("origin/main");
    let theirs = test_repo.branch_with_commits("theirs", base, &["T1"]);
    let mine = test_repo.branch_with_commits("mine", base, &["O1"]);
    mark(&test_repo.workdir(), "theirs").unwrap();
    test_repo.merge_no_ff("theirs");
    test_repo.merge_no_ff("mine");
    let targets = [
        Target::Commit(mine.to_string()),
        Target::Commit(theirs.to_string()),
    ];

    let err = refuse_targets(&test_repo.repo, &targets)
        .unwrap_err()
        .to_string();

    assert_eq!(err, commit_error(theirs, "theirs").to_string());
    refuse_targets(&test_repo.repo, &targets[..1]).unwrap();
}

/// T1 is published on `origin/theirs`, T2 only held by the integration tip,
/// T3 by nothing else.
#[test]
fn unpublished_counts_what_no_remote_branch_and_nothing_held_holds() {
    let test_repo = TestRepo::new_with_remote();
    let workdir = test_repo.workdir();
    let base = test_repo.find_remote_branch_target("origin/main");
    let t1 = test_repo.branch_with_commits("theirs", base, &["T1"]);
    crate::git::run_git(&workdir, &["push", "-q", "-u", "origin", "theirs"]).unwrap();
    test_repo.switch_branch("theirs");
    let t2 = test_repo.commit("T2", "t2.txt");
    test_repo.switch_branch("integration");
    test_repo.merge_no_ff("theirs");
    test_repo.switch_branch("theirs");
    let t3 = test_repo.commit("T3", "t3.txt");
    test_repo.switch_branch("integration");
    let head = test_repo.head_oid();
    let repo = &test_repo.repo;

    assert_eq!(unpublished(repo, t1, &[]).unwrap(), 0);
    assert_eq!(unpublished(repo, t2, &[head]).unwrap(), 0);
    assert_eq!(unpublished(repo, t3, &[head]).unwrap(), 1);
    assert_eq!(unpublished(repo, t3, &[]).unwrap(), 2);

    refuse_unpublished_at(repo, "theirs", t3, &[head]).unwrap();
    mark(&workdir, "theirs").unwrap();
    let err = refuse_unpublished_at(repo, "theirs", t3, &[head]).unwrap_err();
    assert_eq!(
        err.to_string(),
        "Foreign branch `theirs` holds 1 commit no remote branch holds\n\
         Delete it with `git branch -D theirs` if you do not need them"
    );

    // T2 is merged, and the ref moved back to the published T1.
    let pins = [("theirs".to_string(), t2)];
    refuse_unpublished_pins(repo, &pins, &[head]).unwrap();
    let err = refuse_unpublished_pins(repo, &pins, &[t1]).unwrap_err();
    let short = crate::git::short_hash(&t2.to_string()).to_string();
    assert_eq!(
        err.to_string(),
        format!(
            "Foreign branch `theirs`'s merged tip {short} holds 1 commit no remote branch holds\n\
             Move the branch there first (`git branch -f theirs {short}`) to keep them"
        )
    );
}
