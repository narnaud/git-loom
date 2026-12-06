use crate::core::repo;
use crate::core::test_helpers::TestRepo;

#[test]
fn branch_shows_in_status() {
    let test_repo = TestRepo::new_with_remote();
    let a1_oid = test_repo.commit_empty("A1");
    test_repo.commit_empty("A2");

    test_repo.create_branch_at("feature-a", &a1_oid.to_string());

    let info = repo::gather_repo_info(&test_repo.repo, false, 1).unwrap();
    let branch_names: Vec<&str> = info.branches.iter().map(|b| b.name.as_str()).collect();
    assert!(
        branch_names.contains(&"feature-a"),
        "feature-a should appear in status branches, got: {:?}",
        branch_names
    );

    let feature_a = info
        .branches
        .iter()
        .find(|b| b.name == "feature-a")
        .unwrap();
    assert_eq!(feature_a.tip_oid, a1_oid);
}

#[test]
fn branch_ownership_splits_commits() {
    let test_repo = TestRepo::new_with_remote();
    let a1_oid = test_repo.commit_empty("A1");
    test_repo.commit_empty("A2");
    let b1_oid = test_repo.commit_empty("B1");
    test_repo.commit_empty("B2");

    test_repo.create_branch_at("feature-a", &a1_oid.to_string());
    test_repo.create_branch_at("feature-b", &b1_oid.to_string());

    assert_eq!(test_repo.branch_names().len(), 2);
}

#[test]
fn branch_invalid_name_fails() {
    let workdir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));

    let result = crate::git::branch_validate_name(workdir, "my..branch");
    assert!(result.is_err(), "double dots should be invalid");

    let result = crate::git::branch_validate_name(workdir, "has space");
    assert!(result.is_err(), "spaces should be invalid");

    let result = crate::git::branch_validate_name(workdir, "valid-name");
    assert!(result.is_ok(), "valid name should pass");
}

#[test]
fn run_with_name_and_target() {
    let test_repo = TestRepo::new_with_remote();
    let a1_oid = test_repo.commit("A1", "a1.txt");
    test_repo.commit("A2", "a2.txt");

    let result =
        test_repo.in_dir(|| super::run(Some("feature-a".to_string()), Some(a1_oid.to_string())));

    assert!(result.is_ok(), "branch::run failed: {:?}", result.err());
    assert!(test_repo.branch_exists("feature-a"));
}

#[test]
fn run_duplicate_name_rejected_early() {
    let test_repo = TestRepo::new_with_remote();
    let a1_oid = test_repo.commit_empty("A1");
    test_repo.create_branch_at_commit("feature-a", a1_oid);

    let result =
        test_repo.in_dir(|| super::run(Some("feature-a".to_string()), Some(a1_oid.to_string())));

    assert!(result.is_err());
    assert!(
        result.unwrap_err().to_string().contains("already exists"),
        "expected 'already exists' error"
    );
}

#[test]
fn run_default_target_is_merge_base() {
    let test_repo = TestRepo::new_with_remote();
    test_repo.commit_empty("A1");

    let base_oid = test_repo.find_remote_branch_target("origin/main");

    let result = test_repo.in_dir(|| super::run(Some("feature-a".to_string()), None));

    assert!(result.is_ok(), "branch::run failed: {:?}", result.err());
    assert_eq!(test_repo.get_branch_target("feature-a"), base_oid);
}

#[test]
fn branch_weave_creates_merge_topology() {
    // origin/main -> A1 -> A2 -> A3 (HEAD)
    // Branch at A2 should produce:
    //   origin/main -> A2 (feature-a) -> merge -> A3' (HEAD)
    //              \                    /
    //               --------------------
    // The merge commit sits below the loose A3' commit so that loose commits
    // build on top of the woven branch.
    let test_repo = TestRepo::new_with_remote();
    test_repo.commit("A1", "a1.txt");
    test_repo.commit("A2", "a2.txt");
    let a2_oid = test_repo.head_oid();
    test_repo.commit("A3", "a3.txt");

    let result =
        test_repo.in_dir(|| super::run(Some("feature-a".to_string()), Some(a2_oid.to_string())));

    assert!(result.is_ok(), "branch::run failed: {:?}", result.err());
    assert!(test_repo.branch_exists("feature-a"));

    // HEAD should be A3' — a regular commit with 1 parent (the merge)
    let head = test_repo.head_commit();
    assert_eq!(head.parent_count(), 1, "HEAD should be A3' with 1 parent");

    // HEAD's parent should be the merge commit (2 parents)
    let merge_commit = head.parent(0).unwrap();
    assert_eq!(
        merge_commit.parent_count(),
        2,
        "HEAD's parent should be the merge commit with 2 parents"
    );

    // One of the merge commit's parents should be the feature-a branch tip
    let merge_parent_oids: Vec<git2::Oid> = (0..merge_commit.parent_count())
        .map(|i| merge_commit.parent_id(i).unwrap())
        .collect();
    let feature_a_oid = test_repo.get_branch_target("feature-a");
    assert!(
        merge_parent_oids.contains(&feature_a_oid),
        "merge commit should have feature-a as a parent"
    );
}

