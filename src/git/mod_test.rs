use super::resolve_loom_exe;

/// An installed binary is itself: nothing above it is a `deps` directory. The
/// path need not exist — this branch never looks at the filesystem.
#[test]
fn an_installed_binary_resolves_to_itself() {
    let exe = std::path::Path::new("/usr/local/bin/git-loom");

    assert_eq!(resolve_loom_exe(exe).unwrap(), exe);
}

/// A test harness resolves to the real binary one level up.
#[test]
fn a_test_harness_resolves_to_the_built_binary() {
    let dir = tempfile::tempdir().unwrap();
    let deps = dir.path().join("deps");
    std::fs::create_dir(&deps).unwrap();
    let built = dir
        .path()
        .join(format!("git-loom{}", std::env::consts::EXE_SUFFIX));
    std::fs::write(&built, "").unwrap();

    let resolved = resolve_loom_exe(&deps.join("git_loom-0123456789abcdef")).unwrap();

    assert_eq!(resolved, built);
}

/// Cargo's per-unit layout keeps the harness four levels below the binary.
#[test]
fn a_test_harness_in_the_per_unit_layout_resolves_to_the_built_binary() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("build/git-loom/0123456789abcdef/out");
    std::fs::create_dir_all(&out).unwrap();
    let built = dir
        .path()
        .join(format!("git-loom{}", std::env::consts::EXE_SUFFIX));
    std::fs::write(&built, "").unwrap();

    let resolved = resolve_loom_exe(&out.join("git_loom-0123456789abcdef")).unwrap();

    assert_eq!(resolved, built);
}

/// An `out` directory that is not cargo's is no harness.
#[test]
fn a_binary_in_some_other_out_directory_resolves_to_itself() {
    let exe = std::path::Path::new("/opt/tools/a/b/out/git-loom");

    assert_eq!(resolve_loom_exe(exe).unwrap(), exe);
}

/// Without that binary the harness must not be offered in its place: git would
/// run it as the rebase sequence editor and get an argument parser instead.
#[test]
fn a_test_harness_without_the_built_binary_errors() {
    let dir = tempfile::tempdir().unwrap();
    let deps = dir.path().join("deps");
    std::fs::create_dir(&deps).unwrap();
    let harness = deps.join("git_loom-0123456789abcdef");

    let err = resolve_loom_exe(&harness).expect_err("the built binary is missing");

    let msg = err.to_string();
    assert!(msg.contains("git-loom"), "unexpected error: {msg}");
    assert!(msg.contains("cargo build"), "unexpected error: {msg}");
    assert!(
        !msg.contains("git_loom-0123456789abcdef"),
        "the harness path is not the one to build: {msg}"
    );
}

/// Paths with nothing above them to inspect: a root, which has no parent at
/// all, and a bare name, whose parent is empty rather than absent.
#[test]
fn a_path_with_no_directory_above_it_resolves_to_itself() {
    for exe in [std::path::Path::new("/"), std::path::Path::new("git-loom")] {
        assert_eq!(resolve_loom_exe(exe).unwrap(), exe, "for {}", exe.display());
    }
}

/// Both sides of the record count, so the commits that add and remove a
/// submodule are recognised as well as the one that bumps it.
#[test]
fn commit_gitlinks_covers_add_bump_and_remove() {
    use crate::core::test_helpers::TestRepo;

    let test_repo = TestRepo::new();
    let (_first, second) = test_repo.add_submodule("Data");
    test_repo.write_file("plain.txt", "plain");
    test_repo.stage_files(&["plain.txt"]);
    test_repo.commit_staged("Add submodule");
    let added = test_repo.head_oid().to_string();

    test_repo.checkout_submodule("Data", second);
    test_repo.stage_files(&["Data"]);
    test_repo.commit_staged("Bump submodule");
    let bumped = test_repo.head_oid().to_string();

    crate::git::run_git(
        &test_repo.workdir(),
        &["rm", "-r", "-q", "--cached", "Data"],
    )
    .unwrap();
    test_repo.commit_staged("Remove submodule");
    let removed = test_repo.head_oid().to_string();

    let workdir = test_repo.workdir();
    for (label, oid, removes) in [
        ("added", &added, false),
        ("bumped", &bumped, false),
        ("removed", &removed, true),
    ] {
        let gitlinks = super::commit_gitlinks(&workdir, oid).unwrap();
        assert_eq!(
            gitlinks.get("Data"),
            Some(&removes),
            "{label} commit read the gitlink wrong"
        );
        assert!(
            !gitlinks.contains_key("plain.txt"),
            "{label} commit took a file"
        );
    }
}

