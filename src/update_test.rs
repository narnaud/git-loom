use crate::core::test_helpers::TestRepo;
use git2::{BranchType, Repository, Signature};

#[test]
fn update_pulls_upstream_changes() {
    let test_repo = TestRepo::new_with_remote();

    let remote_oid = test_repo.add_remote_commits(&["Remote commit 1"]);

    let before_oid = test_repo.head_oid();
    assert_ne!(before_oid, remote_oid);

    let result = test_repo.in_dir(|| super::run(None, false));
    assert!(result.is_ok(), "update failed: {:?}", result.err());

    let after_oid = test_repo.head_oid();
    assert_eq!(
        after_oid, remote_oid,
        "HEAD should point at the remote commit after pull"
    );
}

#[test]
fn update_works_when_already_up_to_date() {
    let test_repo = TestRepo::new_with_remote();

    let result = test_repo.in_dir(|| super::run(None, false));
    assert!(result.is_ok(), "update failed: {:?}", result.err());
}

#[test]
fn update_fails_on_detached_head() {
    let test_repo = TestRepo::new_with_remote();
    let oid = test_repo.head_oid();
    test_repo.set_detached_head(oid);

    let result = test_repo.in_dir(|| super::run(None, false));
    assert!(result.is_err());
    let err = result.unwrap_err().to_string();
    assert!(
        err.contains("detached"),
        "Expected detached HEAD error, got: {}",
        err
    );
}

#[test]
fn update_fails_without_upstream() {
    let test_repo = TestRepo::new();
    // new() creates a repo without remote/upstream

    let result = test_repo.in_dir(|| super::run(None, false));
    assert!(result.is_err());
    let err = result.unwrap_err().to_string();
    assert!(
        err.contains("upstream") || err.contains("init"),
        "Expected upstream error, got: {}",
        err
    );
}

#[test]
fn update_rebases_local_commits_on_top_of_upstream() {
    let test_repo = TestRepo::new_with_remote();

    test_repo.commit("Local work", "local.txt");

    test_repo.add_remote_commits(&["Remote commit"]);

    let result = test_repo.in_dir(|| super::run(None, false));
    assert!(result.is_ok(), "update failed: {:?}", result.err());

    assert_eq!(test_repo.get_message(0), "Local work");
}

#[test]
fn update_fetches_tags_from_remote() {
    let test_repo = TestRepo::new_with_remote();

    let remote_path = test_repo.remote_path().unwrap();
    let remote_repo = Repository::open_bare(&remote_path).unwrap();
    let remote_head = remote_repo
        .find_branch("main", BranchType::Local)
        .unwrap()
        .get()
        .target()
        .unwrap();
    let remote_commit = remote_repo.find_commit(remote_head).unwrap();
    let sig = Signature::now("Test", "test@test.com").unwrap();
    remote_repo
        .tag(
            "v1.0.0",
            remote_commit.as_object(),
            &sig,
            "Release 1.0",
            false,
        )
        .unwrap();

    assert!(
        test_repo.repo.find_reference("refs/tags/v1.0.0").is_err(),
        "Tag should not exist locally before update"
    );

    let result = test_repo.in_dir(|| super::run(None, false));
    assert!(result.is_ok(), "update failed: {:?}", result.err());

    assert!(
        test_repo.repo.find_reference("refs/tags/v1.0.0").is_ok(),
        "Tag should exist locally after update"
    );
}

#[test]
fn update_keeps_tags_when_fetch_all_hits_a_tagless_remote() {
    let test_repo = TestRepo::new_with_remote();

    let remote_path = test_repo.remote_path().unwrap();
    let remote_repo = Repository::open_bare(&remote_path).unwrap();
    let remote_head = remote_repo
        .find_branch("main", BranchType::Local)
        .unwrap()
        .get()
        .target()
        .unwrap();
    let remote_commit = remote_repo.find_commit(remote_head).unwrap();
    let sig = Signature::now("Test", "test@test.com").unwrap();
    remote_repo
        .tag(
            "v1.0.0",
            remote_commit.as_object(),
            &sig,
            "Release 1.0",
            false,
        )
        .unwrap();

    // A second, tagless remote plus `fetch.all = true`: a plain `git fetch
    // --tags --prune` fans out to it and prunes every local tag, since the
    // explicit tag refspec makes tags subject to pruning per fetched remote.
    let fork_path = remote_path.parent().unwrap().join("fork.git");
    Repository::init_bare(&fork_path).unwrap();
    test_repo
        .repo
        .remote("zfork", fork_path.to_str().unwrap())
        .unwrap();
    test_repo
        .repo
        .config()
        .unwrap()
        .set_bool("fetch.all", true)
        .unwrap();

    let result = test_repo.in_dir(|| super::run(None, false));
    assert!(result.is_ok(), "update failed: {:?}", result.err());

    assert!(
        test_repo.repo.find_reference("refs/tags/v1.0.0").is_ok(),
        "Tag should survive update despite fetch.all and a tagless remote"
    );
}

#[test]
fn update_prunes_deleted_remote_branches() {
    let test_repo = TestRepo::new_with_remote();

    let remote_path = test_repo.remote_path().unwrap();
    {
        let remote_repo = Repository::open_bare(&remote_path).unwrap();
        let remote_head = remote_repo
            .find_branch("main", BranchType::Local)
            .unwrap()
            .get()
            .target()
            .unwrap();
        let commit = remote_repo.find_commit(remote_head).unwrap();
        remote_repo.branch("feature-temp", &commit, false).unwrap();
    }

    // Fetch so that origin/feature-temp appears locally
    test_repo.fetch_remote();
    test_repo
        .repo
        .find_remote("origin")
        .unwrap()
        .fetch(&["feature-temp"], None, None)
        .unwrap();

    assert!(
        test_repo
            .repo
            .find_branch("origin/feature-temp", BranchType::Remote)
            .is_ok(),
        "Remote-tracking branch should exist after fetch"
    );

    {
        let remote_repo = Repository::open_bare(&remote_path).unwrap();
        let mut branch = remote_repo
            .find_branch("feature-temp", BranchType::Local)
            .unwrap();
        branch.delete().unwrap();
    }

    let result = test_repo.in_dir(|| super::run(None, false));
    assert!(result.is_ok(), "update failed: {:?}", result.err());

    assert!(
        test_repo
            .repo
            .find_branch("origin/feature-temp", BranchType::Remote)
            .is_err(),
        "Remote-tracking branch should be pruned after update"
    );
}

#[test]
fn update_preserves_merge_topology() {
    let test_repo = TestRepo::new_with_remote();

    // Build a woven topology:
    //   merge-base (Initial) <- feature commit <- merge commit (HEAD)
    //                        ^--- on feature-a ---^

    let merge_base_oid = test_repo.head_oid();
    test_repo.create_branch_at_commit("feature-a", merge_base_oid);

    test_repo.switch_branch("feature-a");
    test_repo.commit("Feature A work", "feature-a.txt");
    let feature_tip = test_repo.head_oid();

    test_repo.switch_branch("integration");
    test_repo.commit_merge("Merge branch 'feature-a'", merge_base_oid, feature_tip);

    let head = test_repo.head_commit();
    assert_eq!(head.parent_count(), 2, "HEAD should be a merge commit");

    test_repo.add_remote_commits(&["Upstream change"]);

    let result = test_repo.in_dir(|| super::run(None, false));
    assert!(result.is_ok(), "update failed: {:?}", result.err());

    // Need to re-open since the rebase changed things
    let log = test_repo.in_dir(|| {
        let workdir = test_repo.workdir();
        let output = std::process::Command::new("git")
            .current_dir(&workdir)
            .args(["log", "--oneline", "--graph", "--all", "-10"])
            .output()
            .unwrap();
        String::from_utf8(output.stdout).unwrap()
    });

    let repo = &test_repo.repo;
    // Force re-read of HEAD after rebase
    let new_head = repo.head().unwrap().peel_to_commit().unwrap();
    assert_eq!(
        new_head.parent_count(),
        2,
        "HEAD should still be a merge commit after update, preserving woven topology.\nGraph:\n{}",
        log
    );

    assert!(
        new_head.message().unwrap().contains("Merge branch"),
        "Merge commit message should be preserved"
    );
}

#[test]
fn update_removes_gone_upstream_branches_via_config() {
    let test_repo = TestRepo::new_with_remote();
    let remote_path = test_repo.remote_path().unwrap();

    // Enable auto-removal via git config instead of the --yes flag
    test_repo
        .repo
        .config()
        .unwrap()
        .set_bool("loom.pruneGoneBranches", true)
        .unwrap();

    // Create feature-x on the remote and fetch it so origin/feature-x exists locally
    {
        let remote_repo = Repository::open_bare(&remote_path).unwrap();
        let remote_head = remote_repo
            .find_branch("main", BranchType::Local)
            .unwrap()
            .get()
            .target()
            .unwrap();
        let commit = remote_repo.find_commit(remote_head).unwrap();
        remote_repo.branch("feature-x", &commit, false).unwrap();
    }
    test_repo
        .repo
        .find_remote("origin")
        .unwrap()
        .fetch(&["feature-x"], None, None)
        .unwrap();
    test_repo.create_branch_tracking("feature-x", "origin/feature-x");

    // Delete feature-x from the remote (simulates upstream deletion)
    {
        let remote_repo = Repository::open_bare(&remote_path).unwrap();
        let mut branch = remote_repo
            .find_branch("feature-x", BranchType::Local)
            .unwrap();
        branch.delete().unwrap();
    }

    // Run update WITHOUT --yes; the config setting should skip the prompt
    let result = test_repo.in_dir(|| super::run(None, false));
    assert!(result.is_ok(), "update failed: {:?}", result.err());

    assert!(
        !test_repo.branch_exists("feature-x"),
        "feature-x should be removed after update (loom.pruneGoneBranches = true)"
    );
}

#[test]
fn update_removes_branches_with_gone_upstream() {
    let test_repo = TestRepo::new_with_remote();
    let remote_path = test_repo.remote_path().unwrap();

    // Create feature-x on the remote and fetch it so origin/feature-x exists locally
    {
        let remote_repo = Repository::open_bare(&remote_path).unwrap();
        let remote_head = remote_repo
            .find_branch("main", BranchType::Local)
            .unwrap()
            .get()
            .target()
            .unwrap();
        let commit = remote_repo.find_commit(remote_head).unwrap();
        remote_repo.branch("feature-x", &commit, false).unwrap();
    }
    test_repo
        .repo
        .find_remote("origin")
        .unwrap()
        .fetch(&["feature-x"], None, None)
        .unwrap();

    test_repo.create_branch_tracking("feature-x", "origin/feature-x");

    assert!(
        test_repo.branch_exists("feature-x"),
        "feature-x should exist before update"
    );

    // Delete feature-x from the remote (simulates upstream deletion)
    {
        let remote_repo = Repository::open_bare(&remote_path).unwrap();
        let mut branch = remote_repo
            .find_branch("feature-x", BranchType::Local)
            .unwrap();
        branch.delete().unwrap();
    }

    let result = test_repo.in_dir(|| super::run(None, true));
    assert!(result.is_ok(), "update failed: {:?}", result.err());

    assert!(
        !test_repo.branch_exists("feature-x"),
        "feature-x should be removed after update (upstream is gone)"
    );
}

#[test]
fn update_prunes_the_push_remote_in_a_fork_workflow() {
    let test_repo = TestRepo::new_with_remote();
    let remote_path = test_repo.remote_path().unwrap();

    // Add a fork as a second remote and make `loom push` target it
    let fork_path = remote_path.parent().unwrap().join("fork.git");
    Repository::init_bare(&fork_path).unwrap();
    test_repo
        .repo
        .remote("personal", fork_path.to_str().unwrap())
        .unwrap();
    test_repo.set_config("loom.pushRemote", "personal");

    test_repo.create_branch("feature-x");
    let workdir = test_repo.workdir();
    crate::git::run_git(&workdir, &["push", "-u", "personal", "feature-x"]).unwrap();

    // Delete feature-x from the fork (simulates GitHub deleting a merged PR branch)
    {
        let fork_repo = Repository::open_bare(&fork_path).unwrap();
        let mut branch = fork_repo
            .find_branch("feature-x", BranchType::Local)
            .unwrap();
        branch.delete().unwrap();
    }

    let result = test_repo.in_dir(|| super::run(None, true));
    assert!(result.is_ok(), "update failed: {:?}", result.err());

    assert!(
        test_repo
            .repo
            .find_reference("refs/remotes/personal/feature-x")
            .is_err(),
        "the stale tracking ref on the push remote should be pruned"
    );
    assert!(
        !test_repo.branch_exists("feature-x"),
        "feature-x should be removed after update (deleted on the push remote)"
    );
}

#[test]
fn update_keeps_branches_without_tracking_config() {
    let test_repo = TestRepo::new_with_remote();

    // Create a local branch with no upstream tracking configured
    test_repo.create_branch("local-only");

    let result = test_repo.in_dir(|| super::run(None, false));
    assert!(result.is_ok(), "update failed: {:?}", result.err());

    // Branch without upstream config should not be touched
    assert!(
        test_repo.branch_exists("local-only"),
        "local-only branch should be preserved (no upstream configured)"
    );
}

/// Guards #383: an upstream on remote `.` was probed as `refs/remotes/./main`,
/// which never exists, so the branch was deleted as gone.
#[test]
fn update_keeps_branches_tracking_a_local_branch() {
    let test_repo = TestRepo::new_with_remote();
    test_repo.create_branch_tracking("precious", "main");

    let result = test_repo.in_dir(|| super::run(None, true));
    assert!(result.is_ok(), "update failed: {:?}", result.err());

    assert!(
        test_repo.branch_exists("precious"),
        "precious should be preserved (its local upstream `main` exists)"
    );
}

#[test]
fn update_keeps_branches_whose_local_upstream_was_deleted() {
    let test_repo = TestRepo::new_with_remote();
    test_repo.create_branch("part1");
    test_repo.create_branch_tracking("part2", "part1");
    test_repo.delete_branch("part1");

    let result = test_repo.in_dir(|| super::run(None, true));
    assert!(result.is_ok(), "update failed: {:?}", result.err());

    assert!(
        test_repo.branch_exists("part2"),
        "part2 should be preserved (no fetch prunes a local upstream)"
    );
}

#[test]
fn update_keeps_branches_whose_upstream_does_not_resolve() {
    let test_repo = TestRepo::new_with_remote();
    test_repo.create_branch("wip");
    test_repo.track_unknown_remote("wip");

    let result = test_repo.in_dir(|| super::run(None, true));
    assert!(result.is_ok(), "update failed: {:?}", result.err());

    assert!(
        test_repo.branch_exists("wip"),
        "wip should be preserved (Git resolves no upstream for it)"
    );
}