#[test]
fn branch_at_head_weaves() {
    // Branch at HEAD should weave all first-parent commits into the branch
    let test_repo = TestRepo::new_with_remote();
    test_repo.commit("A1", "a1.txt");
    test_repo.commit("A2", "a2.txt");
    let head_before = test_repo.head_oid();

    let result = test_repo
        .in_dir(|| super::run(Some("feature-a".to_string()), Some(head_before.to_string())));

    assert!(result.is_ok(), "branch::run failed: {:?}", result.err());
    assert!(test_repo.branch_exists("feature-a"));

    // HEAD should now be a merge commit (weaving happened)
    let head = test_repo.head_commit();
    assert_eq!(
        head.parent_count(),
        2,
        "HEAD should be a merge commit when branching at HEAD"
    );

    // One parent should be the feature-a branch tip
    let parent_oids: Vec<git2::Oid> = (0..head.parent_count())
        .map(|i| head.parent_id(i).unwrap())
        .collect();
    let feature_a_oid = test_repo.get_branch_target("feature-a");
    assert!(
        parent_oids.contains(&feature_a_oid),
        "merge commit should have feature-a as a parent"
    );
}

#[test]
fn branch_at_merge_base_no_weave() {
    // Branch at merge-base should NOT create a merge
    let test_repo = TestRepo::new_with_remote();
    test_repo.commit("A1", "a1.txt");
    let head_before = test_repo.head_oid();
    let base_oid = test_repo.find_remote_branch_target("origin/main");

    let result =
        test_repo.in_dir(|| super::run(Some("feature-a".to_string()), Some(base_oid.to_string())));

    assert!(result.is_ok(), "branch::run failed: {:?}", result.err());

    // HEAD should be unchanged (no merge commit)
    assert_eq!(test_repo.head_oid(), head_before);
    let head = test_repo.head_commit();
    assert_eq!(
        head.parent_count(),
        1,
        "HEAD should NOT be a merge commit when branching at merge-base"
    );
}

#[test]
fn branch_inside_existing_branch_no_weave() {
    // When a branch already exists via merge topology, creating a new branch
    // inside it should NOT trigger weaving — the topology is already correct.
    //
    // Setup: origin/main -> A1 -> A2 (feature-a) merged into integration
    //        with B1 on the integration line
    // Then create feature-b at A1 (inside feature-a's side branch)
    let test_repo = TestRepo::new_with_remote();

    // Build a side branch: A1 -> A2
    test_repo.commit("A1", "a1.txt");
    let a1_oid = test_repo.head_oid();
    test_repo.commit("A2", "a2.txt");
    let a2_oid = test_repo.head_oid();

    // Create feature-a branch at A2
    test_repo.create_branch_at("feature-a", &a2_oid.to_string());

    // Reset integration to merge-base, add a commit on integration line, then merge feature-a
    let base_oid = test_repo.find_remote_branch_target("origin/main");
    test_repo.reset_hard(base_oid);

    // Add a commit on the integration line
    test_repo.commit("B1", "b1.txt");

    // Merge feature-a into integration
    test_repo.merge_no_ff("feature-a");
    let head_before = test_repo.head_oid();

    // Now create feature-b at A1, which is inside the feature-a side branch
    let result =
        test_repo.in_dir(|| super::run(Some("feature-b".to_string()), Some(a1_oid.to_string())));

    assert!(result.is_ok(), "branch::run failed: {:?}", result.err());
    assert!(test_repo.branch_exists("feature-b"));
    // HEAD should be unchanged — no new merge commit
    assert_eq!(
        test_repo.head_oid(),
        head_before,
        "HEAD should be unchanged when branching inside an existing side branch"
    );
}

