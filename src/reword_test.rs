// ── Test Helpers ───────────────────────────────────────────────────────

use crate::core::test_helpers::TestRepo;

// ── Integration tests ──────────────────────────────────────────────────
// These tests require full git command execution and call the actual reword
// functions.

#[test]
fn reword_commit_with_message() {
    let test_repo = TestRepo::new();

    let c1_oid = test_repo.commit("First commit", "file1.txt");
    test_repo.commit("Second commit", "file2.txt");
    let c3_oid = test_repo.commit("Third commit", "file3.txt");

    let result = super::reword_commit(
        &test_repo.repo,
        &c1_oid.to_string(),
        Some("Updated first commit".to_string()),
        &[],
    );

    if result.is_err() {
        eprintln!("Note: This test may fail on Windows due to PowerShell sequence editor issues");
        eprintln!("Error: {:?}", result);
    }
    assert!(result.is_ok(), "Failed to reword commit: {:?}", result);

    // The original c1_oid has been rewritten, so we need to find the new commit
    // by walking back from HEAD
    assert_eq!(test_repo.get_subject(2), "Updated first commit");

    // Other commits should have same messages but different hashes (because parent changed)
    assert_eq!(test_repo.get_subject(1), "Second commit");
    assert_eq!(test_repo.get_subject(0), "Third commit");

    assert_ne!(
        test_repo.get_oid(2),
        c1_oid,
        "First commit hash should have changed"
    );
    assert_ne!(
        test_repo.get_oid(0),
        c3_oid,
        "Third commit hash should have changed"
    );

    assert!(test_repo.is_on_branch());
}

#[test]
fn reword_commit_without_message() {
    let test_repo = TestRepo::new();
    let c1_oid = test_repo.commit("First commit", "file1.txt");
    test_repo.commit("Second commit", "file2.txt");

    // Set up a fake editor that replaces the message
    test_repo.set_fake_editor("Reworded by editor");

    let result = super::reword_commit(&test_repo.repo, &c1_oid.to_string(), None, &[]);

    if result.is_err() {
        eprintln!("Note: This test may fail due to platform-specific editor or PowerShell issues");
        eprintln!("Error: {:?}", result);
    }
    assert!(result.is_ok(), "Failed to reword commit: {:?}", result);

    assert_eq!(test_repo.get_subject(1), "Reworded by editor");
}

#[test]
fn reword_root_commit() {
    let test_repo = TestRepo::new();

    let root_commit = test_repo.get_commit(0);
    let root_oid = root_commit.id();
    assert_eq!(root_commit.parent_count(), 0, "Should be a root commit");

    let result = super::reword_commit(
        &test_repo.repo,
        &root_oid.to_string(),
        Some("Updated initial commit".to_string()),
        &[],
    );

    if result.is_err() {
        eprintln!("Note: This test may fail on Windows due to PowerShell sequence editor issues");
        eprintln!("Error: {:?}", result);
    }
    assert!(result.is_ok(), "Failed to reword root commit: {:?}", result);

    assert_eq!(test_repo.get_subject(0), "Updated initial commit");
    assert_eq!(
        test_repo.get_commit(0).parent_count(),
        0,
        "Should still be a root commit"
    );

    assert_ne!(
        test_repo.get_oid(0),
        root_oid,
        "Root commit hash should have changed"
    );
}

#[test]
fn reword_root_commit_with_descendants() {
    let test_repo = TestRepo::new();

    let root_oid = test_repo.get_oid(0);

    test_repo.commit("Second commit", "file2.txt");
    test_repo.commit("Third commit", "file3.txt");

    let result = super::reword_commit(
        &test_repo.repo,
        &root_oid.to_string(),
        Some("Updated root".to_string()),
        &[],
    );

    if result.is_err() {
        eprintln!("Note: This test may fail on Windows due to PowerShell sequence editor issues");
        eprintln!("Error: {:?}", result);
    }
    assert!(
        result.is_ok(),
        "Failed to reword root commit with descendants: {:?}",
        result
    );

    assert_eq!(test_repo.get_subject(2), "Updated root");
    assert_eq!(
        test_repo.get_commit(2).parent_count(),
        0,
        "Should still be a root commit"
    );

    assert_eq!(test_repo.get_subject(1), "Second commit");
    assert_eq!(test_repo.get_subject(0), "Third commit");
}

