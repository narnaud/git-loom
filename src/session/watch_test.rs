use super::*;
use crate::core::test_helpers::TestRepo;
use crate::session::tree_watch::QUIET;

#[test]
fn a_changed_fingerprint_is_due_at_the_next_poll_only() {
    let t0 = Instant::now();
    let mut watch = Watch::new(1, t0);
    assert!(!watch.due(t0 + INTERVAL / 2, || 2), "before the first poll");
    assert!(!watch.due(t0 + INTERVAL, || 1), "unchanged");
    assert!(
        !watch.due(t0 + INTERVAL * 3 / 2, || 2),
        "within the interval"
    );
    assert!(watch.due(t0 + INTERVAL * 2, || 2));
}

#[test]
fn a_load_records_its_fingerprint_and_restarts_the_interval() {
    let t0 = Instant::now();
    let mut watch = Watch::new(1, t0);
    watch.loaded(2, t0 + INTERVAL);
    assert!(
        !watch.due(t0 + INTERVAL * 3 / 2, || 3),
        "within the interval"
    );
    assert!(!watch.due(t0 + INTERVAL * 2, || 2), "own change");
    assert!(watch.due(t0 + INTERVAL * 4, || 3));
}

#[test]
fn fs_stamp_changes_with_head_refs_and_the_common_dir() {
    let dir = tempfile::tempdir().unwrap();
    let common = dir.path().join("common");
    let git = common.join("worktrees/w");
    std::fs::create_dir_all(common.join("refs/heads")).unwrap();
    std::fs::create_dir_all(&git).unwrap();
    std::fs::write(git.join("commondir"), "../..\n").unwrap();
    std::fs::write(git.join("HEAD"), "ref: refs/heads/x").unwrap();
    std::fs::write(common.join("refs/heads/x"), "1\n").unwrap();

    let before = fs_stamp(&git);
    assert!(
        before
            .iter()
            .any(|(p, s)| p.ends_with("refs/heads/x") && s.is_some())
    );
    assert_eq!(before, fs_stamp(&git));

    std::fs::write(common.join("refs/heads/x"), "22\n").unwrap();
    assert_ne!(before, fs_stamp(&git), "ref in the common dir");
    let after_ref = fs_stamp(&git);
    let head = git.join("HEAD");
    std::fs::write(&head, "ref: refs/heads/yy").unwrap();
    assert_ne!(after_ref, fs_stamp(&git), "HEAD");

    let set_mtime = |path: &Path, secs| {
        std::fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(secs))
            .unwrap();
    };
    let ref_x = common.join("refs/heads/x");
    set_mtime(&ref_x, 1_000);
    let same_mtime = fs_stamp(&git);
    std::fs::write(&ref_x, "33\n").unwrap();
    set_mtime(&ref_x, 1_000);
    assert_ne!(
        same_mtime,
        fs_stamp(&git),
        "same length and mtime, other ref"
    );
    let with_x = fs_stamp(&git);
    std::fs::remove_file(&ref_x).unwrap();
    assert_ne!(with_x, fs_stamp(&git), "deleted ref");

    let index = git.join("index");
    std::fs::write(&index, "a").unwrap();
    let before_index = fs_stamp(&git);
    std::fs::write(&index, "b").unwrap();
    set_mtime(&index, 2_000);
    assert_ne!(before_index, fs_stamp(&git), "same length, other mtime");
}

#[test]
fn fs_stamp_changes_with_the_linked_worktrees() {
    let repo = TestRepo::new_with_remote();
    let git = repo.workdir().join(".git");
    let before = fs_stamp(&git);

    let path = repo.add_worktree("work-loose", &["--detach", "origin/main"]);
    let added = fs_stamp(&git);
    assert_ne!(before, added, "added, no ref moving");

    let moved = path.with_file_name("work-moved");
    let (from, to) = (path.to_str().unwrap(), moved.to_str().unwrap());
    crate::git::run_git(&repo.workdir(), &["worktree", "move", from, to]).unwrap();
    assert_ne!(added, fs_stamp(&git), "moved");

    crate::git::run_git(&repo.workdir(), &["worktree", "remove", to]).unwrap();
    assert_eq!(before, fs_stamp(&git), "removed");
}

