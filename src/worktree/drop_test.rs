use std::path::PathBuf;

use crate::core::test_helpers::TestRepo;
use crate::core::transaction::{self, LoomState, Resumable, Rollback};
use crate::git::run_git;

fn with_foo_worktree() -> (TestRepo, PathBuf) {
    let test_repo = TestRepo::new_with_remote();
    let path = test_repo.add_worktree("work-foo", &["-b", "integration-foo", "origin/main"]);
    (test_repo, path)
}

#[test]
fn drop_removes_worktree_and_branch() {
    let (test_repo, path) = with_foo_worktree();

    let result = test_repo.in_dir(|| super::run("foo".to_string(), false));
    assert!(result.is_ok(), "drop failed: {:?}", result.err());

    assert!(!path.exists());
    assert!(!test_repo.branch_exists("integration-foo"));
}

#[test]
fn drop_keeps_branch_holding_unique_commits() {
    let (test_repo, path) = with_foo_worktree();
    std::fs::write(path.join("loose.txt"), "x").unwrap();
    crate::git::run_git(&path, &["add", "loose.txt"]).unwrap();
    crate::git::run_git(&path, &["commit", "-q", "-m", "Loose"]).unwrap();

    let result = test_repo.in_dir(|| super::run("foo".to_string(), false));
    assert!(result.is_ok(), "drop failed: {:?}", result.err());

    assert!(!path.exists());
    assert!(test_repo.branch_exists("integration-foo"));
}

#[test]
fn drop_deletes_branch_whose_commits_live_on_feature_branches() {
    // integration-foo holds only the weave merge of feature-a.
    let (test_repo, path) = with_foo_worktree();
    let base = test_repo.find_remote_branch_target("origin/main");
    test_repo.create_branch_at("feature-a", &base.to_string());
    test_repo.switch_branch("feature-a");
    test_repo.commit("A1", "a1.txt");
    test_repo.switch_branch("integration");
    test_repo
        .in_dir_path(&path, || {
            crate::merge::run(Some("feature-a".to_string()), false)
        })
        .unwrap();

    test_repo
        .in_dir(|| super::run("foo".to_string(), false))
        .unwrap();

    assert!(!test_repo.branch_exists("integration-foo"));
    assert!(test_repo.branch_exists("feature-a"));
}

#[test]
fn drop_refuses_untracked_changes() {
    let (test_repo, path) = with_foo_worktree();
    std::fs::write(path.join("new.txt"), "x").unwrap();

    let err = test_repo
        .in_dir(|| super::run("foo".to_string(), false))
        .unwrap_err();

    assert!(err.to_string().contains("changes"), "got: {err}");
    assert!(path.join("new.txt").exists());
}

#[test]
fn drop_refuses_paused_operation() {
    let (test_repo, path) = with_foo_worktree();
    let git_dir = git2::Repository::open(&path).unwrap().path().to_path_buf();
    let state = LoomState {
        command: Resumable::Merge,
        rollback: Rollback::default(),
        protect: Vec::new(),
        targets: Vec::new(),
        skipped_fixups: Vec::new(),
        context: serde_json::Value::Null,
    };
    transaction::save(&git_dir, &state).unwrap();

    let err = test_repo
        .in_dir(|| super::run("foo".to_string(), false))
        .unwrap_err();

    assert!(err.to_string().contains("in progress"), "got: {err}");
    assert!(path.exists());
}

#[test]
fn drop_refuses_current_and_main_worktrees() {
    let (test_repo, path) = with_foo_worktree();

    let err = test_repo
        .in_dir_path(&path, || super::run("foo".to_string(), false))
        .unwrap_err();
    assert!(err.to_string().contains("you are in"), "got: {err}");

    let err = test_repo
        .in_dir_path(&path, || super::run("work".to_string(), false))
        .unwrap_err();
    assert!(err.to_string().contains("main worktree"), "got: {err}");
    assert!(path.exists());
}

#[test]
fn drop_keeps_a_checked_out_branch_it_did_not_create() {
    // feature-a is woven into integration, so no commit is unique to it: the
    // commit-count rule alone would delete it.
    let test_repo = TestRepo::new_with_remote();
    test_repo.commit("A1", "a1.txt");
    let oid = test_repo.head_oid();
    test_repo
        .in_dir(|| crate::branch::run(Some("feature-a".to_string()), Some(oid.to_string())))
        .unwrap();
    let path = test_repo.add_worktree("work-foo", &["feature-a"]);

    test_repo
        .in_dir(|| super::run("foo".to_string(), false))
        .unwrap();

    assert!(!path.exists());
    assert!(test_repo.branch_exists("feature-a"));
}