#[test]
fn reword_commit_with_working_tree_changes() {
    let test_repo = TestRepo::new();

    let c1_oid = test_repo.commit("First commit", "file1.txt");
    test_repo.commit("Second commit", "file2.txt");

    test_repo.write_file("file2.txt", "modified content");

    // Reword should handle working tree changes (via --autostash)
    let result = super::reword_commit(
        &test_repo.repo,
        &c1_oid.to_string(),
        Some("Updated first".to_string()),
        &[],
    );

    if result.is_err() {
        eprintln!("Note: This test may fail on Windows due to PowerShell sequence editor issues");
        eprintln!("Error: {:?}", result);
    }
    assert!(
        result.is_ok(),
        "Failed to reword with working tree changes: {:?}",
        result
    );

    assert_eq!(
        test_repo.read_file("file2.txt"),
        "modified content",
        "Working tree changes should be preserved"
    );
}

#[test]
fn reword_branch_by_name() {
    let test_repo = TestRepo::new();

    test_repo.create_branch("feature-old");

    let result = super::reword_branch(&test_repo.repo, "feature-old", "feature-new");
    assert!(result.is_ok(), "Failed to rename branch: {:?}", result);

    assert!(
        !test_repo.branch_exists("feature-old"),
        "Old branch should not exist after rename"
    );

    assert!(
        test_repo.branch_exists("feature-new"),
        "New branch should exist after rename"
    );
    assert_eq!(
        test_repo.get_branch_target("feature-new"),
        test_repo.get_oid(0),
        "New branch should point to same commit"
    );
}

#[test]
fn reword_current_branch() {
    let test_repo = TestRepo::new();

    let current_branch_name = test_repo.current_branch_name();

    let result = super::reword_branch(&test_repo.repo, &current_branch_name, "renamed-main");
    assert!(
        result.is_ok(),
        "Failed to rename current branch: {:?}",
        result
    );

    assert!(test_repo.is_on_branch(), "HEAD should still be on a branch");
    assert_eq!(
        test_repo.current_branch_name(),
        "renamed-main",
        "HEAD should track renamed branch"
    );
}

#[test]
fn reword_commit_with_partial_hash() {
    let test_repo = TestRepo::new();

    let c1_oid = test_repo.commit("First commit", "file1.txt");
    test_repo.commit("Second commit", "file2.txt");

    let partial_hash = &c1_oid.to_string()[..7];
    let result = super::reword_commit(
        &test_repo.repo,
        partial_hash,
        Some("Updated via partial hash".to_string()),
        &[],
    );

    if result.is_err() {
        eprintln!("Note: This test may fail on Windows due to PowerShell sequence editor issues");
        eprintln!("Error: {:?}", result);
    }
    assert!(
        result.is_ok(),
        "Failed to reword commit with partial hash: {:?}",
        result
    );

    assert_eq!(test_repo.get_subject(1), "Updated via partial hash");
}

#[test]
fn reword_nonexistent_commit_fails() {
    let test_repo = TestRepo::new();

    let result = super::reword_commit(
        &test_repo.repo,
        "0000000000000000000000000000000000000000",
        Some("New message".to_string()),
        &[],
    );

    assert!(result.is_err(), "Should fail on nonexistent commit");
}

#[test]
fn reword_nonexistent_branch_fails() {
    let test_repo = TestRepo::new();

    let result = super::reword_branch(&test_repo.repo, "nonexistent-branch", "new-name");

    assert!(result.is_err(), "Should fail on nonexistent branch");
    let err_msg = result.unwrap_err().to_string();
    assert!(
        err_msg.contains("Failed to rename branch"),
        "Error should mention branch rename failure"
    );
}

#[test]
fn reword_branch_by_full_name_via_run() {
    let test_repo = TestRepo::new();

    test_repo.create_branch("feature-original");

    let result = test_repo.in_dir(|| {
        super::run(
            "feature-original".to_string(),
            Some("feature-renamed".to_string()),
            vec![],
        )
    });

    assert!(
        result.is_ok(),
        "Failed to rename branch via run: {:?}",
        result
    );

    assert!(
        !test_repo.branch_exists("feature-original"),
        "Old branch should not exist after rename"
    );

    assert!(
        test_repo.branch_exists("feature-renamed"),
        "New branch should exist after rename"
    );
}

// ── Conflict pause / continue / abort ──────────────────────────────────