#[test]
fn a_pause_a_check_finds_shows_once_the_repo_holds_still_at_it() {
    let t0 = Instant::now();
    let mut auto = AutoReload::new(Default::default(), Path::new("nowhere"), t0);
    let first = (vec![(PathBuf::from("HEAD"), None)], None);
    let moved = (Vec::new(), None);

    assert!(!auto.steady_pause(&first, t0), "first seen");
    assert!(
        !auto.steady_pause(&moved, t0 + INTERVAL / 2),
        "the repo moved since"
    );
    assert!(
        !auto.steady_pause(&moved, t0 + INTERVAL),
        "still, but not for an interval"
    );
    assert_eq!(auto.due(t0 + INTERVAL), None, "a whole interval after it");
    assert_eq!(auto.due(t0 + INTERVAL * 3 / 2), Some(Due::Repo));
    assert!(auto.steady_pause(&moved, t0 + INTERVAL * 3 / 2));
}

#[test]
fn a_read_that_failed_is_due_again_once_the_tree_holds_still() {
    let repo = TestRepo::new_with_remote();
    let git_dir = repo.repo.path().to_path_buf();
    let mut auto = AutoReload::new(repo_stamp(&git_dir), &git_dir, Instant::now());
    assert!(auto.watch_tree(&repo.workdir()));

    let _ = auto.reading();
    assert!(auto.failed("cannot read"));

    assert_eq!(auto.due(Instant::now() + QUIET), Some(Due::Tree));
}

#[test]
fn a_read_that_failed_as_the_repo_moved_is_left_to_the_poll() {
    let repo = TestRepo::new_with_remote();
    let git_dir = repo.repo.path().to_path_buf();
    let stale = (vec![(PathBuf::from("x"), None)], None);
    let mut auto = AutoReload::new(stale, &git_dir, Instant::now());
    assert!(auto.watch_tree(&repo.workdir()));

    let _ = auto.reading();
    assert!(auto.failed("cannot read"));

    let tree = auto.tree.as_mut().unwrap();
    assert!(!tree.settled(Instant::now() + QUIET));
}

#[test]
fn a_failure_a_check_meets_again_is_told_once() {
    let mut auto = AutoReload::new(Default::default(), Path::new("nowhere"), Instant::now());

    assert!(auto.failed("not an integration branch"));
    assert!(!auto.failed("not an integration branch"));
    assert!(auto.failed("another"));
    auto.loaded(Default::default(), Instant::now());
    assert!(auto.failed("another"), "a read landed since");
}

#[test]
fn the_working_tree_alone_changed_is_due_quietly_and_the_repo_aloud() {
    let repo = crate::core::test_helpers::TestRepo::new_with_remote();
    let git_dir = repo.repo.path().to_path_buf();
    let mut auto = AutoReload::new(repo_stamp(&git_dir), &git_dir, Instant::now());
    assert!(auto.watch_tree(&repo.workdir()));
    // Before the poll is due: the tree alone can say so.
    let soon = || Instant::now() + Duration::from_secs(1);
    let told = |auto: &mut AutoReload| {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(due) = auto.due(soon()) {
                return Some(due);
            }
            if Instant::now() > deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    };

    repo.write_file("a.txt", "a\n");
    assert_eq!(told(&mut auto), Some(Due::Tree));
    repo.write_file("b.txt", "b\n");
    repo.stage_files(&["b.txt"]);
    assert_eq!(told(&mut auto), Some(Due::Repo), "the index moved");
}

/// A read of the working tree at most once an interval, the first one
/// after a quiet one at once.
#[test]
fn a_file_written_on_and_on_reads_the_tree_once_an_interval() {
    let repo = TestRepo::new_with_remote();
    let git_dir = repo.repo.path().to_path_buf();
    let mut auto = AutoReload::new(repo_stamp(&git_dir), &git_dir, Instant::now());
    assert!(auto.watch_tree(&repo.workdir()));
    // The OS tells a change on a thread of its own.
    let told = |auto: &mut AutoReload, from: Instant| {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let now = Instant::now().max(from) + QUIET;
            if auto.due(now) == Some(Due::Tree) {
                return Some(now);
            }
            if Instant::now() > deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    repo.write_file("a.txt", "a\n");
    let first = told(&mut auto, Instant::now()).expect("told");

    repo.write_file("a.txt", "b\n");
    std::thread::sleep(Duration::from_millis(500));
    let soon = Instant::now() + QUIET;
    assert!(
        soon < first + INTERVAL,
        "the machine is too slow for this test"
    );
    assert_eq!(auto.due(soon), None, "within the interval");

    assert!(told(&mut auto, first + INTERVAL).is_some());
}