/// Regression test: upstream commits must NOT end up inside a woven feature
/// branch after update.  Before the fix, plain `git rebase --rebase-merges`
/// preserved the merge topology literally, placing new upstream commits on
/// the branch side of the merge commit.
#[test]
fn update_does_not_put_upstream_commits_in_feature_branch() {
    let test_repo = TestRepo::new_with_remote();

    // Build a woven topology:
    //   *   (HEAD, integration) Merge branch 'feature-a'
    //   |\
    //   | * (feature-a) Feature A work
    //   |/
    //   * (origin/main, main) Initial commit

    let merge_base_oid = test_repo.head_oid();
    test_repo.create_branch_at_commit("feature-a", merge_base_oid);
    test_repo.switch_branch("feature-a");
    test_repo.commit("Feature A work", "feature-a.txt");
    let feature_tip = test_repo.head_oid();
    test_repo.switch_branch("integration");
    test_repo.commit_merge("Merge branch 'feature-a'", merge_base_oid, feature_tip);

    test_repo.add_remote_commits(&["Remote 1", "Remote 2", "Remote 3"]);

    let result = test_repo.in_dir(|| super::run(None, false));
    assert!(result.is_ok(), "update failed: {:?}", result.err());

    let repo = &test_repo.repo;
    let new_head = repo.head().unwrap().peel_to_commit().unwrap();
    assert_eq!(
        new_head.parent_count(),
        2,
        "HEAD should still be a merge commit"
    );

    // Verify: the second parent of the merge (the feature branch side)
    // should have exactly 1 commit before reaching the new base.
    // If upstream commits leaked into the branch, there would be more.
    let merge_second_parent = new_head.parent(1).unwrap();
    let new_base = new_head.parent(0).unwrap(); // first parent = base line

    // Walk the second parent line back, counting non-merge commits until
    // we reach the base.
    let mut count = 0;
    let mut current = merge_second_parent.id();
    let base_oid = new_base.id();
    loop {
        if current == base_oid {
            break;
        }
        count += 1;
        let commit = repo.find_commit(current).unwrap();
        current = match commit.parent_id(0) {
            Ok(oid) => oid,
            Err(_) => break,
        };
        // Safety: don't loop forever
        assert!(count <= 100, "Infinite loop walking branch commits");
    }

    assert_eq!(
        count, 1,
        "Feature branch side of the merge should have exactly 1 commit (the feature commit), \
         but found {}. Upstream commits leaked into the feature branch.",
        count
    );

    // Verify: feature-a branch ref should still exist and point at the
    // rebased feature commit (not at an upstream commit).
    let feature_branch = repo
        .find_branch("feature-a", BranchType::Local)
        .expect("feature-a branch should still exist");
    let feature_oid = feature_branch.get().target().unwrap();
    let feature_commit = repo.find_commit(feature_oid).unwrap();
    assert_eq!(
        feature_commit.summary().unwrap().unwrap(),
        "Feature A work",
        "feature-a should still point at its own commit"
    );
}

/// Test that update works correctly with multiple woven branches.
#[test]
fn update_with_multiple_woven_branches() {
    let test_repo = TestRepo::new_with_remote();

    // Build:
    //   *   (HEAD, integration) Merge branch 'feature-b'
    //   |\
    //   | * (feature-b) Feature B work
    //   * | Merge branch 'feature-a'
    //   |\|
    //   | * (feature-a) Feature A work
    //   |/
    //   * (origin/main) Initial commit

    let merge_base_oid = test_repo.head_oid();

    test_repo.create_branch_at_commit("feature-a", merge_base_oid);
    test_repo.switch_branch("feature-a");
    test_repo.commit("Feature A work", "feature-a.txt");
    test_repo.switch_branch("integration");
    test_repo.merge_no_ff("feature-a");

    test_repo.create_branch_at_commit("feature-b", merge_base_oid);
    test_repo.switch_branch("feature-b");
    test_repo.commit("Feature B work", "feature-b.txt");
    test_repo.switch_branch("integration");
    test_repo.merge_no_ff("feature-b");

    test_repo.add_remote_commits(&["Remote work"]);

    let result = test_repo.in_dir(|| super::run(None, false));
    assert!(result.is_ok(), "update failed: {:?}", result.err());

    let repo = &test_repo.repo;
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    assert_eq!(head.parent_count(), 2, "HEAD should be a merge (feature-b)");

    let first_parent = head.parent(0).unwrap();
    assert_eq!(
        first_parent.parent_count(),
        2,
        "First parent of HEAD should be a merge (feature-a)"
    );

    assert!(test_repo.branch_exists("feature-a"));
    assert!(test_repo.branch_exists("feature-b"));

    let fa = repo
        .find_branch("feature-a", BranchType::Local)
        .unwrap()
        .get()
        .target()
        .unwrap();
    let fb = repo
        .find_branch("feature-b", BranchType::Local)
        .unwrap()
        .get()
        .target()
        .unwrap();
    assert_eq!(
        repo.find_commit(fa).unwrap().summary().unwrap().unwrap(),
        "Feature A work"
    );
    assert_eq!(
        repo.find_commit(fb).unwrap().summary().unwrap().unwrap(),
        "Feature B work"
    );
}

/// Test that a multi-commit branch is fully preserved after update with
/// new upstream commits (no cherry-picks involved).
#[test]
fn update_preserves_multi_commit_branch() {
    let test_repo = TestRepo::new_with_remote();

    // Starting state:
    //   *   (HEAD, integration) Merge branch 'feature-a'
    //   |\
    //   | * (feature-a) F3
    //   | * F2
    //   | * F1
    //   |/
    //   * (origin/main) Initial commit

    let merge_base_oid = test_repo.head_oid();

    test_repo.create_branch_at_commit("feature-a", merge_base_oid);
    test_repo.switch_branch("feature-a");
    test_repo.commit("F1", "f1.txt");
    test_repo.commit("F2", "f2.txt");
    test_repo.commit("F3", "f3.txt");
    test_repo.switch_branch("integration");
    test_repo.merge_no_ff("feature-a");

    test_repo.add_remote_commits(&["Upstream work"]);

    let result = test_repo.in_dir(|| super::run(None, false));
    assert!(result.is_ok(), "update failed: {:?}", result.err());

    let repo = &test_repo.repo;
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    assert_eq!(head.parent_count(), 2, "HEAD should still be a merge");

    let fa = repo
        .find_branch("feature-a", BranchType::Local)
        .unwrap()
        .get()
        .target()
        .unwrap();
    assert_eq!(
        repo.find_commit(fa).unwrap().summary().unwrap().unwrap(),
        "F3"
    );

    // Count commits on the branch side: should be 3 (F1, F2, F3)
    let merge_second_parent = head.parent(1).unwrap();
    let merge_first_parent = head.parent(0).unwrap();
    let mut count = 0;
    let mut current = merge_second_parent.id();
    loop {
        if current == merge_first_parent.id() {
            break;
        }
        count += 1;
        let commit = repo.find_commit(current).unwrap();
        current = match commit.parent_id(0) {
            Ok(oid) => oid,
            Err(_) => break,
        };
        assert!(count <= 100, "Infinite loop");
    }
    assert_eq!(
        count, 3,
        "Branch side should have exactly 3 commits (F1, F2, F3), got {}",
        count
    );
}

/// When 2 of 3 feature commits are cherry-picked upstream, only the
/// remaining commit should appear on the branch side of the merge.
#[test]
fn update_with_partially_cherry_picked_branch() {
    let test_repo = TestRepo::new_with_remote();

    // Starting state:
    //   *   (HEAD, integration) Merge branch 'feature-a'
    //   |\
    //   | * (feature-a) F3
    //   | * F2
    //   | * F1
    //   |/
    //   * (origin/main) Initial commit
    //
    // Then cherry-pick F1, F2 to upstream.
    // After update, feature-a should only show F3.

    let merge_base_oid = test_repo.head_oid();

    test_repo.create_branch_at_commit("feature-a", merge_base_oid);
    test_repo.switch_branch("feature-a");
    let f1_oid = test_repo.commit("F1", "f1.txt");
    let f2_oid = test_repo.commit("F2", "f2.txt");
    test_repo.commit("F3", "f3.txt");
    test_repo.switch_branch("integration");
    test_repo.merge_no_ff("feature-a");

    test_repo.cherry_pick_to_remote(f1_oid, "F1");
    test_repo.cherry_pick_to_remote(f2_oid, "F2");

    let result = test_repo.in_dir(|| super::run(None, false));
    assert!(result.is_ok(), "update failed: {:?}", result.err());

    let repo = &test_repo.repo;
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    assert_eq!(head.parent_count(), 2, "HEAD should still be a merge");

    let fa = repo
        .find_branch("feature-a", BranchType::Local)
        .unwrap()
        .get()
        .target()
        .unwrap();
    assert_eq!(
        repo.find_commit(fa).unwrap().summary().unwrap().unwrap(),
        "F3"
    );

    // Branch side should have only 1 commit (F3), F1/F2 were dropped
    let merge_second_parent = head.parent(1).unwrap();
    let merge_first_parent = head.parent(0).unwrap();
    let mut count = 0;
    let mut current = merge_second_parent.id();
    loop {
        if current == merge_first_parent.id() {
            break;
        }
        count += 1;
        let commit = repo.find_commit(current).unwrap();
        current = match commit.parent_id(0) {
            Ok(oid) => oid,
            Err(_) => break,
        };
        assert!(count <= 100, "Infinite loop");
    }
    assert_eq!(
        count, 1,
        "Branch side should have exactly 1 commit (F3) after F1/F2 cherry-picked upstream, got {}",
        count
    );
}

/// When a feature branch's commit has been cherry-picked into upstream,
/// the weave-based rebase should handle it gracefully (git detects the
/// duplicate via patch-id and skips it).
#[test]
fn update_handles_branch_cherry_picked_into_upstream() {
    let test_repo = TestRepo::new_with_remote();

    // Build:
    //   *   (HEAD, integration) Merge branch 'feature-a'
    //   |\
    //   | * (feature-a) Feature A work
    //   |/
    //   * (origin/main) Initial

    let merge_base_oid = test_repo.head_oid();
    test_repo.create_branch_at_commit("feature-a", merge_base_oid);
    test_repo.switch_branch("feature-a");
    let feature_oid = test_repo.commit("Feature A work", "feature-a.txt");
    test_repo.switch_branch("integration");
    test_repo.merge_no_ff("feature-a");

    test_repo.cherry_pick_to_remote(feature_oid, "Feature A work");

    let result = test_repo.in_dir(|| super::run(None, true));
    assert!(
        result.is_ok(),
        "update should succeed when branch is cherry-picked upstream: {:?}",
        result.err()
    );
    assert!(
        test_repo
            .repo
            .find_branch("feature-a", BranchType::Local)
            .is_err(),
        "feature-a is fully merged upstream and should be removed"
    );
}

/// When some commits in a branch are cherry-picked upstream but others
/// are not, the update should keep the non-cherry-picked commits and
/// skip the duplicates.
#[test]
fn update_handles_partial_cherry_pick_to_upstream() {
    let test_repo = TestRepo::new_with_remote();

    let merge_base_oid = test_repo.head_oid();
    test_repo.create_branch_at_commit("feature-a", merge_base_oid);
    test_repo.switch_branch("feature-a");
    let f1_oid = test_repo.commit("F1", "f1.txt");
    test_repo.commit("F2", "f2.txt");
    test_repo.switch_branch("integration");
    test_repo.merge_no_ff("feature-a");

    test_repo.cherry_pick_to_remote(f1_oid, "F1");

    let result = test_repo.in_dir(|| super::run(None, false));
    assert!(
        result.is_ok(),
        "update should succeed with partial cherry-pick: {:?}",
        result.err()
    );

    // F2 should survive (it wasn't cherry-picked)
    let repo = &test_repo.repo;
    let fa = repo
        .find_branch("feature-a", BranchType::Local)
        .unwrap()
        .get()
        .target()
        .unwrap();
    assert_eq!(
        repo.find_commit(fa).unwrap().summary().unwrap().unwrap(),
        "F2",
        "feature-a should still have F2 after update"
    );

    // Branch side should have only 1 commit (F2), F1 was dropped
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    let merge_second_parent = head.parent(1).unwrap();
    let merge_first_parent = head.parent(0).unwrap();
    let mut count = 0;
    let mut current = merge_second_parent.id();
    loop {
        if current == merge_first_parent.id() {
            break;
        }
        count += 1;
        let commit = repo.find_commit(current).unwrap();
        current = match commit.parent_id(0) {
            Ok(oid) => oid,
            Err(_) => break,
        };
        assert!(count <= 100, "Infinite loop");
    }
    assert_eq!(
        count, 1,
        "Branch side should have 1 commit (F2) after F1 cherry-picked upstream, got {}",
        count
    );
}

/// When ALL commits in a branch have been cherry-picked upstream, the
/// branch section becomes empty. Verify the update still succeeds and
/// produces a reasonable result.
#[test]
fn update_handles_fully_cherry_picked_branch() {
    let test_repo = TestRepo::new_with_remote();

    let merge_base_oid = test_repo.head_oid();
    test_repo.create_branch_at_commit("feature-a", merge_base_oid);
    test_repo.switch_branch("feature-a");
    let f1_oid = test_repo.commit("F1", "f1.txt");
    let f2_oid = test_repo.commit("F2", "f2.txt");
    test_repo.switch_branch("integration");
    test_repo.merge_no_ff("feature-a");

    test_repo.cherry_pick_to_remote(f1_oid, "F1");
    test_repo.cherry_pick_to_remote(f2_oid, "F2");

    let result = test_repo.in_dir(|| super::run(None, true));
    assert!(
        result.is_ok(),
        "update should succeed when all branch commits are cherry-picked: {:?}",
        result.err()
    );

    let repo = &test_repo.repo;
    let head = repo.head().unwrap().peel_to_commit().unwrap();

    assert!(
        repo.head().unwrap().is_branch(),
        "HEAD should still be on a branch after update"
    );

    // The merge commit should either survive as an empty merge (no unique
    // commits on the branch side) or collapse to linear history. Either is
    // acceptable — what matters is that feature-a does NOT point at unrelated
    // upstream commits.
    if head.parent_count() == 2 {
        // Merge survived: branch side should have 0 unique commits
        // (the merge exists but the branch section is empty)
        let merge_second_parent = head.parent(1).unwrap();
        let merge_first_parent = head.parent(0).unwrap();
        assert_eq!(
            merge_second_parent.id(),
            merge_first_parent.id(),
            "Empty merge should have both parents pointing at the same commit (the base)"
        );
    }

    // feature-a lost all its commits: removed rather than left pointing at
    // an upstream commit
    assert!(
        repo.find_branch("feature-a", BranchType::Local).is_err(),
        "feature-a is fully merged upstream and should be removed"
    );
}