/// Build a woven integration branch whose second merge had to be resolved by
/// hand — the shape that makes a reword conflict.
///
/// Both feature branches insert a line into the same empty gap, so merging the
/// second one conflicts. Rewording below the merges forces git to rebuild them,
/// and with no rerere entry the merge conflicts again.
///
/// Returns the OID of `feature-a`'s only commit, the reword target.
fn woven_repo_with_hand_resolved_merge(test_repo: &TestRepo) -> git2::Oid {
    // Keep the machine's own rerere cache out of it: a recorded resolution
    // would be replayed and the reword would not conflict at all.
    test_repo.set_config("rerere.enabled", "false");

    test_repo.write_file("shared.txt", "first\nlast\n");
    test_repo.stage_files(&["shared.txt"]);
    test_repo.commit_staged("Add shared file");
    let shared_base = test_repo.head_oid().to_string();

    test_repo.create_branch_at("feature-a", &shared_base);
    test_repo.switch_branch("feature-a");
    test_repo.write_file("shared.txt", "first\nfrom-a\nlast\n");
    test_repo.stage_files(&["shared.txt"]);
    test_repo.commit_staged("A1");
    let a1 = test_repo.head_oid();
    test_repo.switch_branch("integration");

    test_repo.create_branch_at("feature-b", &shared_base);
    test_repo.switch_branch("feature-b");
    test_repo.write_file("shared.txt", "first\nfrom-b\nlast\n");
    test_repo.stage_files(&["shared.txt"]);
    test_repo.commit_staged("B1");
    test_repo.switch_branch("integration");

    test_repo.merge_no_ff("feature-a");

    // The second merge conflicts; resolving it by hand is what leaves a tree no
    // replay can reproduce on its own.
    let workdir = test_repo.workdir();
    let outcome = crate::git::merge_no_ff(&workdir, test_repo.repo.path(), "feature-b").unwrap();
    assert!(
        matches!(outcome, crate::git::MergeOutcome::Stopped),
        "the second merge should conflict"
    );
    test_repo.write_file("shared.txt", "first\nfrom-a\nfrom-b\nlast\n");
    test_repo.stage_files(&["shared.txt"]);
    // Through loom's wrapper on purpose: the test repo has `core.editor=false`,
    // so this also checks that `continue_merge` suppresses the editor.
    crate::git::continue_merge(&workdir, test_repo.repo.path()).unwrap();

    a1
}

fn state_path(test_repo: &TestRepo) -> std::path::PathBuf {
    test_repo.repo.path().join("loom").join("state.json")
}

/// Rewording below a hand-resolved merge makes git rebuild that merge and hit
/// the same conflict. The reword must pause with saved state instead of
/// aborting, so `loom continue` can finish it once the conflict is resolved.
#[test]
fn reword_conflict_pauses_and_continues() {
    let test_repo = TestRepo::new_with_remote();
    let a1 = woven_repo_with_hand_resolved_merge(&test_repo);

    let result = super::reword_commit(
        &test_repo.repo,
        &a1.to_string(),
        Some("A1 reworded".to_string()),
        &[],
    );
    assert!(
        result.is_ok(),
        "reword should pause, not fail: {:?}",
        result
    );
    assert!(
        state_path(&test_repo).exists(),
        "loom state must exist while the reword is paused"
    );
    assert!(
        crate::git::rebase_is_in_progress(test_repo.repo.path()),
        "the rebase should still be paused for the user"
    );

    // Resolve the replayed merge the same way it was resolved originally.
    test_repo.write_file("shared.txt", "first\nfrom-a\nfrom-b\nlast\n");
    test_repo.stage_files(&["shared.txt"]);

    let workdir = test_repo.workdir();
    let git_dir = test_repo.repo.path().to_path_buf();
    crate::resume::continue_cmd(&workdir, &git_dir).unwrap();

    assert!(
        !state_path(&test_repo).exists(),
        "state must be cleared once the reword completes"
    );
    assert!(!crate::git::rebase_is_in_progress(test_repo.repo.path()));
    assert!(
        test_repo
            .commit_messages()
            .contains(&"A1 reworded".to_string()),
        "reworded message should be in history, got: {:?}",
        test_repo.commit_messages()
    );
    assert_eq!(
        test_repo.read_file("shared.txt"),
        "first\nfrom-a\nfrom-b\nlast\n",
        "the resolution should survive"
    );
    assert_eq!(
        test_repo.head_commit().parent_count(),
        2,
        "integration should still be a merge commit"
    );
}

/// `loom abort` after a paused reword must undo the amend along with the
/// rebase, leaving the original message and refs untouched.
#[test]
fn reword_conflict_abort_restores_original_state() {
    let test_repo = TestRepo::new_with_remote();
    let a1 = woven_repo_with_hand_resolved_merge(&test_repo);
    let original_head = test_repo.head_oid();
    let original_feature_a = test_repo.get_branch_target("feature-a");

    let result = super::reword_commit(
        &test_repo.repo,
        &a1.to_string(),
        Some("A1 reworded".to_string()),
        &[],
    );
    assert!(
        result.is_ok(),
        "reword should pause, not fail: {:?}",
        result
    );

    let workdir = test_repo.workdir();
    let git_dir = test_repo.repo.path().to_path_buf();
    crate::resume::abort_cmd(&workdir, &git_dir).unwrap();

    assert!(!state_path(&test_repo).exists(), "state must be cleared");
    assert!(!crate::git::rebase_is_in_progress(test_repo.repo.path()));
    assert_eq!(
        test_repo.head_oid(),
        original_head,
        "abort must restore the original integration tip"
    );
    assert_eq!(
        test_repo.get_branch_target("feature-a"),
        original_feature_a,
        "abort must restore feature-a"
    );
    assert!(
        !test_repo
            .commit_messages()
            .contains(&"A1 reworded".to_string()),
        "the amend must be undone, got: {:?}",
        test_repo.commit_messages()
    );
}