#[test]
fn empty_stop_is_spelled_ask_before_git_2_45() {
    assert_eq!(super::empty_stop_for(Some((2, 45))), "stop");
    assert_eq!(super::empty_stop_for(Some((3, 0))), "stop");
    assert_eq!(super::empty_stop_for(Some((2, 44))), "ask");
    assert_eq!(super::empty_stop_for(Some((2, 43))), "ask");
    assert_eq!(super::empty_stop_for(None), "ask");
}

/// Under the TUI a credential prompt would hang behind the raw-mode screen.
#[test]
fn git_never_prompts_on_the_terminal_under_the_tui() {
    use crate::core::ui;
    use std::ffi::OsStr;

    // What the command sets, not what the child sees: an inherited
    // `GIT_TERMINAL_PROMPT=0` would pass the latter without the fix.
    let prompt_env = || {
        let command = super::captured_command(std::path::Path::new("."), &["status"]);
        command
            .get_envs()
            .find(|(key, _)| *key == OsStr::new("GIT_TERMINAL_PROMPT"))
            .and_then(|(_, value)| value)
            .map(|value| value.to_owned())
    };
    assert_eq!(prompt_env(), None);

    let (sender, _receiver) = std::sync::mpsc::channel();
    ui::install(sender, ui::test_words);
    let under_tui = prompt_env();
    ui::uninstall();
    assert_eq!(under_tui.as_deref(), Some(OsStr::new("0")));
}

/// `q` in `less` before the end of a long `loom show` must not report a failure.
#[test]
#[cfg(unix)]
fn a_pager_quit_is_not_a_failure() {
    use super::pager_quit_early;
    use std::process::Command;

    let status = |script: &str| Command::new("sh").args(["-c", script]).status().unwrap();

    assert!(pager_quit_early(status("kill -PIPE $$")));
    assert!(pager_quit_early(status("exit 141")));
    assert!(!pager_quit_early(status("exit 1")));
    assert!(!pager_quit_early(status("kill -TERM $$")));
}

/// Only a staged deletion whose path is still on disk is refused: the one a
/// reset overwrites. A submodule's checkout is a directory on disk too, but
/// nothing sets its gitlink aside.
#[test]
fn only_a_staged_deletion_still_on_disk_is_refused() {
    use crate::core::test_helpers::TestRepo;

    let t = TestRepo::new();
    t.commit("gone", "gone.txt");
    t.commit("kept", "kept.txt");
    t.add_submodule("sub");
    t.commit_staged("Add sub");
    let workdir = t.workdir();
    super::run_git(&workdir, &["rm", "-q", "gone.txt"]).unwrap();
    super::remove_from_index(&workdir, "sub").unwrap();
    assert!(
        super::staged_deletions_on_disk(&workdir)
            .unwrap()
            .is_empty()
    );
    super::refuse_staged_deletions_on_disk(&workdir).unwrap();

    super::run_git(&workdir, &["rm", "-q", "--cached", "kept.txt"]).unwrap();

    assert_eq!(
        super::staged_deletions_on_disk(&workdir).unwrap(),
        ["kept.txt"]
    );
    let err = super::refuse_staged_deletions_on_disk(&workdir)
        .unwrap_err()
        .to_string();
    assert!(err.contains("`kept.txt`"), "{err}");
    assert!(
        !err.contains("`gone.txt`") && !err.contains("`sub`"),
        "{err}"
    );
}

/// A staged deletion whose name is not UTF-8 must still be found on disk: a
/// lossy decode would look for a name holding U+FFFD and report it absent.
/// Not on macOS: APFS and HFS+ refuse such a name (`EILSEQ`), so the fixture
/// cannot exist there.
#[test]
#[cfg(all(unix, not(target_os = "macos")))]
fn a_staged_deletion_with_a_non_utf8_name_is_still_found_on_disk() {
    use crate::core::test_helpers::TestRepo;
    use std::os::unix::ffi::OsStrExt;

    let t = TestRepo::new();
    let workdir = t.workdir();
    // Latin-1 `é`, which no UTF-8 decoder accepts.
    let name = std::ffi::OsStr::from_bytes(b"caf\xe9.txt");
    std::fs::write(workdir.join(name), "tracked\n").unwrap();
    let git = |args: &[&std::ffi::OsStr]| {
        let status = std::process::Command::new("git")
            .current_dir(&workdir)
            .args(args)
            .status()
            .unwrap();
        assert!(status.success());
    };
    git(&["add".as_ref(), "--".as_ref(), name]);
    t.commit_staged("Add a Latin-1 name");
    git(&[
        "rm".as_ref(),
        "-q".as_ref(),
        "--cached".as_ref(),
        "--".as_ref(),
        name,
    ]);

    assert_eq!(
        super::staged_deletions_on_disk(&workdir).unwrap(),
        ["caf\u{FFFD}.txt"]
    );
}