/// When the integration branch has a merge with inverted parent ordering
/// (feature as 1st parent, main as 2nd parent) and the feature branch was
/// already merged upstream, the update should drop the redundant merge and
/// produce linear history — not replay all feature commits and conflict.
///
/// Remote topology:
///   R ── C1 ────────────── merge_up(C1,F1) ── C2(feature.txt="feat v2") ── C3
///   └── F1(feature.txt="feat") ──┘
///
/// Integration topology (before update):
///   merge_local(F1, C1) ← HEAD  [inverted: 1st=F1, 2nd=C1]
///
/// Without the fix, walk_first_parent_line follows F1 → R → root (never
/// reaching the merge base). The fallback rebase replays F1 on top of C3,
/// which CONFLICTS because F1 writes feature.txt="feat" while C3 already
/// has feature.txt="feat v2" (modified in C2 after the upstream merge).
///
/// With the fix, inverted parents are detected and swapped. F1 goes to a
/// branch section. filter_upstream_commits sees F1 is already in upstream
/// (via merge_up) and drops it. Empty section → merge removed → linear.
#[test]
fn update_handles_inverted_parent_merge_on_integration() {
    let test_repo = TestRepo::new_with_remote();
    let remote_path = test_repo.remote_path().unwrap();
    let sig = Signature::now("Test", "test@test.com").unwrap();

    // Build remote: R ── C1 ── merge_up(C1,F1) ── C2
    //               └── F1 ──┘
    let (c1_oid, f1_oid) = {
        let rr = Repository::open_bare(&remote_path).unwrap();
        let root_oid = rr
            .find_branch("main", BranchType::Local)
            .unwrap()
            .get()
            .target()
            .unwrap();
        let root = rr.find_commit(root_oid).unwrap();

        // C1: adds main.txt
        let mut b = rr.treebuilder(Some(&root.tree().unwrap())).unwrap();
        b.insert("main.txt", rr.blob(b"main").unwrap(), 0o100644)
            .unwrap();
        let c1_tree = rr.find_tree(b.write().unwrap()).unwrap();
        let c1_oid = rr
            .commit(
                Some("refs/heads/main"),
                &sig,
                &sig,
                "C1",
                &c1_tree,
                &[&root],
            )
            .unwrap();
        let c1 = rr.find_commit(c1_oid).unwrap();

        // F1: adds feature.txt (forked from root, before C1)
        let mut b = rr.treebuilder(Some(&root.tree().unwrap())).unwrap();
        b.insert("feature.txt", rr.blob(b"feat").unwrap(), 0o100644)
            .unwrap();
        let f1_tree = rr.find_tree(b.write().unwrap()).unwrap();
        let f1_oid = rr
            .commit(None, &sig, &sig, "F1", &f1_tree, &[&root])
            .unwrap();
        let f1 = rr.find_commit(f1_oid).unwrap();

        // merge_up: normal merge of F1 into C1
        let mut b = rr.treebuilder(Some(&c1_tree)).unwrap();
        b.insert("feature.txt", rr.blob(b"feat").unwrap(), 0o100644)
            .unwrap();
        let mt = rr.find_tree(b.write().unwrap()).unwrap();
        let mu_oid = rr
            .commit(None, &sig, &sig, "Merge F1", &mt, &[&c1, &f1])
            .unwrap();
        rr.reference("refs/heads/main", mu_oid, true, "merge")
            .unwrap();

        // C2: post-merge work — modifies feature.txt so that replaying
        // F1 (which writes "feat") on top of C2 (which has "feat v2")
        // would CONFLICT without the fix.
        let mu = rr.find_commit(mu_oid).unwrap();
        let mut b = rr.treebuilder(Some(&mu.tree().unwrap())).unwrap();
        b.insert("feature.txt", rr.blob(b"feat v2").unwrap(), 0o100644)
            .unwrap();
        let c2_tree = rr.find_tree(b.write().unwrap()).unwrap();
        rr.commit(Some("refs/heads/main"), &sig, &sig, "C2", &c2_tree, &[&mu])
            .unwrap();

        (c1_oid, f1_oid)
    };

    test_repo
        .repo
        .find_remote("origin")
        .unwrap()
        .fetch(&["main"], None, None)
        .unwrap();

    let c1 = test_repo.repo.find_commit(c1_oid).unwrap();
    let f1 = test_repo.repo.find_commit(f1_oid).unwrap();

    test_repo
        .repo
        .reference("refs/heads/integration", c1_oid, true, "to C1")
        .unwrap();

    // Create INVERTED merge on integration: F1 (1st) + C1 (2nd)
    let mut b = test_repo
        .repo
        .treebuilder(Some(&c1.tree().unwrap()))
        .unwrap();
    b.insert(
        "feature.txt",
        test_repo.repo.blob(b"feat").unwrap(),
        0o100644,
    )
    .unwrap();
    let mt = test_repo.repo.find_tree(b.write().unwrap()).unwrap();
    let merge_oid = test_repo
        .repo
        .commit(
            None,
            &sig,
            &sig,
            "Merge main into feature",
            &mt,
            &[&f1, &c1],
        )
        .unwrap();

    test_repo
        .repo
        .reference("refs/heads/integration", merge_oid, true, "merge")
        .unwrap();
    test_repo.repo.set_head("refs/heads/integration").unwrap();
    test_repo
        .repo
        .checkout_head(Some(git2::build::CheckoutBuilder::new().force()))
        .unwrap();

    let head = test_repo.repo.head().unwrap().peel_to_commit().unwrap();
    assert_eq!(head.parent_count(), 2);
    assert_eq!(head.parent_id(0).unwrap(), f1_oid);

    test_repo.add_remote_commits(&["C3"]);

    // Run update — should succeed and flatten (no conflicts)
    let result = test_repo.in_dir(|| super::run(None, false));
    assert!(
        result.is_ok(),
        "update should handle inverted-parent merges: {:?}",
        result.err()
    );

    // Verify the rebase fully completed (not paused on conflicts)
    let git_dir = test_repo.repo.path().to_path_buf();
    assert!(
        !crate::git::rebase_is_in_progress(&git_dir),
        "rebase should not be in progress — expected clean completion, not conflict pause"
    );

    // HEAD should be linear (redundant merge dropped)
    let new_head = test_repo.repo.head().unwrap().peel_to_commit().unwrap();
    assert_eq!(
        new_head.parent_count(),
        1,
        "HEAD should be linear after update (redundant merge dropped)"
    );
}

/// When a woven branch lands upstream as a fast-forward, `origin/main` ends up
/// pointing at that branch's own tip — a commit that is a *second* parent on
/// the integration line, not part of the first-parent line. The weave must
/// still find the real base and keep every other branch section.
///
/// Integration topology (before update):
///
/// ```text
/// *   Merge branch 'feature-b'   <- HEAD
/// |\
/// | * B1                         <- feature-b, and now origin/main
/// * |   Merge branch 'feature-a'
/// |\ \
/// | |/
/// | * A2                         <- feature-a
/// | * A1
/// |/
/// * Initial
/// ```
///
/// feature-b is fully upstream and should be unwoven, but feature-a must stay
/// woven with both of its commits.
#[test]
fn update_keeps_other_branches_when_one_lands_upstream() {
    let test_repo = TestRepo::new_with_remote();

    let base_oid = test_repo.head_oid();
    test_repo.create_branch_at_commit("feature-a", base_oid);
    test_repo.switch_branch("feature-a");
    test_repo.commit("A1", "a1.txt");
    test_repo.commit("A2", "a2.txt");

    test_repo.create_branch_at_commit("feature-b", base_oid);
    test_repo.switch_branch("feature-b");
    test_repo.commit("B1", "b1.txt");

    test_repo.switch_branch("integration");
    test_repo.merge_no_ff("feature-a");
    test_repo.merge_no_ff("feature-b");

    test_repo.push_branch_to_remote_main("feature-b");

    let result = test_repo.in_dir(|| super::run(None, true));
    assert!(result.is_ok(), "update failed: {:?}", result.err());

    let repo = &test_repo.repo;
    let head = repo.head().unwrap().peel_to_commit().unwrap();

    assert_eq!(
        head.parent_count(),
        2,
        "HEAD should still be the merge of feature-a, got `{}`",
        head.summary().ok().flatten().unwrap_or("")
    );

    let feature_a = repo
        .find_branch("feature-a", BranchType::Local)
        .unwrap()
        .get()
        .target()
        .unwrap();
    assert_eq!(
        head.parent_id(1).unwrap(),
        feature_a,
        "feature-a should still be woven into integration"
    );

    let a2 = repo.find_commit(feature_a).unwrap();
    assert_eq!(a2.summary().unwrap().unwrap(), "A2");
    let a1 = a2.parent(0).unwrap();
    assert_eq!(a1.summary().unwrap().unwrap(), "A1");
    assert_eq!(
        a1.parent_id(0).unwrap(),
        test_repo.find_remote_branch_target("origin/main"),
        "feature-a should be rebased onto the new upstream tip"
    );
}

/// A stacked inner branch lands upstream: `feature-a` (A1) is woven through
/// `feature-b` (A1, B1) built on top of it. Once A1 is upstream, feature-a has
/// no commits left: it must be removed, not moved onto B1.
#[test]
fn update_removes_inner_branch_merged_upstream() {
    let test_repo = TestRepo::new_with_remote();

    let base_oid = test_repo.head_oid();
    test_repo.create_branch_at_commit("feature-a", base_oid);
    test_repo.switch_branch("feature-a");
    test_repo.commit("A1", "a1.txt");

    test_repo.create_branch_at_commit("feature-b", test_repo.head_oid());
    test_repo.switch_branch("feature-b");
    test_repo.commit("B1", "b1.txt");

    test_repo.switch_branch("integration");
    test_repo.merge_no_ff("feature-b");

    test_repo.push_branch_to_remote_main("feature-a");

    let result = test_repo.in_dir(|| super::run(None, true));
    assert!(result.is_ok(), "update failed: {:?}", result.err());

    let repo = &test_repo.repo;
    assert!(
        repo.find_branch("feature-a", BranchType::Local).is_err(),
        "feature-a is fully merged upstream and should be removed"
    );

    let head = repo.head().unwrap().peel_to_commit().unwrap();
    assert_eq!(head.parent_count(), 2, "HEAD should still merge feature-b");
    let feature_b = repo
        .find_branch("feature-b", BranchType::Local)
        .unwrap()
        .get()
        .target()
        .unwrap();
    assert_eq!(head.parent_id(1).unwrap(), feature_b);

    let b1 = repo.find_commit(feature_b).unwrap();
    assert_eq!(b1.summary().unwrap().unwrap(), "B1");
    assert_eq!(
        b1.parent_id(0).unwrap(),
        test_repo.find_remote_branch_target("origin/main")
    );

    assert!(
        test_repo.branch_exists("main"),
        "local main must not be treated as a merged branch"
    );
}

/// The usual end of a pull request: the branch is merged upstream and its
/// remote branch deleted. It is fully merged and gone at once, and must be
/// listed and removed once.
#[test]
fn update_removes_branch_both_merged_and_gone() {
    let test_repo = TestRepo::new_with_remote();
    let remote_path = test_repo.remote_path().unwrap();
    let workdir = test_repo.workdir();

    let base_oid = test_repo.head_oid();
    test_repo.create_branch_at_commit("feature-a", base_oid);
    test_repo.switch_branch("feature-a");
    test_repo.commit("A1", "a1.txt");
    crate::git::run_git(&workdir, &["push", "-u", "origin", "feature-a"]).unwrap();

    test_repo.switch_branch("integration");
    test_repo.merge_no_ff("feature-a");

    test_repo.push_branch_to_remote_main("feature-a");
    {
        let remote_repo = Repository::open_bare(&remote_path).unwrap();
        let mut branch = remote_repo
            .find_branch("feature-a", BranchType::Local)
            .unwrap();
        branch.delete().unwrap();
    }

    let result = test_repo.in_dir(|| super::run(None, true));
    assert!(result.is_ok(), "update failed: {:?}", result.err());
    assert!(
        !test_repo.branch_exists("feature-a"),
        "feature-a is merged and gone: it should be removed"
    );
}

/// Both stacked branches land upstream: `feature-a` (A1) and `feature-b`
/// (A1, B1), with the upstream now at B1. The merge base with the upstream is
/// B1, so feature-a's tip sits below it and the weave never sees the branch:
/// only ancestry finds it.
#[test]
fn update_removes_stacked_branches_merged_upstream() {
    let test_repo = TestRepo::new_with_remote();

    let base_oid = test_repo.head_oid();
    test_repo.create_branch_at_commit("feature-a", base_oid);
    test_repo.switch_branch("feature-a");
    test_repo.commit("A1", "a1.txt");

    test_repo.create_branch_at_commit("feature-b", test_repo.head_oid());
    test_repo.switch_branch("feature-b");
    test_repo.commit("B1", "b1.txt");

    test_repo.switch_branch("integration");
    test_repo.merge_no_ff("feature-b");

    test_repo.push_branch_to_remote_main("feature-b");

    let result = test_repo.in_dir(|| super::run(None, true));
    assert!(result.is_ok(), "update failed: {:?}", result.err());

    for name in ["feature-a", "feature-b"] {
        assert!(
            test_repo.repo.find_branch(name, BranchType::Local).is_err(),
            "{name} is fully merged upstream and should be removed"
        );
    }
    assert!(test_repo.branch_exists("main"));
    assert_eq!(
        test_repo.head_oid(),
        test_repo.find_remote_branch_target("origin/main")
    );
}

/// Branches sitting in upstream history below the integration branch's base
/// (a stale local `main`, an old tag-like branch) are contained by the new
/// upstream too, but they were never loom's to remove.
#[test]
fn update_keeps_branches_below_the_base() {
    let test_repo = TestRepo::new_with_remote();
    let initial_oid = test_repo.head_oid();

    let x_oid = test_repo.add_remote_commits(&["X"]);
    test_repo.fetch_remote();
    test_repo.reset_hard(x_oid);
    test_repo.create_branch_at_commit("stale", initial_oid);
    test_repo.create_branch_at_commit("at-base", x_oid);

    test_repo.create_branch_at_commit("feature", x_oid);
    test_repo.switch_branch("feature");
    test_repo.commit("F1", "f1.txt");
    test_repo.switch_branch("integration");
    test_repo.merge_no_ff("feature");

    test_repo.add_remote_commits(&["Y"]);

    let result = test_repo.in_dir(|| super::run(None, true));
    assert!(result.is_ok(), "update failed: {:?}", result.err());

    for name in ["stale", "at-base", "main", "feature"] {
        assert!(test_repo.branch_exists(name), "{name} must survive update");
    }
}

/// `story` was started from a local `main` (X) newer than the integration
/// base, so X sits inside the woven section, above the base, and the upstream
/// contains it: `main` met every "fully merged" test and was deleted.
///
/// ```text
/// integration: Initial ── merge
///                │          │
///                X(main) ── S1(story)
/// ```
#[test]
fn update_keeps_main_inside_a_section() {
    let test_repo = TestRepo::new_with_remote();

    let x_oid = test_repo.add_remote_commits(&["X"]);
    test_repo.fetch_remote();
    test_repo
        .repo
        .branch("main", &test_repo.find_commit(x_oid), true)
        .unwrap();

    test_repo.create_branch_at_commit("story", x_oid);
    test_repo.switch_branch("story");
    test_repo.commit("S1", "s1.txt");
    test_repo.switch_branch("integration");
    test_repo.merge_no_ff("story");

    test_repo.add_remote_commits(&["Y"]);

    let result = test_repo.in_dir(|| super::run(None, true));
    assert!(result.is_ok(), "update failed: {:?}", result.err());

    for name in ["main", "story"] {
        assert!(test_repo.branch_exists(name), "{name} must survive update");
    }
}

/// Same shape on a remote named `team/fork`: cut at its first `/`, the
/// upstream's branch read `fork/main`, so `main` was deleted (#442).
#[test]
fn update_keeps_main_inside_a_section_on_a_remote_with_a_slash() {
    let test_repo = TestRepo::new_with_remote();

    let x_oid = test_repo.add_remote_commits(&["X"]);
    test_repo.fetch_remote();
    test_repo
        .repo
        .branch("main", &test_repo.find_commit(x_oid), true)
        .unwrap();

    test_repo.create_branch_at_commit("story", x_oid);
    test_repo.switch_branch("story");
    test_repo.commit("S1", "s1.txt");
    test_repo.switch_branch("integration");
    test_repo.merge_no_ff("story");

    test_repo.add_remote_commits(&["Y"]);
    crate::git::run_git(
        &test_repo.workdir(),
        &["remote", "rename", "origin", "team/fork"],
    )
    .unwrap();

    let result = test_repo.in_dir(|| super::run(None, true));
    assert!(result.is_ok(), "update failed: {:?}", result.err());

    for name in ["main", "story"] {
        assert!(test_repo.branch_exists(name), "{name} must survive update");
    }
}

/// An integration branch tracking a local `main`: the upstream's label has no
/// `/`, so its branch read empty and `main` itself was deleted (#442).
///
/// ```text
/// integration: Initial ── merge
///                │          │
///                X(main) ── S1(story)
/// ```
#[test]
fn update_keeps_a_local_upstream_inside_a_section() {
    let test_repo = TestRepo::new_with_remote();

    test_repo.switch_branch("main");
    let x_oid = test_repo.commit("X", "x.txt");
    test_repo.switch_branch("integration");
    crate::git::run_git(
        &test_repo.workdir(),
        &["branch", "-u", "main", "integration"],
    )
    .unwrap();

    test_repo.create_branch_at_commit("story", x_oid);
    test_repo.switch_branch("story");
    test_repo.commit("S1", "s1.txt");
    test_repo.switch_branch("integration");
    test_repo.merge_no_ff("story");

    let result = test_repo.in_dir(|| super::run(None, true));
    assert!(result.is_ok(), "update failed: {:?}", result.err());

    for name in ["main", "story"] {
        assert!(test_repo.branch_exists(name), "{name} must survive update");
    }
}