/// A reword that completes normally must not leave state behind for the paused
/// -operation guard to trip over.
#[test]
fn reword_without_conflict_leaves_no_state() {
    let test_repo = TestRepo::new();
    let c1 = test_repo.commit("First commit", "file1.txt");
    test_repo.commit("Second commit", "file2.txt");

    super::reword_commit(
        &test_repo.repo,
        &c1.to_string(),
        Some("Reworded first".to_string()),
        &[],
    )
    .unwrap();

    assert!(
        !state_path(&test_repo).exists(),
        "a clean reword must clear its state file"
    );
}

#[test]
fn reword_refuses_when_the_replay_is_dropped() {
    // git drops a commit whose changes the base already has, yet still honors
    // its `edit` line and stops on the commit below — rewording there would
    // rewrite that one and lose the target.
    let (t, target) = crate::core::test_helpers::repo_with_dropped_replay();
    let head_before = t.head_oid();
    let alpha_before = t.get_branch_target("alpha");

    let err = super::reword_commit(
        &t.repo,
        &target.to_string(),
        Some("New message".to_string()),
        &[],
    )
    .unwrap_err()
    .to_string();

    assert!(err.contains("is redundant"), "{err}");
    assert_eq!(t.head_oid(), head_before, "{err}");
    assert_eq!(t.get_branch_target("alpha"), alpha_before, "{err}");
    assert!(!crate::git::rebase_is_in_progress(t.repo.path()), "{err}");
}

#[test]
fn reword_refuses_when_the_upstream_cherry_picked_the_target() {
    // A cherry-pick upstream keeps the author and message, so the commit the
    // rebase stops on looks exactly like the target: only git reporting the
    // empty replay gives the drop away.
    let (t, target) = crate::core::test_helpers::repo_with_cherry_picked_replay();
    let head_before = t.head_oid();
    let alpha_before = t.get_branch_target("alpha");

    let err = super::reword_commit(
        &t.repo,
        &target.to_string(),
        Some("New message".to_string()),
        &[],
    )
    .unwrap_err()
    .to_string();

    assert!(err.contains("is redundant"), "{err}");
    assert_eq!(t.head_oid(), head_before, "{err}");
    assert_eq!(t.get_branch_target("alpha"), alpha_before, "{err}");
    assert!(!crate::git::rebase_is_in_progress(t.repo.path()), "{err}");
}

#[test]
fn reword_gets_past_a_redundant_commit_below_the_target() {
    // Only the commit being rewritten has to survive the replay: one below it
    // whose changes are already upstream is dropped, as it always was, and the
    // reword goes through.
    let (t, _redundant, keeper) = crate::core::test_helpers::repo_with_a_redundant_commit_below();

    super::reword_commit(
        &t.repo,
        &keeper.to_string(),
        Some("Reworded".to_string()),
        &[],
    )
    .unwrap();

    assert_eq!(t.branch_commit_summary("alpha"), "Reworded");
    assert!(!t.commit_messages().contains(&"branch change".to_string()));
    assert!(!crate::git::rebase_is_in_progress(t.repo.path()));
}

#[test]
fn reword_gets_past_a_redundant_commit_above_the_target() {
    // The rebase meets the redundant commit after the amend, on the `continue`
    // rather than the first run — a stop there is not a conflict either.
    let (t, keeper) = crate::core::test_helpers::repo_with_a_redundant_commit_above();

    super::reword_commit(
        &t.repo,
        &keeper.to_string(),
        Some("Reworded".to_string()),
        &[],
    )
    .unwrap();

    assert!(t.commit_messages().contains(&"Reworded".to_string()));
    assert!(!t.commit_messages().contains(&"branch change".to_string()));
    assert!(!crate::git::rebase_is_in_progress(t.repo.path()));
    assert!(!t.repo.path().join("loom").join("state.json").exists());
}

#[test]
fn reword_works_with_a_short_core_abbrev() {
    // `core.abbrev` decides how long the hashes in a rebase todo are; matching
    // them must not assume a minimum length.
    let t = TestRepo::new_with_remote();
    t.set_config("core.abbrev", "4");
    let c1 = t.commit("First commit", "file1.txt");
    t.commit("Second commit", "file2.txt");

    super::reword_commit(&t.repo, &c1.to_string(), Some("Reworded".to_string()), &[]).unwrap();

    assert_eq!(t.get_subject(1), "Reworded");
}