/// Where the platform cannot even name a file in those bytes, the check fails
/// closed: a refusal costs a retry, a miss costs the file.
#[test]
fn a_path_that_is_not_utf8_counts_as_on_disk_where_bytes_cannot_name_a_file() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("plain.txt"), "").unwrap();

    assert!(super::is_on_disk(dir.path(), b"plain.txt"));
    assert!(!super::is_on_disk(dir.path(), b"missing.txt"));
    assert_eq!(super::is_on_disk(dir.path(), b"caf\xe9.txt"), !cfg!(unix));
}

/// `update-ref` deletes a checked-out branch; `branch_delete_at` does not.
#[test]
fn branch_delete_at_refuses_a_branch_checked_out_in_a_worktree() {
    let test_repo = crate::core::test_helpers::TestRepo::new_with_remote();
    let tip = test_repo.head_oid();
    test_repo.create_branch_at("busy", &tip.to_string());
    test_repo.add_worktree("wt-busy", &["busy"]);

    assert!(super::branch_delete_at(&test_repo.workdir(), "busy", &tip.to_string()).is_err());
    assert!(test_repo.branch_exists("busy"));
}

/// `git branch -D` refuses a branch a paused `rebase --update-refs` in another
/// worktree still has to update; `update-ref -d` does not, so loom must.
#[test]
fn branch_delete_at_refuses_a_branch_a_rebase_elsewhere_will_update() {
    let t = crate::core::test_helpers::TestRepo::new_with_remote();
    let base = t.head_oid().to_string();
    t.create_branch_at("feat1", &base);
    t.switch_branch("feat1");
    t.commit("F1", "f1.txt");
    let feat1 = t.head_oid().to_string();
    t.create_branch_at("feat2", &feat1);
    t.switch_branch("feat2");
    t.commit("F2", "f2.txt");
    t.switch_branch("integration");
    let wt = t.add_worktree("wt-rebase", &["feat2"]);
    let editor = "sequence.editor=f() { { echo break; cat \"$1\"; } > \"$1.new\" && mv \"$1.new\" \"$1\"; }; f";
    super::run_git(&wt, &["-c", editor, "rebase", "-i", "--update-refs", &base]).unwrap();

    assert!(super::branch_delete_at(&t.workdir(), "feat1", &feat1).is_err());
    assert!(t.branch_exists("feat1"));
}

/// A branch that became a symbolic ref after it was vetted must not take the
/// branch it points at down with it.
#[test]
fn branch_delete_at_does_not_follow_a_symbolic_ref() {
    let t = crate::core::test_helpers::TestRepo::new_with_remote();
    let tip = t.head_oid().to_string();
    t.create_branch_at("g-topic", &tip);
    super::run_git(
        &t.workdir(),
        &[
            "symbolic-ref",
            "refs/heads/g-topic",
            "refs/heads/integration",
        ],
    )
    .unwrap();

    let _ = super::branch_delete_at(&t.workdir(), "g-topic", &tip);
    assert!(t.branch_exists("integration"));
}

/// `branch.g-topic.child.*` is branch `g-topic.child`'s config, not `g-topic`'s.
#[test]
fn branch_delete_at_leaves_the_config_of_a_dotted_sibling_alone() {
    let t = crate::core::test_helpers::TestRepo::new_with_remote();
    let tip = t.head_oid().to_string();
    t.create_branch_at("g-topic", &tip);
    t.create_branch_at("g-topic.child", &tip);
    let dir = t.workdir();
    super::run_git(&dir, &["config", "branch.g-topic.child.remote", "origin"]).unwrap();

    super::branch_delete_at(&dir, "g-topic", &tip).unwrap();
    assert!(!t.branch_exists("g-topic"));
    assert_eq!(
        super::run_git_stdout(&dir, &["config", "branch.g-topic.child.remote"])
            .unwrap()
            .trim(),
        "origin"
    );

    super::run_git(&dir, &["config", "branch.g-topic.remote", "origin"]).unwrap();
    t.create_branch_at("g-topic", &tip);
    super::branch_delete_at(&dir, "g-topic", &tip).unwrap();
    super::run_git(&dir, &["config", "--get", "branch.g-topic.remote"]).unwrap_err();
    super::run_git(&dir, &["config", "--get", "branch.g-topic.child.remote"]).unwrap();
}

/// The branch is gone once `update-ref` succeeds, so a config cleanup that
/// fails after it is not a failed deletion.
#[test]
fn branch_delete_at_succeeds_when_only_the_config_cleanup_fails() {
    let t = crate::core::test_helpers::TestRepo::new_with_remote();
    let tip = t.head_oid().to_string();
    t.create_branch_at("g-topic", &tip);
    let dir = t.workdir();
    super::run_git(&dir, &["config", "branch.g-topic.remote", "origin"]).unwrap();
    std::fs::write(dir.join(".git/config.lock"), "").unwrap();

    super::branch_delete_at(&dir, "g-topic", &tip).unwrap();
    assert!(!t.branch_exists("g-topic"));
}