/// Same shape, but X is a local `main` commit (untracked, so the weave makes
/// it a section) that the upstream cherry-picks: the filtered-out path, not
/// ancestry, empties `main`.
#[test]
fn update_keeps_main_whose_section_landed_as_a_cherry_pick() {
    let test_repo = TestRepo::new_with_remote();

    let base_oid = test_repo.head_oid();
    test_repo.switch_branch("main");
    test_repo
        .repo
        .find_branch("main", BranchType::Local)
        .unwrap()
        .set_upstream(None)
        .unwrap();
    let x_oid = test_repo.commit("X", "x.txt");

    test_repo.create_branch_at_commit("story", x_oid);
    test_repo.switch_branch("story");
    test_repo.commit("S1", "s1.txt");
    test_repo.switch_branch("integration");
    assert_eq!(test_repo.head_oid(), base_oid);
    test_repo.merge_no_ff("story");

    test_repo.cherry_pick_to_remote(x_oid, "X");

    let result = test_repo.in_dir(|| super::run(None, true));
    assert!(result.is_ok(), "update failed: {:?}", result.err());

    for name in ["main", "story"] {
        assert!(test_repo.branch_exists(name), "{name} must survive update");
    }
}

/// `update` can fail before its rebase ever starts — here because a woven
/// branch is checked out in another worktree. The state file it saved just
/// beforehand must still be removed: left behind, it blocks every later loom
/// command with a "paused" message for an operation that never began.
#[test]
fn update_removes_its_state_when_the_rebase_never_starts() {
    let test_repo = TestRepo::new_with_remote();
    let merge_base_oid = test_repo.head_oid();

    test_repo.create_branch_at_commit("feature-a", merge_base_oid);
    test_repo.switch_branch("feature-a");
    test_repo.commit("Feature A work", "feature-a.txt");
    test_repo.switch_branch("integration");
    test_repo.merge_no_ff("feature-a");

    test_repo.add_remote_commits(&["Remote work"]);

    let wt = test_repo.workdir().parent().unwrap().join("wt");
    crate::git::run_git(
        &test_repo.workdir(),
        &["worktree", "add", wt.to_str().unwrap(), "feature-a"],
    )
    .unwrap();

    let err = test_repo
        .in_dir(|| super::run(None, false))
        .expect_err("the rebase cannot run with feature-a checked out elsewhere");
    assert!(err.to_string().contains("feature-a"), "{err}");

    assert!(
        !crate::core::transaction::state_path(test_repo.repo.path()).exists(),
        "no rebase ever started, so the state file must not be left behind"
    );
    assert!(!crate::git::rebase_is_in_progress(test_repo.repo.path()));
}

/// Regression: the autostash replay unstages a staged *modification*, so an
/// update that succeeded has to put the index back too.
#[test]
fn update_keeps_staging_on_success() {
    let t = TestRepo::new_with_remote();
    t.commit("Local", "local.txt");
    t.add_remote_commits(&["Upstream"]);
    t.write_file("local.txt", "staged edit\n");
    t.write_file("brand-new.txt", "new\n");
    t.stage_files(&["local.txt", "brand-new.txt"]);
    let before = t.status_porcelain();

    t.in_dir(|| crate::update::run(None, true)).unwrap();

    assert_eq!(t.status_porcelain(), before);
}

/// `loom continue` finishes the rebase, so it owns the restore the `Completed`
/// arm would have done.
#[test]
fn update_keeps_staging_across_continue() {
    let t = TestRepo::new_with_remote();
    t.write_file("shared.txt", "local\n");
    t.stage_files(&["shared.txt"]);
    t.commit_staged("Local");

    // `add_remote_commits` reuses its parent's tree, so it can never conflict:
    // write a real one, so replaying `Local` has something to collide with.
    let remote = git2::Repository::open_bare(t.remote_path().unwrap()).unwrap();
    let sig = git2::Signature::now("Test", "test@test.com").unwrap();
    let parent_oid = remote
        .find_branch("main", git2::BranchType::Local)
        .unwrap()
        .get()
        .target()
        .unwrap();
    let parent = remote.find_commit(parent_oid).unwrap();
    let blob = remote.blob(b"upstream\n").unwrap();
    let mut builder = remote.treebuilder(Some(&parent.tree().unwrap())).unwrap();
    builder.insert("shared.txt", blob, 0o100644).unwrap();
    let tree_oid = builder.write().unwrap();
    let tree = remote.find_tree(tree_oid).unwrap();
    remote
        .commit(
            Some("refs/heads/main"),
            &sig,
            &sig,
            "Upstream",
            &tree,
            &[&parent],
        )
        .unwrap();

    t.write_file("bystander.txt", "bystander\n");
    t.stage_files(&["bystander.txt"]);
    t.commit_staged("Bystander");
    t.write_file("bystander.txt", "bystander\nstaged edit\n");
    t.stage_files(&["bystander.txt"]);
    let before = t.status_porcelain();

    t.in_dir(|| crate::update::run(None, true)).unwrap();
    assert!(
        crate::git::rebase_is_in_progress(t.repo.path()),
        "the upstream edit must conflict with the replayed commit"
    );

    t.write_file("shared.txt", "resolved\n");
    t.stage_files(&["shared.txt"]);
    let workdir = t.workdir();
    crate::resume::continue_cmd(&workdir, t.repo.path()).unwrap();

    assert!(!crate::git::rebase_is_in_progress(t.repo.path()));
    assert_eq!(t.status_porcelain(), before);
}

/// The question stands alone: under the TUI it is a menu, away from the log.
#[test]
fn removal_prompt_names_each_branch_and_why() {
    let names = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(
        super::removal_prompt(&names(&["feat"]), &[]),
        "Remove local branch?\n`feat`: fully merged upstream"
    );
    assert_eq!(
        super::removal_prompt(&[], &names(&["feat"])),
        "Remove local branch?\n`feat`: upstream gone"
    );
    assert_eq!(
        super::removal_prompt(&names(&["a", "b"]), &names(&["c"])),
        "Remove 3 local branches?\n`a`: fully merged upstream\n`b`: fully merged upstream\n`c`: upstream gone"
    );
    assert_eq!(
        super::removal_prompt(&[], &names(&["c", "d"])),
        "Remove 2 local branches?\n`c`: upstream gone\n`d`: upstream gone"
    );
}

struct TuiUpdate {
    test_repo: TestRepo,
    prompts: Vec<String>,
    warnings: Vec<String>,
    result: anyhow::Result<()>,
}

impl TuiUpdate {
    fn kept(&self) -> bool {
        self.test_repo
            .repo
            .find_branch("feature-a", BranchType::Local)
            .is_ok()
    }
}

/// Run `update` as the TUI does, giving every prompt `answer` (`None`
/// dismisses it): the prompts, the warnings, and the result.
fn run_under_tui(
    test_repo: &TestRepo,
    answer: Option<crate::core::ui::Answer>,
) -> (Vec<String>, Vec<String>, anyhow::Result<()>) {
    use crate::core::ui::{self, Request};

    test_repo.in_dir(|| {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::scope(|scope| {
            let worker = scope.spawn(move || {
                ui::install(tx, ui::test_words);
                let result = super::run(None, false);
                ui::uninstall();
                result
            });
            let (mut prompts, mut warnings) = (Vec::new(), Vec::new());
            for request in rx {
                match request {
                    Request::Prompt { prompt, reply, .. } => {
                        prompts.push(prompt);
                        let _ = reply.send(answer.clone());
                    }
                    Request::Message {
                        level: ui::Level::Warn,
                        text,
                    } => warnings.push(text),
                    _ => {}
                }
            }
            (prompts, warnings, worker.join().unwrap())
        })
    })
}

/// Run `update` as the TUI does, with `feature-a` fully merged upstream, and
/// give every prompt `answer` (`None` dismisses it).
fn update_under_tui(answer: Option<crate::core::ui::Answer>) -> TuiUpdate {
    let test_repo = TestRepo::new_with_remote();
    // A global `loom.pruneGoneBranches = true` would skip the question.
    test_repo
        .repo
        .config()
        .unwrap()
        .set_bool("loom.pruneGoneBranches", false)
        .unwrap();
    let merge_base_oid = test_repo.head_oid();
    test_repo.create_branch_at_commit("feature-a", merge_base_oid);
    test_repo.switch_branch("feature-a");
    let feature_oid = test_repo.commit("Feature A work", "feature-a.txt");
    test_repo.switch_branch("integration");
    test_repo.merge_no_ff("feature-a");
    test_repo.cherry_pick_to_remote(feature_oid, "Feature A work");

    let (prompts, warnings, result) = run_under_tui(&test_repo, answer);
    TuiUpdate {
        test_repo,
        prompts,
        warnings,
        result,
    }
}

/// Under the TUI the warnings land in the log, out of sight of the menu: the
/// question alone has to say what goes.
#[test]
fn update_asks_with_the_branches_named_in_the_question() {
    use crate::core::ui::Answer;

    let run = update_under_tui(Some(Answer::Bool(false)));
    assert!(run.result.is_ok(), "{:?}", run.result.err());
    assert_eq!(
        run.prompts,
        ["Remove local branch?\n`feature-a`: fully merged upstream"]
    );
    assert!(run.warnings.is_empty(), "{:?}", run.warnings);
    assert!(run.kept(), "answering no keeps the branch");

    let run = update_under_tui(Some(Answer::Bool(true)));
    assert!(run.result.is_ok(), "{:?}", run.result.err());
    assert!(!run.kept(), "answering yes removes the branch");
}

/// `Esc` on the menu used to end a landed update as `Cancelled`, which the
/// TUI takes for "nothing changed": no reload, a "cancelled" notice.
#[test]
fn dismissing_the_cleanup_question_still_succeeds() {
    let run = update_under_tui(None);
    assert_eq!(run.prompts.len(), 1);
    assert!(run.result.is_ok(), "{:?}", run.result.err());
    assert!(run.kept(), "dismissing keeps the branch");
}

/// Under the TUI git may not prompt, so a failed fetch points at credentials.
#[test]
fn a_failed_fetch_under_the_tui_hints_at_credentials() {
    use crate::core::ui;

    let test_repo = TestRepo::new_with_remote();
    test_repo
        .repo
        .remote_set_url("origin", "/nonexistent/remote.git")
        .unwrap();

    let message = test_repo.in_dir(|| {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::scope(|scope| {
            let worker = scope.spawn(move || {
                ui::install(tx, ui::test_words);
                let result = super::run(None, false);
                ui::uninstall();
                result
            });
            for _ in rx {}
            worker.join().unwrap().unwrap_err().to_string()
        })
    });
    assert!(message.starts_with("Fetch failed\n"), "{message}");
    assert!(message.contains("credentials"), "{message}");

    let outside_tui = test_repo.in_dir(|| super::run(None, false)).unwrap_err();
    assert!(!outside_tui.to_string().contains("credentials"));
}

#[test]
fn update_rebases_an_octopus_merge_onto_upstream() {
    // Git's default `--rebase-merges` kept `int1` and `feat2` on their old base
    // once upstream held `feat1`, and merged upstream into the octopus (#450).
    let (t, _) = crate::core::test_helpers::repo_with_octopus_merge();
    t.push_branch_to_remote_main("feat1");
    let upstream = t.add_remote_commits(&["Upstream change"]);

    t.in_dir(|| super::run(None, false)).unwrap();

    let head = t.head_commit();
    assert!(
        t.repo
            .graph_descendant_of(head.parent_id(0).unwrap(), upstream)
            .unwrap()
    );
    assert!(
        t.repo
            .graph_descendant_of(t.get_branch_target("feat2"), upstream)
            .unwrap()
    );
    for file in ["int1.txt", "feat1.txt", "feat2.txt"] {
        assert!(t.workdir().join(file).exists(), "{file}");
    }
}

// ── Updating a branch from its remote (Spec 010) ──

const ID_A1: &str = "Change-Id: Iaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const ID_A2: &str = "Change-Id: Ibbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const ID_A3: &str = "Change-Id: Icccccccccccccccccccccccccccccccccccccccc";

fn with_id(subject: &str, id: &str) -> String {
    format!("{subject}\n\n{id}")
}

/// Commit `file` on the remote's `branch` with real content, so the replay
/// has something to apply (`add_remote_commits` reuses the parent's tree).
fn commit_on_remote(t: &TestRepo, branch: &str, file: &str, message: &str) -> git2::Oid {
    let remote = Repository::open_bare(t.remote_path().unwrap()).unwrap();
    let sig = Signature::now("Remote", "remote@test.com").unwrap();
    let parent_oid = remote
        .find_branch(branch, BranchType::Local)
        .unwrap()
        .get()
        .target()
        .unwrap();
    let parent = remote.find_commit(parent_oid).unwrap();
    let blob = remote.blob(message.as_bytes()).unwrap();
    let mut builder = remote.treebuilder(Some(&parent.tree().unwrap())).unwrap();
    builder.insert(file, blob, 0o100644).unwrap();
    let tree = remote.find_tree(builder.write().unwrap()).unwrap();
    remote
        .commit(
            Some(&format!("refs/heads/{branch}")),
            &sig,
            &sig,
            message,
            &tree,
            &[&parent],
        )
        .unwrap()
}

/// Point the remote's `branch` at `oid`, as a force-push would.
fn reset_remote_branch(t: &TestRepo, branch: &str, oid: git2::Oid) {
    let remote = Repository::open_bare(t.remote_path().unwrap()).unwrap();
    remote
        .reference(&format!("refs/heads/{branch}"), oid, true, "test")
        .unwrap();
}

/// Merge `other` into the remote's `branch`, keeping the branch's tree.
fn merge_on_remote(t: &TestRepo, branch: &str, other: git2::Oid) -> git2::Oid {
    let remote = Repository::open_bare(t.remote_path().unwrap()).unwrap();
    let sig = Signature::now("Remote", "remote@test.com").unwrap();
    let tip = remote
        .find_branch(branch, BranchType::Local)
        .unwrap()
        .get()
        .target()
        .unwrap();
    let ours = remote.find_commit(tip).unwrap();
    let theirs = remote.find_commit(other).unwrap();
    remote
        .commit(
            Some(&format!("refs/heads/{branch}")),
            &sig,
            &sig,
            "Merge side",
            &ours.tree().unwrap(),
            &[&ours, &theirs],
        )
        .unwrap()
}

/// `feature-a` holding `A1`, pushed with tracking and woven.
fn repo_with_pushed_feature(message: &str) -> TestRepo {
    let t = TestRepo::new_with_remote();
    t.create_branch_at_commit("feature-a", t.head_oid());
    t.switch_branch("feature-a");
    t.commit(message, "a1.txt");
    crate::git::run_git(&t.workdir(), &["push", "-u", "origin", "feature-a"]).unwrap();
    t.switch_branch("integration");
    t.merge_no_ff("feature-a");
    t
}

/// Subjects of `branch`'s commits above `origin/main`, oldest first.
fn branch_subjects(t: &TestRepo, branch: &str) -> Vec<String> {
    let mut walk = t.repo.revwalk().unwrap();
    walk.push(t.get_branch_target(branch)).unwrap();
    walk.hide(t.find_remote_branch_target("origin/main"))
        .unwrap();
    walk.set_sorting(git2::Sort::TOPOLOGICAL | git2::Sort::REVERSE)
        .unwrap();
    walk.map(|oid| crate::core::repo::commit_subject(&t.find_commit(oid.unwrap())))
        .collect()
}

fn update_branch(t: &TestRepo, name: &str) -> anyhow::Result<()> {
    t.in_dir(|| super::run(Some(name.to_string()), true))
}

fn update_error(t: &TestRepo, name: &str) -> String {
    update_branch(t, name).unwrap_err().to_string()
}