// ── Change-Id ────────────────────────────────────────────────────────────

const CHANGE_ID: &str = "I0123456789abcdef0123456789abcdef01234567";

#[test]
fn reword_with_message_keeps_the_change_id() {
    let test_repo = TestRepo::new();
    let c1_oid = test_repo.commit(&format!("First\n\nChange-Id: {CHANGE_ID}\n"), "file1.txt");
    test_repo.commit("Second", "file2.txt");

    super::reword_commit(
        &test_repo.repo,
        &c1_oid.to_string(),
        Some("Updated first".to_string()),
        &[],
    )
    .unwrap();

    assert_eq!(
        test_repo.get_message(1),
        format!("Updated first\n\nChange-Id: {CHANGE_ID}")
    );
}

#[test]
fn reword_with_editor_restores_a_dropped_change_id() {
    let test_repo = TestRepo::new();
    let c1_oid = test_repo.commit(&format!("First\n\nChange-Id: {CHANGE_ID}\n"), "file1.txt");
    test_repo.commit("Second", "file2.txt");
    test_repo.set_fake_editor("Reworded by editor");

    super::reword_commit(&test_repo.repo, &c1_oid.to_string(), None, &[]).unwrap();

    assert_eq!(
        test_repo.get_message(1),
        format!("Reworded by editor\n\nChange-Id: {CHANGE_ID}")
    );
    assert_eq!(test_repo.get_message(0), "Second");
}

/// A Change-Id written in the editor is deliberate: it wins over the old one.
#[test]
fn reword_with_editor_keeps_a_change_id_the_editor_wrote() {
    let test_repo = TestRepo::new();
    let c1_oid = test_repo.commit(&format!("First\n\nChange-Id: {CHANGE_ID}\n"), "file1.txt");
    let other = "I9999999999999999999999999999999999999999";
    test_repo.set_fake_editor(&format!("Reworded by editor\n\nChange-Id: {other}"));

    super::reword_commit(&test_repo.repo, &c1_oid.to_string(), None, &[]).unwrap();

    assert_eq!(
        test_repo.get_message(0),
        format!("Reworded by editor\n\nChange-Id: {other}")
    );
}

#[test]
fn reword_mints_a_change_id_for_a_commit_without_one() {
    let test_repo = TestRepo::new();
    let c1_oid = test_repo.commit("First", "file1.txt");

    super::reword_commit(
        &test_repo.repo,
        &c1_oid.to_string(),
        Some("Updated first".to_string()),
        &[],
    )
    .unwrap();

    let msg = test_repo.get_message(0);
    assert!(msg.starts_with("Updated first\n\nChange-Id: I"), "{msg}");

    test_repo.set_config("loom.changeId", "false");
    let c2_oid = test_repo.commit("Plain", "file2.txt");
    super::reword_commit(
        &test_repo.repo,
        &c2_oid.to_string(),
        Some("Still plain".to_string()),
        &[],
    )
    .unwrap();
    assert_eq!(test_repo.get_message(0), "Still plain");
}

/// A state file written when the fields were `display` and `new_display`
/// still resumes.
#[test]
fn after_continue_reads_a_state_file_with_the_old_field_names() {
    let test_repo = TestRepo::new();
    let context = serde_json::json!({ "display": "abc1234", "new_display": "def5678" });

    let ctx: super::RewordContext = serde_json::from_value(context.clone()).unwrap();
    assert_eq!(ctx.original, "abc1234");
    assert_eq!(ctx.new_hash.as_deref(), Some("def5678"));
    let rollback = crate::core::transaction::Rollback::default();
    super::after_continue(&test_repo.workdir(), &rollback, &context).unwrap();
}

/// Regression: the autostash replay unstages a staged *modification*, so a
/// reword that succeeded has to put the index back too.
#[test]
fn reword_keeps_staging_on_success() {
    let t = TestRepo::new_with_remote();
    t.commit("First", "first.txt");
    let c2 = t.commit("Second", "second.txt");
    t.commit("Third", "third.txt");
    t.write_file("first.txt", "staged edit\n");
    t.write_file("brand-new.txt", "new\n");
    t.stage_files(&["first.txt", "brand-new.txt"]);
    let before = t.status_porcelain();

    super::reword_commit(
        &t.repo,
        &c2.to_string(),
        Some("Second, reworded".to_string()),
        &[],
    )
    .unwrap();

    assert_eq!(t.status_porcelain(), before);
}