/// `branch` weaves through `run_rebase_or_abort`, which autostashes.
#[test]
fn branch_new_weaving_keeps_staging() {
    let test_repo = TestRepo::new_with_remote();
    test_repo.commit("A1", "a1.txt");
    test_repo.commit("A2", "a2.txt");
    let a2_oid = test_repo.head_oid();
    test_repo.commit("A3", "a3.txt");

    test_repo.write_file("a1.txt", "staged edit\n");
    test_repo.write_file("brand-new.txt", "new\n");
    test_repo.stage_files(&["a1.txt", "brand-new.txt"]);
    let before = test_repo.status_porcelain();

    test_repo
        .in_dir(|| super::run(Some("feature-a".to_string()), Some(a2_oid.to_string())))
        .unwrap();

    assert_eq!(test_repo.status_porcelain(), before);
}

/// The `loom branch tn` case: loose L1 sat below `ra`'s merge, and `tn` went
/// below `ra` in the history and in status though it was created last.
#[test]
fn branch_from_loose_commits_below_a_merge_merges_on_top() {
    let test_repo = TestRepo::new_with_remote();
    let base = test_repo
        .find_remote_branch_target("origin/main")
        .to_string();
    test_repo.create_branch_at("ra", &base);
    let l1 = test_repo.commit("L1", "l1.txt");
    test_repo.switch_branch("ra");
    let r1 = test_repo.commit("R1", "r1.txt");
    test_repo.switch_branch("integration");
    test_repo.merge_no_ff("ra");

    test_repo
        .in_dir(|| super::run(Some("tn".to_string()), Some(l1.to_string())))
        .unwrap();

    let merge_tn = test_repo.head_commit();
    let tn = test_repo.get_branch_target("tn");
    assert_eq!(merge_tn.parent_id(1).unwrap(), tn);
    assert_eq!(
        test_repo.find_commit(tn).parent_id(0).unwrap().to_string(),
        base
    );
    let merge_ra = test_repo.find_commit(merge_tn.parent_id(0).unwrap());
    assert_eq!(merge_ra.parent_id(1).unwrap(), r1);
    assert_eq!(merge_ra.parent_id(0).unwrap().to_string(), base);
}

#[test]
fn branch_refuses_an_octopus_merge_before_creating_the_branch() {
    let (t, int1) = crate::core::test_helpers::repo_with_octopus_merge();
    let head_before = t.head_oid();

    let err = t
        .in_dir(|| super::run(Some("foo".to_string()), Some(int1.to_string())))
        .unwrap_err()
        .to_string();

    assert!(err.contains("octopus"), "{err}");
    assert!(!t.branch_exists("foo"), "{err}");
    assert_eq!(t.head_oid(), head_before, "{err}");
}

#[test]
fn branch_at_the_base_works_over_an_octopus_merge() {
    let (t, _) = crate::core::test_helpers::repo_with_octopus_merge();

    t.in_dir(|| super::run(Some("foo".to_string()), None))
        .unwrap();

    assert!(t.branch_exists("foo"));
}

/// `theirs` is woven at T2, its remote branch still at T1: a branch at T1
/// would sit inside the pin, which the next weave refuses.
#[test]
fn branch_on_a_foreign_remote_tip_inside_the_pin_is_refused() {
    let test_repo = TestRepo::new_with_remote();
    let workdir = test_repo.workdir();
    let base = test_repo.find_remote_branch_target("origin/main");
    let t1 = test_repo.branch_with_commits("theirs", base, &["T1"]);
    crate::git::run_git(&workdir, &["push", "-q", "-u", "origin", "theirs"]).unwrap();
    test_repo.switch_branch("theirs");
    let t2 = test_repo.commit("T2", "t2.txt");
    test_repo.switch_branch("integration");
    crate::core::foreign::mark(&workdir, "theirs").unwrap();
    test_repo.merge_no_ff("theirs");

    let err = test_repo
        .in_dir(|| super::run(Some("mine".to_string()), Some(t1.to_string())))
        .unwrap_err()
        .to_string();

    assert_eq!(
        err,
        "Cannot stack a branch inside foreign branch `theirs`: stack it on the tip (`--on theirs`)"
    );
    assert!(!test_repo.branch_exists("mine"));
    test_repo
        .in_dir(|| super::run(Some("mine".to_string()), Some(t2.to_string())))
        .unwrap();
}