/// The remote amended `A1` and added `A2` while upstream moved on: the branch
/// takes that version, rebased onto the new upstream with the rest.
#[test]
fn update_takes_the_remote_version_of_a_branch() {
    let t = repo_with_pushed_feature(&with_id("A1", ID_A1));
    reset_remote_branch(&t, "feature-a", t.find_remote_branch_target("origin/main"));
    commit_on_remote(&t, "feature-a", "a1.txt", &with_id("A1 amended", ID_A1));
    let remote_tip = commit_on_remote(&t, "feature-a", "a2.txt", &with_id("A2", ID_A2));
    let upstream = t.add_remote_commits(&["Upstream"]);

    update_branch(&t, "feature-a").unwrap();

    assert_eq!(branch_subjects(&t, "feature-a"), ["A1 amended", "A2"]);
    assert_eq!(t.read_file("a1.txt"), with_id("A1 amended", ID_A1));
    let tip = t.get_branch_target("feature-a");
    assert_ne!(tip, remote_tip, "replayed onto the new upstream");
    assert!(t.repo.graph_descendant_of(tip, upstream).unwrap());
    let head = t.head_commit();
    assert_eq!(head.parent_count(), 2, "the merge is kept");
    assert_eq!(head.parent_id(1).unwrap(), tip);
    t.assert_working_tree_clean();
}

/// Whatever the local branch had and the remote lacks goes: `A2` was never
/// pushed, `A3` is the remote's.
#[test]
fn update_replaces_local_commits_the_remote_lacks() {
    let t = repo_with_pushed_feature(&with_id("A1", ID_A1));
    let base = t.find_remote_branch_target("origin/main");
    t.switch_branch("feature-a");
    t.commit(&with_id("A2", ID_A2), "a2.txt");
    t.switch_branch("integration");
    t.reset_hard(base);
    t.merge_no_ff("feature-a");
    commit_on_remote(&t, "feature-a", "a3.txt", &with_id("A3", ID_A3));

    update_branch(&t, "feature-a").unwrap();

    assert_eq!(branch_subjects(&t, "feature-a"), ["A1", "A3"]);
    assert!(!t.workdir().join("a2.txt").exists());
}

/// `feature-a` tracking `mirror`, a second name for `origin` that neither
/// fetch of `update` covers, so `commit_on_remote` leaves its ref stale.
fn repo_tracking_a_mirror() -> TestRepo {
    let t = repo_with_pushed_feature(&with_id("A1", ID_A1));
    let url = t.remote_path().unwrap();
    t.repo.remote("mirror", url.to_str().unwrap()).unwrap();
    let workdir = t.workdir();
    crate::git::run_git(&workdir, &["fetch", "mirror"]).unwrap();
    crate::git::run_git(
        &workdir,
        &["branch", "--set-upstream-to=mirror/feature-a", "feature-a"],
    )
    .unwrap();
    t
}

/// A stale tracking ref was taken as the remote version, dropping `A2`.
#[test]
fn update_fetches_a_branch_tracking_another_remote() {
    let t = repo_tracking_a_mirror();
    commit_on_remote(&t, "feature-a", "a2.txt", &with_id("A2", ID_A2));

    update_branch(&t, "feature-a").unwrap();

    assert_eq!(branch_subjects(&t, "feature-a"), ["A1", "A2"]);
}

#[test]
fn update_refuses_a_branch_whose_remote_cannot_be_fetched() {
    let t = repo_tracking_a_mirror();
    Repository::open_bare(t.remote_path().unwrap())
        .unwrap()
        .find_branch("feature-a", BranchType::Local)
        .unwrap()
        .delete()
        .unwrap();
    let tip = t.get_branch_target("feature-a");

    assert_eq!(
        update_error(&t, "feature-a"),
        "Could not fetch `mirror/feature-a`"
    );
    assert_eq!(t.get_branch_target("feature-a"), tip);
}

#[test]
fn update_without_a_branch_leaves_every_branch_alone() {
    let t = repo_with_pushed_feature(&with_id("A1", ID_A1));
    commit_on_remote(&t, "feature-a", "a2.txt", &with_id("A2", ID_A2));
    let tip = t.get_branch_target("feature-a");

    t.in_dir(|| super::run(None, true)).unwrap();

    assert_eq!(t.get_branch_target("feature-a"), tip);
}

#[test]
fn update_reports_a_branch_already_at_its_remote_tip() {
    let t = repo_with_pushed_feature(&with_id("A1", ID_A1));
    let tip = t.get_branch_target("feature-a");

    update_branch(&t, "feature-a").unwrap();

    assert_eq!(t.get_branch_target("feature-a"), tip);
}

/// The remote version landed upstream whole, an amended `A1` fast-forwarded:
/// nothing is left to replay, and the branch is fully merged.
#[test]
fn update_removes_a_branch_whose_remote_version_is_all_upstream() {
    let t = repo_with_pushed_feature(&with_id("A1", ID_A1));
    reset_remote_branch(&t, "feature-a", t.find_remote_branch_target("origin/main"));
    let amended = commit_on_remote(&t, "feature-a", "a1.txt", &with_id("A1 amended", ID_A1));
    reset_remote_branch(&t, "main", amended);

    update_branch(&t, "feature-a").unwrap();

    assert!(!t.branch_exists("feature-a"));
    assert_eq!(t.head_commit().parent_count(), 1);
    assert_eq!(t.read_file("a1.txt"), with_id("A1 amended", ID_A1));
}

/// `A1` is in HEAD's history and in the replaced section by the same hash,
/// and both it and the remote's `A2` were cherry-picked upstream: each
/// `git cherry` run reports `A1`, and dropping it twice used to panic.
#[test]
fn update_drops_a_replaced_commit_cherry_picked_upstream_once() {
    let t = repo_with_pushed_feature(&with_id("A1", ID_A1));
    let a2 = commit_on_remote(&t, "feature-a", "a2.txt", &with_id("A2", ID_A2));
    t.repo
        .find_remote("origin")
        .unwrap()
        .fetch(&["feature-a"], None, None)
        .unwrap();
    t.cherry_pick_to_remote(t.get_branch_target("feature-a"), "A1 picked upstream");
    t.cherry_pick_to_remote(a2, "A2 picked upstream");

    update_branch(&t, "feature-a").unwrap();

    assert!(!t.branch_exists("feature-a"), "fully merged, so removed");
    assert_eq!(t.head_commit().parent_count(), 1);
    for file in ["a1.txt", "a2.txt"] {
        assert!(t.workdir().join(file).exists(), "{file}");
    }
}

#[test]
fn update_takes_a_remote_version_across_continue() {
    let t = repo_with_pushed_feature(&with_id("A1", ID_A1));
    // Upstream and the remote's `A2` both add `shared.txt`: the replay conflicts.
    commit_on_remote(&t, "main", "shared.txt", "Upstream");
    commit_on_remote(&t, "feature-a", "shared.txt", &with_id("A2", ID_A2));

    update_branch(&t, "feature-a").unwrap();
    assert!(crate::git::rebase_is_in_progress(t.repo.path()));

    t.write_file("shared.txt", "resolved\n");
    t.stage_files(&["shared.txt"]);
    crate::resume::continue_cmd(&t.workdir(), t.repo.path()).unwrap();

    assert!(!crate::git::rebase_is_in_progress(t.repo.path()));
    assert_eq!(branch_subjects(&t, "feature-a"), ["A1", "A2"]);
    assert_eq!(t.read_file("shared.txt"), "resolved\n");
}

#[test]
fn update_aborts_a_remote_version_back_to_the_old_tip() {
    let t = repo_with_pushed_feature(&with_id("A1", ID_A1));
    commit_on_remote(&t, "main", "shared.txt", "Upstream");
    commit_on_remote(&t, "feature-a", "shared.txt", &with_id("A2", ID_A2));
    let (head, tip) = (t.head_oid(), t.get_branch_target("feature-a"));

    update_branch(&t, "feature-a").unwrap();
    assert!(crate::git::rebase_is_in_progress(t.repo.path()));
    crate::resume::abort_cmd(&t.workdir(), t.repo.path()).unwrap();

    assert!(!crate::git::rebase_is_in_progress(t.repo.path()));
    assert_eq!(t.head_oid(), head);
    assert_eq!(t.get_branch_target("feature-a"), tip);
    t.assert_working_tree_clean();
}

#[test]
fn update_refuses_a_branch_sharing_its_commits() {
    let t = repo_with_pushed_feature(&with_id("A1", ID_A1));
    t.create_branch_at_commit("feature-b", t.get_branch_target("feature-a"));
    commit_on_remote(&t, "feature-a", "a2.txt", &with_id("A2", ID_A2));

    assert_eq!(
        update_error(&t, "feature-a"),
        "Cannot update `feature-a`: it shares commits with branch `feature-b`"
    );
    assert_eq!(branch_subjects(&t, "feature-a"), ["A1"]);
}

#[test]
fn update_refuses_an_inner_branch() {
    let t = TestRepo::new_with_remote();
    t.create_branch_at_commit("feature-a", t.head_oid());
    t.switch_branch("feature-a");
    t.commit(&with_id("A1", ID_A1), "a1.txt");
    crate::git::run_git(&t.workdir(), &["push", "-u", "origin", "feature-a"]).unwrap();
    t.create_branch_at_commit("feature-b", t.get_branch_target("feature-a"));
    t.switch_branch("feature-b");
    t.commit(&with_id("B1", ID_A3), "b1.txt");
    t.switch_branch("integration");
    t.merge_no_ff("feature-b");
    commit_on_remote(&t, "feature-a", "a2.txt", &with_id("A2", ID_A2));

    assert_eq!(
        update_error(&t, "feature-a"),
        "Cannot update `feature-a`: branch `feature-b` is stacked on it"
    );
    assert_eq!(branch_subjects(&t, "feature-a"), ["A1"]);
}

#[test]
fn update_refuses_a_remote_carrying_a_merge() {
    let t = repo_with_pushed_feature(&with_id("A1", ID_A1));
    reset_remote_branch(&t, "side", t.find_remote_branch_target("origin/main"));
    let side = commit_on_remote(&t, "side", "side.txt", &with_id("Side", ID_A2));
    merge_on_remote(&t, "feature-a", side);

    assert_eq!(
        update_error(&t, "feature-a"),
        "Cannot update `feature-a`: `origin/feature-a` carries a merge commit"
    );
    assert_eq!(branch_subjects(&t, "feature-a"), ["A1"]);
}

#[test]
fn update_refuses_a_branch_without_an_upstream() {
    let t = TestRepo::new_with_remote();
    t.create_branch_at_commit("feature-a", t.head_oid());
    t.switch_branch("feature-a");
    t.commit(&with_id("A1", ID_A1), "a1.txt");
    t.switch_branch("integration");
    t.merge_no_ff("feature-a");

    let error = update_error(&t, "feature-a");
    assert!(
        error.starts_with("Branch `feature-a` has no upstream branch"),
        "{error}"
    );
}

/// `part2` tracks `part1`, a local branch: a stack, not a publication.
#[test]
fn update_refuses_a_branch_tracking_a_local_branch() {
    let t = TestRepo::new_with_remote();
    t.create_branch_at_commit("part1", t.head_oid());
    t.switch_branch("part1");
    t.commit(&with_id("P1", ID_A1), "p1.txt");
    t.create_branch_at_commit("part2", t.get_branch_target("part1"));
    t.commit(&with_id("P2", ID_A2), "p2.txt");
    crate::git::run_git(
        &t.workdir(),
        &["branch", "--set-upstream-to=part1", "part2"],
    )
    .unwrap();
    t.switch_branch("integration");
    t.merge_no_ff("part2");

    assert_eq!(
        update_error(&t, "part2"),
        "Branch `part2` tracks a local branch, which no fetch updates"
    );
}

/// An empty branch at the base has no section to replace.
#[test]
fn update_refuses_a_branch_that_is_not_woven() {
    let t = TestRepo::new_with_remote();
    t.create_branch_at_commit("feature-a", t.head_oid());
    crate::git::run_git(&t.workdir(), &["push", "-u", "origin", "feature-a"]).unwrap();
    commit_on_remote(&t, "feature-a", "a1.txt", &with_id("A1", ID_A1));

    let error = update_error(&t, "feature-a");
    assert!(
        error.starts_with("Branch `feature-a` is not woven into the integration branch"),
        "{error}"
    );
}

/// The up-to-date report used to come before the checks, so this one passed.
#[test]
fn update_refuses_a_branch_that_is_not_woven_at_its_remote_tip() {
    let t = TestRepo::new_with_remote();
    t.create_branch_at_commit("feature-a", t.head_oid());
    crate::git::run_git(&t.workdir(), &["push", "-u", "origin", "feature-a"]).unwrap();

    let error = update_error(&t, "feature-a");
    assert!(
        error.starts_with("Branch `feature-a` is not woven into the integration branch"),
        "{error}"
    );
}

#[test]
fn update_refuses_a_branch_whose_remote_is_gone() {
    let t = repo_with_pushed_feature(&with_id("A1", ID_A1));
    Repository::open_bare(t.remote_path().unwrap())
        .unwrap()
        .find_branch("feature-a", BranchType::Local)
        .unwrap()
        .delete()
        .unwrap();

    assert_eq!(
        update_error(&t, "feature-a"),
        "`origin/feature-a` is gone: the remote no longer has it"
    );
}

// ── Own branches stacked on a foreign branch (Spec 025) ────────────────

/// `own` (O1) stacked on foreign `theirs` (T1), merged once at `own`;
/// `theirs` tracks `origin/theirs`, at T1.
fn stacked_on_foreign() -> (TestRepo, git2::Oid) {
    let test_repo = TestRepo::new_with_remote();
    let base = test_repo.find_remote_branch_target("origin/main");
    test_repo.create_branch_at("theirs", &base.to_string());
    test_repo.switch_branch("theirs");
    let theirs_tip = test_repo.commit("T1", "t1.txt");
    test_repo
        .repo
        .reference("refs/remotes/origin/theirs", theirs_tip, true, "test")
        .unwrap();
    test_repo.set_config("branch.theirs.remote", "origin");
    test_repo.set_config("branch.theirs.merge", "refs/heads/theirs");
    test_repo.create_branch("own");
    test_repo.switch_branch("own");
    test_repo.commit("O1", "o1.txt");
    test_repo.switch_branch("integration");
    crate::core::foreign::mark(&test_repo.workdir(), "theirs").unwrap();
    test_repo.merge_no_ff("own");
    (test_repo, theirs_tip)
}

#[test]
fn refresh_moves_an_own_stack_onto_the_new_foreign_tip() {
    let (test_repo, theirs_tip) = stacked_on_foreign();
    let repo = &test_repo.repo;
    let tree = repo.find_commit(theirs_tip).unwrap().tree().unwrap();
    let sig = Signature::now("Test", "test@test.com").unwrap();
    let parent = repo.find_commit(theirs_tip).unwrap();
    let new_tip = repo
        .commit(None, &sig, &sig, "T2", &tree, &[&parent])
        .unwrap();
    repo.reference("refs/remotes/origin/theirs", new_tip, true, "test")
        .unwrap();
    let upstream = test_repo.find_remote_branch_target("origin/main");

    let mut graph = crate::core::weave::Weave::from_repo(repo).unwrap();
    let moves = super::refresh_foreign(repo, &mut graph, upstream).unwrap();

    assert_eq!(moves.len(), 1);
    assert_eq!(moves[0].old, theirs_tip.to_string());
    assert_eq!(moves[0].new, new_tip.to_string());
    let todo = graph.to_todo();
    assert!(todo.contains(&format!("reset {new_tip}\npick")), "{todo}");
    assert!(!todo.contains("refs/heads/theirs"), "{todo}");
}