/// `loom continue` finishes the rebase, so it owns the restore the `Completed`
/// arm would have done.
#[test]
fn reword_keeps_staging_across_continue() {
    let test_repo = TestRepo::new_with_remote();
    let a1 = woven_repo_with_hand_resolved_merge(&test_repo);

    test_repo.write_file("bystander.txt", "bystander\n");
    test_repo.stage_files(&["bystander.txt"]);
    test_repo.commit_staged("Bystander");
    test_repo.write_file("bystander.txt", "bystander\nstaged edit\n");
    test_repo.write_file("brand-new.txt", "new\n");
    test_repo.stage_files(&["bystander.txt", "brand-new.txt"]);
    let before = test_repo.status_porcelain();

    super::reword_commit(
        &test_repo.repo,
        &a1.to_string(),
        Some("A1 reworded".to_string()),
        &[],
    )
    .unwrap();
    assert!(crate::git::rebase_is_in_progress(test_repo.repo.path()));

    test_repo.write_file("shared.txt", "first\nfrom-a\nfrom-b\nlast\n");
    test_repo.stage_files(&["shared.txt"]);
    let workdir = test_repo.workdir();
    crate::resume::continue_cmd(&workdir, test_repo.repo.path()).unwrap();

    assert!(!crate::git::rebase_is_in_progress(test_repo.repo.path()));
    assert_eq!(test_repo.status_porcelain(), before);
}

// ── Forwarded git arguments (Spec 021) ──────────────────────────────────

#[test]
fn reword_forwards_to_the_amend() {
    let test_repo = TestRepo::new();
    let c1 = test_repo.commit("First commit", "file1.txt");
    test_repo.commit("Second commit", "file2.txt");

    super::reword_commit(
        &test_repo.repo,
        &c1.to_string(),
        Some("Reworded".to_string()),
        &["--author=Someone Else <else@example.com>"],
    )
    .unwrap();

    let author = crate::git::run_git_stdout(
        &test_repo.workdir(),
        &["log", "-1", "--format=%an", "HEAD~1"],
    )
    .unwrap();
    assert_eq!(author.trim(), "Someone Else");
    assert_eq!(test_repo.get_subject(1), "Reworded");
    assert_eq!(test_repo.get_subject(0), "Second commit");
}

#[test]
fn renaming_a_branch_rejects_the_separator() {
    let test_repo = TestRepo::new();
    test_repo.create_branch("feature");

    let err = test_repo
        .in_dir(|| {
            super::run(
                "feature".to_string(),
                Some("renamed".to_string()),
                vec!["--no-verify".to_string()],
            )
        })
        .unwrap_err();

    assert!(err.to_string().contains("runs no `git commit`"), "{err}");
}

#[cfg(unix)]
#[test]
fn reword_skips_the_commit_msg_hook_with_no_verify() {
    let build = || {
        let test_repo = TestRepo::new();
        let c1 = test_repo.commit("First commit", "file1.txt");
        test_repo.commit("Second commit", "file2.txt");
        test_repo.install_hook("commit-msg", "exit 1\n");
        (test_repo, c1)
    };
    let reword = |test_repo: &TestRepo, c1: git2::Oid, opts: &[&str]| {
        super::reword_commit(
            &test_repo.repo,
            &c1.to_string(),
            Some("Reworded".to_string()),
            opts,
        )
    };

    let (test_repo, c1) = build();
    assert!(reword(&test_repo, c1, &[]).is_err());

    let (test_repo, c1) = build();
    reword(&test_repo, c1, &["--no-verify"]).unwrap();
    assert_eq!(test_repo.get_subject(1), "Reworded");
}

#[test]
fn reword_without_upstream_refuses_to_replay_a_merge() {
    // The linear todo used to `pick` the merge, which git rejects, and the user
    // only saw "rebase stopped" (#441).
    let (t, target) = crate::core::test_helpers::repo_with_merge_above_no_upstream();
    t.write_file("a.txt", "staged edit\n");
    t.stage_files(&["a.txt"]);
    let status_before = t.status_porcelain();
    let head_before = t.head_oid();

    let err = super::reword_commit(&t.repo, &target.to_string(), Some("New".to_string()), &[])
        .unwrap_err()
        .to_string();

    assert!(err.contains("Cannot replay merge"), "{err}");
    assert_eq!(t.head_oid(), head_before, "{err}");
    assert!(!crate::git::rebase_is_in_progress(t.repo.path()), "{err}");
    assert_eq!(t.status_porcelain(), status_before, "{err}");
}

#[test]
fn reword_without_upstream_rewrites_above_a_merge() {
    let (t, _) = crate::core::test_helpers::repo_with_merge_above_no_upstream();
    let merge = t.head_oid();
    // Through git: the merge left the fixture's cached index stale.
    t.write_file("top.txt", "top\n");
    t.stage_files(&["top.txt"]);
    t.commit_staged("Top");
    let top = t.head_oid();

    super::reword_commit(
        &t.repo,
        &top.to_string(),
        Some("Top, reworded".to_string()),
        &[],
    )
    .unwrap();

    assert_eq!(t.get_subject(0), "Top, reworded");
    assert_eq!(t.get_oid(1), merge);
}