#[test]
fn drop_refuses_detached_head_with_loose_commits() {
    let test_repo = TestRepo::new_with_remote();
    let path = test_repo.add_worktree("work-foo", &["--detach", "origin/main"]);
    std::fs::write(path.join("loose.txt"), "x").unwrap();
    crate::git::run_git(&path, &["add", "loose.txt"]).unwrap();
    crate::git::run_git(&path, &["commit", "-q", "-m", "Loose"]).unwrap();

    let err = test_repo
        .in_dir(|| super::run("foo".to_string(), false))
        .unwrap_err();

    assert!(err.to_string().contains("detached HEAD"), "got: {err}");
    assert!(path.exists());
}

#[test]
fn drop_removes_detached_head_on_a_remote_commit() {
    let test_repo = TestRepo::new_with_remote();
    let path = test_repo.add_worktree("work-foo", &["--detach", "origin/main"]);

    test_repo
        .in_dir(|| super::run("foo".to_string(), false))
        .unwrap();

    assert!(!path.exists());
}

#[test]
fn drop_removes_detached_head_on_a_tagged_commit() {
    let test_repo = TestRepo::new_with_remote();
    let path = test_repo.add_worktree("work-foo", &["--detach", "origin/main"]);
    std::fs::write(path.join("release.txt"), "x").unwrap();
    crate::git::run_git(&path, &["add", "release.txt"]).unwrap();
    crate::git::run_git(&path, &["commit", "-q", "-m", "Release"]).unwrap();
    crate::git::run_git(&path, &["tag", "v1"]).unwrap();

    test_repo
        .in_dir(|| super::run("foo".to_string(), false))
        .unwrap();

    assert!(!path.exists());
}

#[test]
fn drop_refusal_hint_is_its_own_unindented_line() {
    let (test_repo, path) = with_foo_worktree();
    std::fs::write(path.join("new.txt"), "x").unwrap();

    let err = test_repo
        .in_dir(|| super::run("foo".to_string(), false))
        .unwrap_err();

    let msg = err.to_string();
    assert_eq!(msg.lines().count(), 2, "got: {msg}");
    assert!(msg.lines().all(|l| !l.starts_with(' ')), "got: {msg}");
}

#[test]
fn drop_sees_untracked_files_the_config_hides() {
    let (test_repo, path) = with_foo_worktree();
    crate::git::run_git(&path, &["config", "status.showUntrackedFiles", "no"]).unwrap();
    std::fs::write(path.join("notes.txt"), "x").unwrap();

    let err = test_repo
        .in_dir(|| super::run("foo".to_string(), false))
        .unwrap_err();

    assert!(err.to_string().contains("changes"), "got: {err}");
    assert!(path.join("notes.txt").exists());
}

/// Worktree `foo` with the submodule `libs/sub` cloned into its git dir.
fn with_submodule() -> (TestRepo, PathBuf) {
    let test_repo = TestRepo::new_with_remote();
    let workdir = test_repo.workdir();
    let origin = workdir.parent().unwrap().join("sub-origin");
    std::fs::create_dir(&origin).unwrap();
    run_git(&origin, &["init", "-q", "-b", "main"]).unwrap();
    std::fs::write(origin.join("one.txt"), "x").unwrap();
    run_git(&origin, &["add", "one.txt"]).unwrap();
    let commit = "-c user.name=Test -c user.email=test@test.com commit -q -m One";
    run_git(&origin, &commit.split(' ').collect::<Vec<_>>()).unwrap();

    let url = origin.display().to_string().replace('\\', "/");
    let allow_file = ["-c", "protocol.file.allow=always", "submodule"];
    let mut add = allow_file.to_vec();
    add.extend(["add", "-q", &url, "libs/sub"]);
    run_git(&workdir, &add).unwrap();
    run_git(&workdir, &["commit", "-q", "-m", "Add sub"]).unwrap();

    let path = test_repo.add_worktree("work-foo", &["-b", "integration-foo", "HEAD"]);
    let mut update = allow_file.to_vec();
    update.extend(["update", "-q", "--init"]);
    run_git(&path, &update).unwrap();
    (test_repo, path)
}