#[test]
fn refresh_moves_an_own_stack_to_onto_when_the_foreign_remote_is_gone() {
    let (test_repo, theirs_tip) = stacked_on_foreign();
    let repo = &test_repo.repo;
    repo.find_reference("refs/remotes/origin/theirs")
        .unwrap()
        .delete()
        .unwrap();
    let upstream = test_repo.find_remote_branch_target("origin/main");

    let mut graph = crate::core::weave::Weave::from_repo(repo).unwrap();
    let moves = super::refresh_foreign(repo, &mut graph, upstream).unwrap();

    assert!(moves.is_empty());
    let todo = graph.to_todo();
    assert!(todo.contains("reset onto\npick"), "{todo}");
    assert!(!todo.contains(&theirs_tip.to_string()), "{todo}");
    assert!(todo.contains("Merge branch 'own'"), "{todo}");
}

#[test]
fn filtering_a_landed_foreign_branch_moves_the_own_stack_to_onto() {
    let (test_repo, theirs_tip) = stacked_on_foreign();
    let repo = &test_repo.repo;
    // The upstream took the foreign branch as is.
    repo.reference("refs/remotes/origin/main", theirs_tip, true, "test")
        .unwrap();

    let mut graph = crate::core::weave::Weave::from_repo(repo).unwrap();
    let emptied = graph
        .filter_upstream_commits(repo, &test_repo.workdir(), theirs_tip)
        .unwrap();

    assert_eq!(emptied, vec!["theirs".to_string()]);
    let todo = graph.to_todo();
    assert!(todo.contains("reset onto\npick"), "{todo}");
    assert!(todo.contains("update-ref refs/heads/own"), "{todo}");
}

#[test]
fn foreign_remotes_lists_each_remote_not_yet_fetched_once() {
    let test_repo = TestRepo::new_with_remote();
    for (name, remote, foreign) in [
        ("a", "colleague", true),
        ("b", "colleague", true),
        ("c", "origin", true),
        ("d", ".", true),
        ("own", "other", false),
    ] {
        test_repo.create_branch(name);
        test_repo.set_config(&format!("branch.{name}.remote"), remote);
        test_repo.set_config(
            &format!("branch.{name}.merge"),
            &format!("refs/heads/{name}"),
        );
        if foreign {
            crate::core::foreign::mark(&test_repo.workdir(), name).unwrap();
        }
    }

    assert_eq!(
        super::foreign_remotes(&test_repo.repo, &["origin"]),
        vec!["colleague".to_string()]
    );
}

/// A co-located own ref follows the foreign tip, so it stays in the weave
/// and `commit -b` can still target it.
#[test]
fn refresh_moves_an_own_ref_co_located_with_the_foreign_tip() {
    let test_repo = TestRepo::new_with_remote();
    let base = test_repo.find_remote_branch_target("origin/main");
    test_repo.create_branch_at("theirs", &base.to_string());
    test_repo.switch_branch("theirs");
    let theirs_tip = test_repo.commit("T1", "t1.txt");
    let new_tip = test_repo.commit("T2", "t2.txt");
    test_repo
        .repo
        .reference("refs/heads/theirs", theirs_tip, true, "test")
        .unwrap();
    test_repo
        .repo
        .reference("refs/remotes/origin/theirs", new_tip, true, "test")
        .unwrap();
    test_repo.set_config("branch.theirs.remote", "origin");
    test_repo.set_config("branch.theirs.merge", "refs/heads/theirs");
    test_repo.switch_branch("integration");
    test_repo.create_branch_at("mine", &theirs_tip.to_string());
    crate::core::foreign::mark(&test_repo.workdir(), "theirs").unwrap();
    test_repo.merge_no_ff("theirs");
    let repo = &test_repo.repo;

    let mut graph = crate::core::weave::Weave::from_repo(repo).unwrap();
    let moves = super::refresh_foreign(repo, &mut graph, base).unwrap();

    assert_eq!(moves.len(), 1);
    let todo = graph.to_todo();
    assert!(
        todo.contains(&format!("reset {new_tip}\nupdate-ref refs/heads/mine\n")),
        "{todo}"
    );
    assert!(!todo.contains("refs/heads/theirs"), "{todo}");
}

/// The colleague's amended branch lands while the local foreign ref holds a
/// commit of its own: the section goes as merged, and `update -y` keeps the
/// ref holding the only copy of that commit.
#[test]
fn update_keeps_a_foreign_ref_whose_local_tip_did_not_land() {
    let test_repo = TestRepo::new_with_remote();
    let workdir = test_repo.workdir();
    let base = test_repo.find_remote_branch_target("origin/main");
    test_repo.create_branch_at("theirs", &base.to_string());
    test_repo.switch_branch("theirs");
    let published = test_repo.commit("T1", "t1.txt");
    crate::git::run_git(&workdir, &["push", "-q", "-u", "origin", "theirs"]).unwrap();
    let local = test_repo.commit("Local only", "local.txt");
    test_repo.switch_branch("integration");
    crate::core::foreign::mark(&workdir, "theirs").unwrap();
    test_repo.merge_no_ff("theirs");
    // The colleague amends T1 and lands it; the remote branch stays.
    let repo = &test_repo.repo;
    let sig = Signature::now("Colleague", "c@test.com").unwrap();
    let amended = repo
        .commit(
            None,
            &sig,
            &sig,
            "T1 amended",
            &repo.find_commit(published).unwrap().tree().unwrap(),
            &[&repo.find_commit(base).unwrap()],
        )
        .unwrap();
    let refspec = |dst: &str| format!("{amended}:refs/heads/{dst}");
    crate::git::run_git(
        &workdir,
        &[
            "push",
            "-q",
            "-f",
            "origin",
            &refspec("theirs"),
            &refspec("main"),
        ],
    )
    .unwrap();

    let result = test_repo.in_dir(|| super::run(None, true));

    assert!(result.is_ok(), "update failed: {:?}", result.err());
    assert_eq!(test_repo.get_branch_target("theirs"), local);
    let head = test_repo.head_oid();
    assert!(!crate::core::repo::contains(&test_repo.repo, head, local).unwrap());
}

/// `theirs` (T1, T2) woven at `woven`, its ref at `local` and its remote
/// branch at `remote`.
fn foreign_at(woven: usize, local: usize, remote: usize) -> (TestRepo, Vec<git2::Oid>) {
    let test_repo = TestRepo::new_with_remote();
    let base = test_repo.find_remote_branch_target("origin/main");
    test_repo.create_branch_at("theirs", &base.to_string());
    test_repo.switch_branch("theirs");
    let tips = vec![
        base,
        test_repo.commit("T1", "t1.txt"),
        test_repo.commit("T2", "t2.txt"),
    ];
    test_repo.set_config("branch.theirs.remote", "origin");
    test_repo.set_config("branch.theirs.merge", "refs/heads/theirs");
    test_repo.switch_branch("integration");
    crate::core::foreign::mark(&test_repo.workdir(), "theirs").unwrap();
    let repo = &test_repo.repo;
    repo.reference("refs/heads/theirs", tips[woven], true, "test")
        .unwrap();
    test_repo.merge_no_ff("theirs");
    repo.reference("refs/heads/theirs", tips[local], true, "test")
        .unwrap();
    repo.reference("refs/remotes/origin/theirs", tips[remote], true, "test")
        .unwrap();
    (test_repo, tips)
}

/// A ref the post-rebase move skipped catches up on a later update, with the
/// remote at the woven tip.
#[test]
fn refresh_fast_forwards_a_foreign_ref_left_behind() {
    let (test_repo, tips) = foreign_at(2, 1, 2);
    let repo = &test_repo.repo;

    let mut graph = crate::core::weave::Weave::from_repo(repo).unwrap();
    let moves = super::refresh_foreign(repo, &mut graph, tips[0]).unwrap();

    assert_eq!(moves.len(), 1);
    assert_eq!(moves[0].old, tips[1].to_string());
    assert_eq!(moves[0].new, tips[2].to_string());
}

/// A ref left behind follows a remote that moved on too, from where it is.
#[test]
fn refresh_moves_a_foreign_ref_left_behind_from_where_it_is() {
    let (test_repo, tips) = foreign_at(1, 0, 2);
    let repo = &test_repo.repo;

    let mut graph = crate::core::weave::Weave::from_repo(repo).unwrap();
    let moves = super::refresh_foreign(repo, &mut graph, tips[0]).unwrap();

    assert_eq!(moves.len(), 1);
    assert_eq!(moves[0].old, tips[0].to_string());
    assert_eq!(moves[0].new, tips[2].to_string());
}

/// A local foreign ref ahead of its remote branch is never rewound to it, so
/// its own commit stays in the integration branch.
#[test]
fn refresh_keeps_a_foreign_branch_ahead_of_its_remote() {
    let (test_repo, tips) = foreign_at(2, 2, 1);
    let repo = &test_repo.repo;

    let mut graph = crate::core::weave::Weave::from_repo(repo).unwrap();
    let moves = super::refresh_foreign(repo, &mut graph, tips[0]).unwrap();

    assert!(moves.is_empty());
    assert_eq!(graph.branch_sections[0].pinned_tip, Some(tips[2]));
}

/// A foreign ref checked out in a linked worktree keeps its merged tip
/// pinned through a remote force-push, so no weave replays the colleague's
/// commits.
#[test]
fn refresh_leaves_a_foreign_branch_checked_out_elsewhere_pinned() {
    let (test_repo, tips) = foreign_at(1, 1, 2);
    test_repo.add_worktree("wt-theirs", &["theirs"]);
    let repo = &test_repo.repo;

    let mut graph = crate::core::weave::Weave::from_repo(repo).unwrap();
    let moves = super::refresh_foreign(repo, &mut graph, tips[0]).unwrap();

    assert!(moves.is_empty());
    assert_eq!(graph.branch_sections[0].pinned_tip, Some(tips[1]));
}

/// A pruned remote branch does not take the merge of a foreign branch
/// checked out elsewhere out of the weave either.
#[test]
fn refresh_leaves_a_gone_foreign_branch_checked_out_elsewhere_pinned() {
    let (test_repo, tips) = foreign_at(1, 1, 1);
    test_repo
        .repo
        .find_reference("refs/remotes/origin/theirs")
        .unwrap()
        .delete()
        .unwrap();
    test_repo.add_worktree("wt-theirs", &["theirs"]);
    let repo = &test_repo.repo;

    let mut graph = crate::core::weave::Weave::from_repo(repo).unwrap();
    let moves = super::refresh_foreign(repo, &mut graph, tips[0]).unwrap();

    assert!(moves.is_empty());
    assert_eq!(graph.branch_sections[0].pinned_tip, Some(tips[1]));
    assert!(graph.to_todo().contains("Merge branch 'theirs'"));
}

/// Woven at T2 with its ref moved back to T1, a gone foreign branch keeps
/// its merge: T2 would be lost with it.
#[test]
fn refresh_keeps_a_gone_pin_nothing_else_reaches() {
    let (test_repo, tips) = foreign_at(2, 1, 2);
    test_repo
        .repo
        .find_reference("refs/remotes/origin/theirs")
        .unwrap()
        .delete()
        .unwrap();
    let repo = &test_repo.repo;

    let mut graph = crate::core::weave::Weave::from_repo(repo).unwrap();
    let moves = super::refresh_foreign(repo, &mut graph, tips[0]).unwrap();

    assert!(moves.is_empty());
    assert_eq!(graph.branch_sections[0].pinned_tip, Some(tips[2]));
    assert!(graph.to_todo().contains("Merge branch 'theirs'"));
}

/// The same, end to end: the fetch prunes the remote branch.
#[test]
fn update_keeps_a_gone_pin_nothing_else_reaches() {
    let (test_repo, tips) = foreign_at(2, 1, 2);

    test_repo.in_dir(|| super::run(None, true)).unwrap();

    let head = test_repo.head_oid();
    assert!(crate::core::repo::contains(&test_repo.repo, head, tips[2]).unwrap());
    assert_eq!(test_repo.get_branch_target("theirs"), tips[1]);
}

/// The colleague merged the upstream, which already holds T1, into their
/// branch: the new tip M adds no commit of its own, and the own ref at T1
/// still follows it.
///
/// ```text
///   M      origin/theirs
///   |\
///   | U    upstream
///   |/
///   T1     theirs, mine
/// ```
#[test]
fn refresh_moves_an_own_ref_co_located_with_the_foreign_tip_to_a_merge_only_tip() {
    let test_repo = TestRepo::new_with_remote();
    let base = test_repo.find_remote_branch_target("origin/main");
    test_repo.create_branch_at("theirs", &base.to_string());
    test_repo.switch_branch("theirs");
    let theirs_tip = test_repo.commit("T1", "t1.txt");
    test_repo.set_config("branch.theirs.remote", "origin");
    test_repo.set_config("branch.theirs.merge", "refs/heads/theirs");
    test_repo.switch_branch("integration");
    test_repo.create_branch_at("mine", &theirs_tip.to_string());
    crate::core::foreign::mark(&test_repo.workdir(), "theirs").unwrap();
    test_repo.merge_no_ff("theirs");
    let repo = &test_repo.repo;
    let sig = Signature::now("Colleague", "c@test.com").unwrap();
    let t1 = repo.find_commit(theirs_tip).unwrap();
    let tree = t1.tree().unwrap();
    let upstream = repo.commit(None, &sig, &sig, "U", &tree, &[&t1]).unwrap();
    let u = repo.find_commit(upstream).unwrap();
    let merge = repo
        .commit(None, &sig, &sig, "M", &tree, &[&t1, &u])
        .unwrap();
    repo.reference("refs/remotes/origin/theirs", merge, true, "test")
        .unwrap();

    let mut graph = crate::core::weave::Weave::from_repo(repo).unwrap();
    let moves = super::refresh_foreign(repo, &mut graph, upstream).unwrap();

    assert_eq!(moves.len(), 1);
    assert_eq!(moves[0].new, merge.to_string());
    let todo = graph.to_todo();
    assert!(
        todo.contains(&format!("reset {merge}\nupdate-ref refs/heads/mine\n")),
        "{todo}"
    );
}

/// Refused before its upstream is looked at, which a local-only foreign
/// branch lacks, or anything is fetched.
#[test]
fn update_of_a_foreign_branch_is_refused_first() {
    let t = TestRepo::new_with_remote();
    t.create_branch("theirs");
    crate::core::foreign::mark(&t.workdir(), "theirs").unwrap();

    assert_eq!(
        update_error(&t, "theirs"),
        "Branch `theirs` is foreign: `loom update` follows its remote branch by itself"
    );
}

#[test]
fn refresh_refuses_a_foreign_remote_built_on_a_woven_own_branch() {
    let (test_repo, tips) = foreign_at(1, 1, 1);
    test_repo.switch_branch("theirs");
    test_repo.create_branch("mine");
    test_repo.switch_branch("mine");
    let own = test_repo.commit("A", "a.txt");
    test_repo.switch_branch("integration");
    test_repo.merge_no_ff("mine");
    let repo = &test_repo.repo;
    let sig = Signature::now("Colleague", "c@test.com").unwrap();
    let built_on_own = repo
        .commit(
            None,
            &sig,
            &sig,
            "T3",
            &repo.find_commit(own).unwrap().tree().unwrap(),
            &[&repo.find_commit(own).unwrap()],
        )
        .unwrap();
    repo.reference("refs/remotes/origin/theirs", built_on_own, true, "test")
        .unwrap();

    let mut graph = crate::core::weave::Weave::from_repo(repo).unwrap();
    let err = super::refresh_foreign(repo, &mut graph, tips[0])
        .err()
        .unwrap();

    assert_eq!(
        err.to_string(),
        "Foreign branch `theirs` is built on branch `mine`, which loom does not support"
    );
}