#[test]
fn reword_without_upstream_reports_a_target_off_head() {
    let (t, target) = crate::core::test_helpers::repo_with_merge_above_no_upstream();
    let sig = git2::Signature::now("Test", "test@example.com").unwrap();
    let parent = t.find_commit(target);
    let tree = parent.tree().unwrap();
    let off_head = t
        .repo
        .commit(None, &sig, &sig, "Off HEAD", &tree, &[&parent])
        .unwrap();
    let head_before = t.head_oid();

    let err = super::reword_commit(&t.repo, &off_head.to_string(), Some("New".to_string()), &[])
        .unwrap_err()
        .to_string();

    assert!(
        err.contains("is not one of the commits loom rewrites"),
        "{err}"
    );
    assert_eq!(t.head_oid(), head_before, "{err}");
}

#[test]
fn reword_on_a_detached_head_rewrites_linearly() {
    // Spec 003: rewording by hash works in any Git repository.
    let t = TestRepo::new_with_remote();
    let c1 = t.commit("First", "first.txt");
    t.commit("Second", "second.txt");
    t.set_detached_head(t.head_oid());

    super::reword_commit(&t.repo, &c1.to_string(), Some("New".to_string()), &[]).unwrap();

    assert_eq!(t.get_subject(1), "New");
}

#[test]
fn reword_with_an_upstream_gone_rewrites_linearly() {
    let t = TestRepo::new_with_remote();
    let c1 = t.commit("First", "first.txt");
    t.commit("Second", "second.txt");
    t.repo
        .find_reference("refs/remotes/origin/main")
        .unwrap()
        .delete()
        .unwrap();

    super::reword_commit(&t.repo, &c1.to_string(), Some("New".to_string()), &[]).unwrap();

    assert_eq!(t.get_subject(1), "New");
    assert!(t.is_on_branch());
}

#[test]
fn reword_on_an_integration_branch_reports_why_the_weave_cannot_be_built() {
    // On an integration branch the linear todo hid why the weave failed (#441).
    let t = TestRepo::new_with_remote();
    let c1 = t.commit("First", "first.txt");
    t.commit("Second", "second.txt");
    let sig = git2::Signature::now("Test", "test@example.com").unwrap();
    let empty_tree = t.repo.treebuilder(None).unwrap().write().unwrap();
    let empty_tree = t.repo.find_tree(empty_tree).unwrap();
    let unrelated = t
        .repo
        .commit(None, &sig, &sig, "Unrelated", &empty_tree, &[])
        .unwrap();
    t.repo
        .reference(
            "refs/remotes/origin/main",
            unrelated,
            true,
            "unrelated upstream",
        )
        .unwrap();
    t.write_file("first.txt", "staged edit\n");
    t.stage_files(&["first.txt"]);
    let status_before = t.status_porcelain();
    let head_before = t.head_oid();

    let err = super::reword_commit(&t.repo, &c1.to_string(), Some("New".to_string()), &[])
        .unwrap_err()
        .to_string();

    assert!(err.contains("shares no history"), "{err}");
    assert_eq!(t.head_oid(), head_before, "{err}");
    assert!(!crate::git::rebase_is_in_progress(t.repo.path()), "{err}");
    assert_eq!(t.status_porcelain(), status_before, "{err}");
}

#[test]
fn reword_refuses_an_octopus_merge() {
    // The weave rebuilt the merge from `feat1` alone, dropping `feat2` (#450).
    let (t, int1) = crate::core::test_helpers::repo_with_octopus_merge();
    let head_before = t.head_oid();

    let err = super::reword_commit(&t.repo, &int1.to_string(), Some("New".to_string()), &[])
        .unwrap_err()
        .to_string();

    assert!(err.contains("octopus"), "{err}");
    assert_eq!(t.head_oid(), head_before, "{err}");
}

// ── Killed while the editor is open (#440) ──────────────────────────────

/// The editor runs inside the paused rebase, so the state `loom abort` needs
/// has to be on disk before it opens.
#[test]
fn reword_saves_its_state_before_the_editor_opens() {
    let t = TestRepo::new();
    let c1 = t.commit("First", "first.txt");
    t.commit("Second", "second.txt");
    t.write_file("first.txt", "staged edit\n");
    t.stage_files(&["first.txt"]);
    let staged = crate::git::diff_cached(&t.workdir()).unwrap();

    // An editor that keeps a copy of whatever state file exists when it opens.
    let copy = t.repo.path().join("seen-by-editor.json");
    let as_sh = |p: &std::path::Path| p.to_str().unwrap().replace('\\', "/");
    t.set_config(
        "core.editor",
        &format!(
            "sh -c 'cp \"{}\" \"{}\"; echo edited > \"$1\"' --",
            as_sh(&state_path(&t)),
            as_sh(&copy)
        ),
    );

    super::reword_commit(&t.repo, &c1.to_string(), None, &[]).unwrap();

    let seen: crate::core::transaction::LoomState =
        serde_json::from_slice(&std::fs::read(&copy).unwrap()).unwrap();
    assert_eq!(seen.command, crate::core::transaction::Resumable::Reword);
    assert_eq!(seen.rollback.saved_staged_patch, staged);
    assert_eq!(t.get_subject(1), "edited");
    assert!(!state_path(&t).exists());
}