/// Drop `foo`, running `meanwhile` while its question is open, then answering
/// `yes`; returns the questions asked too.
fn drop_answering(
    test_repo: &TestRepo,
    yes: bool,
    meanwhile: impl Fn(),
) -> (anyhow::Result<()>, Vec<String>) {
    use crate::core::ui::{self, Answer, Request};

    test_repo.in_dir(|| {
        let (tx, rx) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            ui::install(tx, ui::test_words);
            let result = super::run("foo".to_string(), false);
            ui::uninstall();
            result
        });
        let mut asked = Vec::new();
        for request in rx {
            if let Request::Prompt { prompt, reply, .. } = request {
                asked.push(prompt);
                meanwhile();
                reply.send(Some(Answer::Bool(yes))).unwrap();
            }
        }
        (worker.join().unwrap(), asked)
    })
}

#[test]
fn drop_asks_before_deleting_submodule_clones() {
    let (test_repo, path) = with_submodule();

    let (result, asked) = drop_answering(&test_repo, false, || {});
    assert!(result.unwrap_err().is::<crate::core::ui::Cancelled>());
    assert_eq!(
        asked,
        [
            "Drop worktree `foo` and its submodules, with their unpushed commits, branches and stashes?"
        ]
    );
    assert!(path.join("libs/sub/one.txt").exists());
    assert!(test_repo.branch_exists("integration-foo"));

    drop_answering(&test_repo, true, || {}).0.unwrap();
    assert!(!path.exists());
}

#[test]
fn drop_sees_changes_made_while_it_asks() {
    let (test_repo, path) = with_submodule();
    let file = path.join("libs/sub/notes.txt");

    let (result, _) = drop_answering(&test_repo, true, || std::fs::write(&file, "x").unwrap());

    let err = result.unwrap_err().to_string();
    assert!(err.contains("uncommitted or untracked"), "got: {err}");
    assert!(file.exists());
}

/// Such a clone is in the worktree's directory, not in its git dir.
#[test]
fn drop_asks_for_a_submodule_cloned_in_place() {
    let (test_repo, path) = with_submodule();
    run_git(&path, &["submodule", "-q", "deinit", "--all"]).unwrap();
    let modules = git2::Repository::open(&path)
        .unwrap()
        .path()
        .join("modules");
    std::fs::remove_dir_all(modules).unwrap();
    run_git(&path.join("libs/sub"), &["init", "-q"]).unwrap();

    let (_, asked) = drop_answering(&test_repo, false, || {});

    assert_eq!(asked.len(), 1, "{asked:?}");
}

#[test]
fn drop_does_not_ask_for_a_submodule_never_cloned() {
    let (test_repo, _) = with_submodule();
    let path = test_repo.add_worktree("work-bar", &["-b", "integration-bar", "HEAD"]);

    test_repo
        .in_dir(|| super::run("bar".to_string(), false))
        .unwrap();

    assert!(!path.exists());
}

#[test]
fn drop_removes_worktree_with_clean_submodule() {
    let (test_repo, path) = with_submodule();

    test_repo
        .in_dir(|| super::run("foo".to_string(), true))
        .unwrap();

    assert!(!path.exists());
    assert!(test_repo.workdir().join("libs/sub/one.txt").exists());
}

#[test]
fn drop_removes_worktree_with_the_clone_of_a_removed_submodule() {
    let (test_repo, path) = with_submodule();
    run_git(&path, &["rm", "-q", "-f", "libs/sub"]).unwrap();
    run_git(&path, &["commit", "-q", "-m", "Remove sub"]).unwrap();

    test_repo
        .in_dir(|| super::run("foo".to_string(), true))
        .unwrap();

    assert!(!path.exists());
}

#[test]
fn drop_refuses_changes_in_a_submodule_the_config_ignores() {
    let (test_repo, path) = with_submodule();
    run_git(&path, &["config", "diff.ignoreSubmodules", "all"]).unwrap();

    for file in ["one.txt", "notes.txt"] {
        let file = path.join("libs/sub").join(file);
        std::fs::write(&file, "changed").unwrap();
        let err = test_repo
            .in_dir(|| super::run("foo".to_string(), true))
            .unwrap_err()
            .to_string();
        assert!(err.contains("uncommitted or untracked"), "got: {err}");
        assert!(file.exists());
        run_git(&path.join("libs/sub"), &["checkout", "-q", "."]).unwrap();
    }
}

#[test]
fn drop_sees_untracked_files_the_submodule_config_hides() {
    let (test_repo, path) = with_submodule();
    let sub = path.join("libs/sub");
    run_git(&sub, &["config", "status.showUntrackedFiles", "no"]).unwrap();
    std::fs::write(sub.join("notes.txt"), "x").unwrap();

    let err = test_repo
        .in_dir(|| super::run("foo".to_string(), true))
        .unwrap_err()
        .to_string();

    assert!(err.contains("uncommitted or untracked"), "got: {err}");
    assert!(sub.join("notes.txt").exists());
}