/// A colleague building on the own branch stacked on theirs is refused: the
/// own commit never counts as foreign, nor does the own ref move to their tip.
#[test]
fn update_refuses_a_foreign_remote_built_on_the_own_branch_stacked_on_it() {
    let (test_repo, theirs_tip) = stacked_on_foreign();
    let workdir = test_repo.workdir();
    crate::git::run_git(&workdir, &["push", "-q", "origin", "theirs"]).unwrap();
    let own = test_repo.get_branch_target("own");
    let repo = &test_repo.repo;
    let sig = Signature::now("Colleague", "c@test.com").unwrap();
    let built_on_own = repo
        .commit(
            None,
            &sig,
            &sig,
            "T2",
            &repo.find_commit(own).unwrap().tree().unwrap(),
            &[&repo.find_commit(own).unwrap()],
        )
        .unwrap();
    let refspec = format!("{built_on_own}:refs/heads/theirs");
    crate::git::run_git(&workdir, &["push", "-q", "-f", "origin", &refspec]).unwrap();
    let head = test_repo.head_oid();

    let err = test_repo
        .in_dir(|| super::run(None, true))
        .unwrap_err()
        .to_string();

    assert_eq!(
        err,
        "Foreign branch `theirs` is built on branch `own`, which loom does not support"
    );
    assert_eq!(test_repo.head_oid(), head);
    assert_eq!(test_repo.get_branch_target("own"), own);
    assert_eq!(test_repo.get_branch_target("theirs"), theirs_tip);
}

/// A commit on `parent` writing `<message>.txt`, on no branch.
fn commit_on(repo: &Repository, parent: git2::Oid, message: &str) -> git2::Oid {
    let sig = Signature::now("Colleague", "c@test.com").unwrap();
    let parent = repo.find_commit(parent).unwrap();
    let blob = repo.blob(message.as_bytes()).unwrap();
    let mut tree = repo.treebuilder(Some(&parent.tree().unwrap())).unwrap();
    tree.insert(format!("{message}.txt"), blob, 0o100644)
        .unwrap();
    let tree = repo.find_tree(tree.write().unwrap()).unwrap();
    repo.commit(None, &sig, &sig, message, &tree, &[&parent])
        .unwrap()
}

/// Force `origin`'s `branch` to `oid` as a colleague's push would: this
/// clone's remote-tracking ref stays until the next fetch.
fn force_remote(test_repo: &TestRepo, branch: &str, oid: git2::Oid) {
    let tracking = format!("refs/remotes/origin/{branch}");
    let before = test_repo.repo.refname_to_id(&tracking).ok();
    let refspec = format!("{oid}:refs/heads/{branch}");
    crate::git::run_git(
        &test_repo.workdir(),
        &["push", "-q", "-f", "origin", &refspec],
    )
    .unwrap();
    if let Some(before) = before {
        test_repo
            .repo
            .reference(&tracking, before, true, "test")
            .unwrap();
    }
}

/// A divergent force-push never moves the ref off an unpublished commit, which
/// only the reflog would hold then.
#[test]
fn update_keeps_a_foreign_branch_with_unpublished_commits_pinned() {
    let test_repo = TestRepo::new_with_remote();
    let workdir = test_repo.workdir();
    let base = test_repo.find_remote_branch_target("origin/main");
    let published = test_repo.branch_with_commits("theirs", base, &["T1"]);
    crate::git::run_git(&workdir, &["push", "-q", "-u", "origin", "theirs"]).unwrap();
    let local = commit_on(&test_repo.repo, published, "Local only");
    test_repo
        .repo
        .reference("refs/heads/theirs", local, true, "test")
        .unwrap();
    crate::core::foreign::mark(&workdir, "theirs").unwrap();
    test_repo.merge_no_ff("theirs");
    force_remote(
        &test_repo,
        "theirs",
        commit_on(&test_repo.repo, base, "T1 again"),
    );

    test_repo.in_dir(|| super::run(None, true)).unwrap();

    assert_eq!(test_repo.get_branch_target("theirs"), local);
    assert!(crate::core::repo::contains(&test_repo.repo, test_repo.head_oid(), local).unwrap());
}

/// `lower` stacked on `theirs`, `upper` on `lower`; the colleague's remote
/// branch takes `lower` in. The own refs never move to the colleague's tip.
#[test]
fn update_refuses_a_foreign_remote_taking_a_lower_own_layer() {
    let test_repo = TestRepo::new_with_remote();
    let workdir = test_repo.workdir();
    let base = test_repo.find_remote_branch_target("origin/main");
    let theirs = test_repo.branch_with_commits("theirs", base, &["T1"]);
    crate::git::run_git(&workdir, &["push", "-q", "-u", "origin", "theirs"]).unwrap();
    let lower = test_repo.branch_with_commits("lower", theirs, &["L1"]);
    let upper = test_repo.branch_with_commits("upper", lower, &["U1"]);
    crate::core::foreign::mark(&workdir, "theirs").unwrap();
    test_repo.merge_no_ff("upper");
    force_remote(
        &test_repo,
        "theirs",
        commit_on(&test_repo.repo, lower, "T2"),
    );
    let head = test_repo.head_oid();

    let err = test_repo
        .in_dir(|| super::run(None, true))
        .unwrap_err()
        .to_string();

    assert_eq!(
        err,
        "Foreign branch `theirs` is built on branch `lower`, which loom does not support"
    );
    assert_eq!(test_repo.head_oid(), head);
    assert_eq!(test_repo.get_branch_target("lower"), lower);
    assert_eq!(test_repo.get_branch_target("upper"), upper);
    assert_eq!(test_repo.get_branch_target("theirs"), theirs);
}

/// `mine` (O1) stacked on foreign `theirs` (T1), both published; the
/// colleague then replaces T1 with T1'.
fn own_published_on_replaced_foreign() -> (TestRepo, git2::Oid, git2::Oid, git2::Oid) {
    let test_repo = TestRepo::new_with_remote();
    let workdir = test_repo.workdir();
    let base = test_repo.find_remote_branch_target("origin/main");
    let theirs = test_repo.branch_with_commits("theirs", base, &["T1"]);
    let mine = test_repo.branch_with_commits("mine", theirs, &["O1"]);
    crate::git::run_git(&workdir, &["push", "-q", "-u", "origin", "theirs", "mine"]).unwrap();
    crate::core::foreign::mark(&workdir, "theirs").unwrap();
    test_repo.merge_no_ff("mine");
    let replaced = commit_on(&test_repo.repo, base, "T1 amended");
    force_remote(&test_repo, "theirs", replaced);
    (test_repo, theirs, mine, replaced)
}

/// `update mine` never picks the stale T1 its remote holds onto T1'.
#[test]
fn update_refuses_an_own_remote_not_stacked_on_the_refreshed_foreign_tip() {
    let (test_repo, theirs, mine, _) = own_published_on_replaced_foreign();
    force_remote(&test_repo, "mine", commit_on(&test_repo.repo, mine, "O2"));
    let head = test_repo.head_oid();

    let err = test_repo
        .in_dir(|| super::run(Some("mine".to_string()), true))
        .unwrap_err()
        .to_string();

    assert_eq!(
        err,
        "Cannot update `mine`: `origin/mine` is not stacked on foreign branch `theirs`'s tip"
    );
    assert_eq!(test_repo.head_oid(), head);
    assert_eq!(test_repo.get_branch_target("theirs"), theirs);
}

#[test]
fn update_takes_an_own_remote_stacked_on_the_refreshed_foreign_tip() {
    let (test_repo, _, _, replaced) = own_published_on_replaced_foreign();
    let rebased = commit_on(&test_repo.repo, replaced, "O1 rebased");
    force_remote(&test_repo, "mine", rebased);

    test_repo
        .in_dir(|| super::run(Some("mine".to_string()), true))
        .unwrap();

    let mine = test_repo.find_commit(test_repo.get_branch_target("mine"));
    assert_eq!(mine.summary().unwrap(), Some("O1 rebased"));
    assert_eq!(mine.parent_id(0).unwrap(), replaced);
    assert_eq!(test_repo.get_branch_target("theirs"), replaced);
}

/// `mine` and `origin/mine` agree at O1, on T1, which the colleague replaced:
/// the remote lacks the tip `mine` would be rebased onto.
#[test]
fn update_refuses_a_synced_own_branch_whose_foreign_tip_moved() {
    let (test_repo, theirs, mine, _) = own_published_on_replaced_foreign();
    let head = test_repo.head_oid();

    let err = test_repo
        .in_dir(|| super::run(Some("mine".to_string()), true))
        .unwrap_err()
        .to_string();

    assert_eq!(
        err,
        "Cannot update `mine`: `origin/mine` is not stacked on foreign branch `theirs`'s tip"
    );
    assert_eq!(test_repo.head_oid(), head);
    assert_eq!(test_repo.get_branch_target("mine"), mine);
    assert_eq!(test_repo.get_branch_target("theirs"), theirs);
}

/// `mine`, made with `branch --on theirs`, has no commit; its remote got M1
/// on the foreign tip from another clone. `mine` is stacked on `theirs`.
#[test]
fn update_gives_an_own_ref_at_a_foreign_tip_its_remote_commits() {
    let test_repo = TestRepo::new_with_remote();
    let workdir = test_repo.workdir();
    let base = test_repo.find_remote_branch_target("origin/main");
    let theirs = test_repo.branch_with_commits("theirs", base, &["T1"]);
    test_repo.create_branch_at("mine", &theirs.to_string());
    crate::git::run_git(&workdir, &["push", "-q", "-u", "origin", "theirs", "mine"]).unwrap();
    crate::core::foreign::mark(&workdir, "theirs").unwrap();
    test_repo.merge_no_ff("theirs");
    force_remote(&test_repo, "mine", commit_on(&test_repo.repo, theirs, "M1"));

    test_repo
        .in_dir(|| super::run(Some("mine".to_string()), true))
        .unwrap();

    let mine = test_repo.find_commit(test_repo.get_branch_target("mine"));
    assert_eq!(mine.summary().unwrap(), Some("M1"));
    assert_eq!(mine.parent_id(0).unwrap(), theirs);
    assert_eq!(test_repo.get_branch_target("theirs"), theirs);
    let head = test_repo.head_commit();
    assert_eq!(head.parent_id(1).unwrap(), mine.id());
}

/// An update state with one foreign move planned, saved as a crash before
/// the rebase started would leave it.
fn update_state_with_a_move(test_repo: &TestRepo, old: git2::Oid, new: git2::Oid) {
    let state = crate::core::transaction::LoomState {
        command: crate::core::transaction::Resumable::Update,
        rollback: Default::default(),
        context: serde_json::json!({
            "branch_name": "integration",
            "upstream_name": "origin/main",
            "skip_confirm": true,
            "head_log_len": test_repo.repo.reflog("HEAD").unwrap().len(),
            "foreign_moves": [{"name": "theirs", "old": old.to_string(), "new": new.to_string()}],
        }),
        protect: Vec::new(),
        targets: Vec::new(),
        skipped_fixups: Vec::new(),
    };
    crate::core::transaction::save(test_repo.repo.path(), &state).unwrap();
}

/// An update killed between saving its state and starting git, woven at
/// `woven`, its planned move T1 to T2: `loom continue` finishes nothing,
/// and keeps the state for `loom abort`.
fn continue_after_an_update_that_never_rebased(woven: usize) {
    let (test_repo, tips) = foreign_at(woven, 1, 2);
    update_state_with_a_move(&test_repo, tips[1], tips[2]);

    let err = crate::resume::continue_cmd(&test_repo.workdir(), test_repo.repo.path())
        .unwrap_err()
        .to_string();

    assert_eq!(
        err,
        "The update has not landed\nRun `loom abort`, then `loom update` again"
    );
    assert_eq!(test_repo.get_branch_target("theirs"), tips[1]);
    let state = crate::core::transaction::load(test_repo.repo.path()).unwrap();
    assert!(state.is_some());
    crate::resume::abort_cmd(&test_repo.workdir(), test_repo.repo.path()).unwrap();
    assert_eq!(test_repo.get_branch_target("theirs"), tips[1]);
}

#[test]
fn continue_after_an_update_that_never_rebased_moves_no_foreign_ref() {
    continue_after_an_update_that_never_rebased(1);
}

/// HEAD already holds the planned tip, through the woven T2, so reaching it
/// is no evidence the rebase ran.
#[test]
fn continue_after_an_update_that_never_rebased_ignores_a_tip_head_holds() {
    continue_after_an_update_that_never_rebased(2);
}

/// Run the integration branch's own rebase, stopped at a `break` and
/// continued, as an update's rebase finishing by hand: every merge replays
/// as is, so it ends at the tip it started from.
fn rebase_back_to_the_same_tip(test_repo: &TestRepo, onto: &str) {
    let workdir = test_repo.workdir();
    crate::git::run_git(
        &workdir,
        &[
            "-c",
            "sequence.editor=f() { { echo break; cat \"$1\"; } > \"$1.new\" && mv \"$1.new\" \"$1\"; }; f",
            "rebase",
            "-i",
            "--rebase-merges",
            onto,
        ],
    )
    .unwrap();
    assert!(crate::git::rebase_is_in_progress(test_repo.repo.path()));
    crate::git::run_git(&workdir, &["rebase", "--continue"]).unwrap();
}

/// An update killed after its rebase landed cannot be aborted: nothing is
/// left to restore it from. It finished where it started, so the tip is no
/// evidence it ran.
#[test]
fn abort_refuses_an_update_whose_rebase_landed() {
    let (test_repo, tips) = foreign_at(1, 1, 2);
    update_state_with_a_move(&test_repo, tips[1], tips[2]);
    let head = test_repo.head_oid();
    rebase_back_to_the_same_tip(&test_repo, "origin/main");
    assert_eq!(test_repo.head_oid(), head);

    let err = crate::resume::abort_cmd(&test_repo.workdir(), test_repo.repo.path())
        .unwrap_err()
        .to_string();

    assert!(err.contains("The update has already landed"), "{err}");
    assert!(
        crate::core::transaction::load(test_repo.repo.path())
            .unwrap()
            .is_some()
    );
}

/// The converse: `loom continue` finishes an update whose rebase ended at
/// the tip it started from.
#[test]
fn continue_finishes_an_update_whose_rebase_landed_at_the_same_tip() {
    let (test_repo, tips) = foreign_at(1, 1, 1);
    update_state_with_a_move(&test_repo, tips[0], tips[1]);
    rebase_back_to_the_same_tip(&test_repo, "origin/main");

    crate::resume::continue_cmd(&test_repo.workdir(), test_repo.repo.path()).unwrap();

    assert!(
        crate::core::transaction::load(test_repo.repo.path())
            .unwrap()
            .is_none()
    );
}

/// `update_keeps_staging_across_continue`'s conflict: `Local` replays onto
/// an upstream edit of the same file.
fn conflicting_update() -> TestRepo {
    let t = TestRepo::new_with_remote();
    t.write_file("shared.txt", "local\n");
    t.stage_files(&["shared.txt"]);
    t.commit_staged("Local");
    let remote = git2::Repository::open_bare(t.remote_path().unwrap()).unwrap();
    let sig = git2::Signature::now("Test", "test@test.com").unwrap();
    let parent = remote
        .find_branch("main", git2::BranchType::Local)
        .unwrap()
        .get()
        .peel_to_commit()
        .unwrap();
    let blob = remote.blob(b"upstream\n").unwrap();
    let mut builder = remote.treebuilder(Some(&parent.tree().unwrap())).unwrap();
    builder.insert("shared.txt", blob, 0o100644).unwrap();
    let tree = remote.find_tree(builder.write().unwrap()).unwrap();
    remote
        .commit(
            Some("refs/heads/main"),
            &sig,
            &sig,
            "Upstream",
            &tree,
            &[&parent],
        )
        .unwrap();
    t.in_dir(|| crate::update::run(None, true)).unwrap();
    assert!(crate::git::rebase_is_in_progress(t.repo.path()));
    t
}