/// What a loom killed in the editor leaves: the state written before the
/// rebase, with no `new_hash`, and the rebase paused at its `edit`.
fn reword_killed_in_the_editor(t: &TestRepo, target: git2::Oid) {
    let workdir = t.workdir();
    let git_dir = t.repo.path().to_path_buf();
    let ctx = super::RewordContext {
        original: target.to_string(),
        new_hash: None,
    };
    super::save_state(&git_dir, &crate::git::diff_cached(&workdir).unwrap(), &ctx).unwrap();
    crate::core::weave::start_edit_rebase(&t.repo, &workdir, target).unwrap();
    assert!(crate::git::rebase_is_in_progress(&git_dir));
}

/// The issue's repro: the staged change must come back staged.
#[test]
fn abort_after_a_reword_killed_in_the_editor_restores_the_index() {
    let t = TestRepo::new();
    let c1 = t.commit("First", "first.txt");
    t.commit("Second", "second.txt");
    t.write_file("first.txt", "staged edit\n");
    t.stage_files(&["first.txt"]);
    let before = t.status_porcelain();
    let head = t.head_oid();
    reword_killed_in_the_editor(&t, c1);

    crate::resume::abort_cmd(&t.workdir(), t.repo.path()).unwrap();

    assert!(!crate::git::rebase_is_in_progress(t.repo.path()));
    assert!(!state_path(&t).exists());
    assert_eq!(t.head_oid(), head);
    assert_eq!(t.status_porcelain(), before);
}

/// Nothing was amended, so the continue replays the history as it was and
/// the index comes back as the user had it.
#[test]
fn continue_after_a_reword_killed_in_the_editor_keeps_the_message() {
    let t = TestRepo::new();
    let c1 = t.commit("First", "first.txt");
    t.commit("Second", "second.txt");
    t.write_file("first.txt", "staged edit\n");
    t.stage_files(&["first.txt"]);
    let before = t.status_porcelain();
    let head = t.head_oid();
    reword_killed_in_the_editor(&t, c1);

    crate::resume::continue_cmd(&t.workdir(), t.repo.path()).unwrap();

    assert!(!crate::git::rebase_is_in_progress(t.repo.path()));
    assert!(!state_path(&t).exists());
    assert_eq!(t.head_oid(), head, "nothing was amended, so nothing moved");
    assert_eq!(t.get_subject(1), "First");
    assert_eq!(t.status_porcelain(), before);
}

/// With a foreign branch checked out, no integration branch guarded its
/// commits: the linear replay advanced the colleague's ref.
#[test]
fn reword_refuses_a_commit_of_the_checked_out_foreign_branch() {
    let test_repo = TestRepo::new();
    test_repo.commit("Base", "base.txt");
    test_repo.create_branch("theirs");
    test_repo.switch_branch("theirs");
    test_repo.commit("T1", "t1.txt");
    let tip = test_repo.commit("T2", "t2.txt");
    crate::core::foreign::mark(&test_repo.workdir(), "theirs").unwrap();

    let err = super::reword_commit(&test_repo.repo, &tip.to_string(), Some("New".into()), &[])
        .unwrap_err()
        .to_string();

    assert!(err.contains("Branch `theirs` is foreign"), "{err}");
    assert_eq!(test_repo.head_oid(), tip);
}

#[test]
fn reword_refuses_a_published_commit_of_the_checked_out_foreign_branch() {
    let test_repo = TestRepo::new_with_remote();
    let workdir = test_repo.workdir();
    let base = test_repo.find_remote_branch_target("origin/main");
    let tip = test_repo.branch_with_commits("theirs", base, &["T1"]);
    crate::git::run_git(&workdir, &["push", "-q", "-u", "origin", "theirs"]).unwrap();
    crate::core::foreign::mark(&workdir, "theirs").unwrap();
    test_repo.switch_branch("theirs");

    let err = super::reword_commit(&test_repo.repo, &tip.to_string(), Some("New".into()), &[])
        .unwrap_err()
        .to_string();

    assert!(err.contains("Branch `theirs` is foreign"), "{err}");
    assert_eq!(test_repo.get_branch_target("theirs"), tip);
}