/// The user gave up with `git rebase --abort` and committed: the tip moved,
/// but no rebase landed. `loom continue` finishes nothing, and `loom abort`
/// still ends the update.
#[test]
fn an_update_aborted_by_hand_then_committed_on_has_not_landed() {
    let t = conflicting_update();
    let workdir = t.workdir();
    crate::git::run_git(&workdir, &["rebase", "--abort"]).unwrap();
    t.commit("After giving up", "after.txt");

    let err = crate::resume::continue_cmd(&workdir, t.repo.path())
        .unwrap_err()
        .to_string();
    assert_eq!(
        err,
        "The update has not landed\nRun `loom abort`, then `loom update` again"
    );

    crate::resume::abort_cmd(&workdir, t.repo.path()).unwrap();
    assert!(
        crate::core::transaction::load(t.repo.path())
            .unwrap()
            .is_none()
    );
    assert_eq!(t.get_subject(0), "After giving up");
}

/// An update aborted by hand, then a rebase of the user's own that
/// finished: the first rebase after the save is the update's, and it was
/// aborted.
#[test]
fn a_rebase_after_an_update_aborted_by_hand_is_not_the_update() {
    let t = conflicting_update();
    let workdir = t.workdir();
    crate::git::run_git(&workdir, &["rebase", "--abort"]).unwrap();
    rebase_back_to_the_same_tip(&t, "HEAD~1");

    let err = crate::resume::continue_cmd(&workdir, t.repo.path())
        .unwrap_err()
        .to_string();
    assert!(err.starts_with("The update has not landed"), "{err}");
}

/// `theirs` (T1) published and woven, `mine` at its tip; then the remote
/// branch is deleted.
fn foreign_gone(test_repo: &TestRepo) -> git2::Oid {
    let workdir = test_repo.workdir();
    let base = test_repo.find_remote_branch_target("origin/main");
    let theirs = test_repo.branch_with_commits("theirs", base, &["T1"]);
    crate::git::run_git(&workdir, &["push", "-q", "-u", "origin", "theirs"]).unwrap();
    crate::core::foreign::mark(&workdir, "theirs").unwrap();
    test_repo.merge_no_ff("theirs");
    crate::git::run_git(&workdir, &["push", "-q", "origin", "--delete", "theirs"]).unwrap();
    theirs
}

/// T2, committed on `theirs` here, is on no remote branch: removing the gone
/// branch would lose it.
#[test]
fn update_keeps_a_gone_foreign_branch_holding_an_unpublished_commit() {
    let test_repo = TestRepo::new_with_remote();
    let theirs = foreign_gone(&test_repo);
    test_repo.switch_branch("theirs");
    let local = test_repo.commit("T2", "t2.txt");
    test_repo.switch_branch("integration");

    test_repo.in_dir(|| super::run(None, true)).unwrap();

    assert_eq!(test_repo.get_branch_target("theirs"), local);
    let head = test_repo.head_oid();
    assert!(!crate::core::repo::contains(&test_repo.repo, head, theirs).unwrap());
}

/// `mine` at the gone foreign tip owns none of its commits: it goes back to
/// the base with the section, as `drop theirs` puts it.
#[test]
fn update_parks_an_own_ref_at_a_gone_foreign_tip_at_the_base() {
    let test_repo = TestRepo::new_with_remote();
    let theirs = foreign_gone(&test_repo);
    test_repo.create_branch_at("mine", &theirs.to_string());

    test_repo.in_dir(|| super::run(None, true)).unwrap();

    let mine = test_repo.get_branch_target("mine");
    assert_eq!(mine, test_repo.find_remote_branch_target("origin/main"));
    let head = test_repo.head_oid();
    assert!(crate::core::repo::contains(&test_repo.repo, head, mine).unwrap());
    assert!(!crate::core::repo::contains(&test_repo.repo, head, theirs).unwrap());
}

/// Foreign `a` and `b` at T1, each published to its own remote branch.
fn two_foreign_at_one_tip(test_repo: &TestRepo) -> git2::Oid {
    let workdir = test_repo.workdir();
    let base = test_repo.find_remote_branch_target("origin/main");
    let tip = test_repo.branch_with_commits("a", base, &["T1"]);
    test_repo.create_branch_at("b", &tip.to_string());
    crate::git::run_git(&workdir, &["push", "-q", "-u", "origin", "a", "b"]).unwrap();
    crate::core::foreign::mark(&workdir, "a").unwrap();
    crate::core::foreign::mark(&workdir, "b").unwrap();
    test_repo.merge_no_ff("a");
    tip
}

/// `a`'s remote branch went, `b`'s holds T1 still: the pin stays for `b`.
#[test]
fn update_keeps_a_shared_pin_while_another_ref_holds_it() {
    let test_repo = TestRepo::new_with_remote();
    let tip = two_foreign_at_one_tip(&test_repo);
    let workdir = test_repo.workdir();
    crate::git::run_git(&workdir, &["push", "-q", "origin", "--delete", "a"]).unwrap();

    test_repo.in_dir(|| super::run(None, true)).unwrap();

    let head = test_repo.head_oid();
    assert!(crate::core::repo::contains(&test_repo.repo, head, tip).unwrap());
    assert_eq!(test_repo.get_branch_target("b"), tip);
}

/// `a`'s remote branch moved on, `b`'s stayed at T1: one pin cannot follow
/// both.
#[test]
fn update_refuses_a_shared_pin_whose_remote_branches_go_different_ways() {
    let test_repo = TestRepo::new_with_remote();
    let tip = two_foreign_at_one_tip(&test_repo);
    force_remote(&test_repo, "a", commit_on(&test_repo.repo, tip, "T2"));
    let head = test_repo.head_oid();

    let err = test_repo
        .in_dir(|| super::run(None, true))
        .unwrap_err()
        .to_string();

    assert_eq!(
        err,
        "Cannot update: foreign branches `a` and `b` share a tip, \
         and their remote branches went different ways\n\
         Drop one of them first (`loom drop b`)"
    );
    assert_eq!(test_repo.head_oid(), head);
    assert_eq!(test_repo.get_branch_target("a"), tip);
}

/// `mine` is woven on its own; its remote was rebased onto the colleague's
/// replaced T1', which the refresh pins here: T1' is never taken as `mine`'s.
#[test]
fn update_refuses_an_own_remote_holding_the_refreshed_foreign_tip() {
    let test_repo = TestRepo::new_with_remote();
    let workdir = test_repo.workdir();
    let base = test_repo.find_remote_branch_target("origin/main");
    test_repo.branch_with_commits("theirs", base, &["T1"]);
    test_repo.branch_with_commits("mine", base, &["O1"]);
    crate::git::run_git(&workdir, &["push", "-q", "-u", "origin", "theirs", "mine"]).unwrap();
    crate::core::foreign::mark(&workdir, "theirs").unwrap();
    test_repo.merge_no_ff("theirs");
    test_repo.merge_no_ff("mine");
    let replaced = commit_on(&test_repo.repo, base, "T1 amended");
    force_remote(&test_repo, "theirs", replaced);
    force_remote(
        &test_repo,
        "mine",
        commit_on(&test_repo.repo, replaced, "O1 rebased"),
    );
    let head = test_repo.head_oid();

    let err = test_repo
        .in_dir(|| super::run(Some("mine".to_string()), true))
        .unwrap_err()
        .to_string();

    assert_eq!(
        err,
        "Cannot update `mine`: `origin/mine` holds commits of foreign branch `theirs`"
    );
    assert_eq!(test_repo.head_oid(), head);
}

/// `gone` moved to a new commit while the removal question was open: it
/// keeps it, and `done`, still where it was vetted, goes with its config.
#[test]
fn removal_skips_a_branch_that_moved_after_it_was_vetted() {
    let test_repo = TestRepo::new_with_remote();
    let base = test_repo.find_remote_branch_target("origin/main");
    let vetted = test_repo.branch_with_commits("gone", base, &["G1"]);
    let moved = test_repo.branch_with_commits("scratch", vetted, &["G2"]);
    test_repo
        .repo
        .reference("refs/heads/gone", moved, true, "test")
        .unwrap();
    let done = test_repo.branch_with_commits("done", base, &["D1"]);
    test_repo.set_config("branch.done.remote", "origin");
    let (gone_name, done_name) = ("gone".to_string(), "done".to_string());

    super::remove_branches(
        &test_repo.workdir(),
        &test_repo.repo,
        &[(&gone_name, vetted), (&done_name, done)],
    );

    assert_eq!(test_repo.get_branch_target("gone"), moved);
    assert!(!test_repo.branch_exists("done"));
    let config = test_repo.repo.config().unwrap().snapshot().unwrap();
    assert!(config.get_string("branch.done.remote").is_err());
}

/// Run `work` in `test_repo` as the TUI would, every prompt dismissed: the
/// warnings it gave, and its result.
fn warnings_of<R: Send>(test_repo: &TestRepo, work: impl FnOnce() -> R + Send) -> (Vec<String>, R) {
    use crate::core::ui::{self, Request};

    test_repo.in_dir(|| {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::scope(|scope| {
            let worker = scope.spawn(move || {
                ui::install(tx, ui::test_words);
                let result = work();
                ui::uninstall();
                result
            });
            let mut warnings = Vec::new();
            for request in rx {
                match request {
                    Request::Prompt { reply, .. } => {
                        let _ = reply.send(None);
                    }
                    Request::Message {
                        level: ui::Level::Warn,
                        text,
                    } => warnings.push(text),
                    _ => {}
                }
            }
            (warnings, worker.join().unwrap())
        })
    })
}

/// A commit on `parent` that no ref holds.
fn loose_commit(repo: &git2::Repository, parent: git2::Oid, message: &str) -> git2::Oid {
    let parent = repo.find_commit(parent).unwrap();
    let sig = git2::Signature::now("Test", "test@test.com").unwrap();
    repo.commit(
        None,
        &sig,
        &sig,
        message,
        &parent.tree().unwrap(),
        &[&parent],
    )
    .unwrap()
}

/// Woven at T2, its ref moved back to the published T1, whose remote branch
/// then moves on to T3 beside T2: following it would lose T2.
#[test]
fn refresh_keeps_a_pin_its_ref_moved_back_from_when_the_remote_moves_on() {
    let (test_repo, tips) = foreign_at(2, 1, 1);
    let repo = &test_repo.repo;
    let mut graph = crate::core::weave::Weave::from_repo(repo).unwrap();
    let t3 = loose_commit(repo, tips[1], "T3");
    repo.reference("refs/remotes/origin/theirs", t3, true, "test")
        .unwrap();

    let moves = super::refresh_foreign(repo, &mut graph, tips[0]).unwrap();

    assert!(moves.is_empty());
    assert_eq!(graph.branch_sections[0].pinned_tip, Some(tips[2]));
}

/// The same, end to end: the colleague pushed T3 on T1.
#[test]
fn update_keeps_a_pin_its_ref_moved_back_from_when_the_remote_moves_on() {
    let test_repo = TestRepo::new_with_remote();
    let [t1, t2] = test_repo.foreign_pin_ahead_of_its_ref();
    let t3 = test_repo.branch_with_commits("their-next", t1, &["T3"]);
    let workdir = test_repo.workdir();
    crate::git::run_git(&workdir, &["push", "-q", "origin", "their-next:theirs"]).unwrap();
    test_repo.delete_branch("their-next");

    let (warnings, result) = warnings_of(&test_repo, || super::run(None, true));

    result.unwrap();
    let short = crate::git::short_hash(&t2.to_string()).to_string();
    assert!(
        warnings.contains(&format!(
            "Nothing but `integration` holds foreign branch `theirs`'s merged tip {short}; kept it merged"
        )),
        "{warnings:?}"
    );
    let head = test_repo.head_oid();
    assert!(crate::core::repo::contains(&test_repo.repo, head, t2).unwrap());
    assert!(!crate::core::repo::contains(&test_repo.repo, head, t3).unwrap());
    assert_eq!(test_repo.get_branch_target("theirs"), t1);
}

/// A planned move of a ref checked out elsewhere is skipped as checked out:
/// the ref did not move.
#[test]
fn move_foreign_refs_reports_a_ref_checked_out_elsewhere_as_checked_out() {
    let (test_repo, tips) = foreign_at(2, 1, 2);
    test_repo.add_worktree("wt-theirs", &["theirs"]);
    let moves = [super::ForeignMove {
        name: "theirs".to_string(),
        old: tips[1].to_string(),
        new: tips[2].to_string(),
    }];

    let (warnings, result) = warnings_of(&test_repo, || {
        let repo = git2::Repository::discover(".").unwrap();
        super::move_foreign_refs(repo.workdir().unwrap(), &repo, &moves)
    });

    result.unwrap();
    let short = crate::git::short_hash(&tips[1].to_string()).to_string();
    assert_eq!(
        warnings,
        [format!(
            "Branch `theirs` is checked out in another worktree; left at {short}"
        )]
    );
    assert_eq!(test_repo.get_branch_target("theirs"), tips[1]);
}

/// `theirs` is woven foreign into worktree `wt-b`'s integration branch
/// only. Its remote branch is gone, and `origin/copy` still holds its tip,
/// so nothing unpublished stops its removal: an update here leaves it to
/// the update there.
#[test]
fn update_offers_no_foreign_branch_woven_into_another_worktree() {
    let test_repo = TestRepo::new_with_remote();
    let workdir = test_repo.workdir();
    let base = test_repo.find_remote_branch_target("origin/main");
    let theirs = test_repo.branch_with_commits("theirs", base, &["T1"]);
    crate::git::run_git(&workdir, &["push", "-q", "-u", "origin", "theirs"]).unwrap();
    crate::git::run_git(&workdir, &["push", "-q", "origin", "theirs:copy"]).unwrap();
    crate::core::foreign::mark(&workdir, "theirs").unwrap();
    test_repo.create_branch_tracking("integration-b", "origin/main");
    let wt = test_repo.add_worktree("wt-b", &["integration-b"]);
    crate::git::run_git(&wt, &["merge", "-q", "--no-ff", "theirs"]).unwrap();
    crate::git::run_git(&workdir, &["push", "-q", "origin", "--delete", "theirs"]).unwrap();

    test_repo.in_dir(|| super::run(None, true)).unwrap();

    assert_eq!(test_repo.get_branch_target("theirs"), theirs);
    assert!(crate::core::foreign::is_foreign(&test_repo.repo, "theirs"));
}

/// Another worktree is rebasing `feat`, whose remote branch is gone: git
/// counts it as checked out there, so the cleanup keeps it.
#[test]
fn update_keeps_a_gone_branch_another_worktree_is_rebasing() {
    let test_repo = TestRepo::new_with_remote();
    let workdir = test_repo.workdir();
    let base = test_repo.find_remote_branch_target("origin/main");
    let feat = test_repo.branch_with_commits("feat", base, &["F1", "F2"]);
    crate::git::run_git(&workdir, &["push", "-q", "-u", "origin", "feat"]).unwrap();
    let wt = test_repo.add_worktree("wt-feat", &["feat"]);
    crate::git::run_git(
        &wt,
        &[
            "-c",
            "sequence.editor=f() { { echo break; cat \"$1\"; } > \"$1.new\" && mv \"$1.new\" \"$1\"; }; f",
            "rebase",
            "-i",
            "HEAD~1",
        ],
    )
    .unwrap();
    crate::git::run_git(&workdir, &["push", "-q", "origin", "--delete", "feat"]).unwrap();

    let (warnings, result) = warnings_of(&test_repo, || super::run(None, true));

    result.unwrap();
    assert!(
        warnings
            .iter()
            .any(|w| w.starts_with("Skipped branch `feat` — could not delete it")),
        "{warnings:?}"
    );
    assert_eq!(test_repo.get_branch_target("feat"), feat);
    crate::git::run_git(&wt, &["rebase", "--continue"]).unwrap();
}
