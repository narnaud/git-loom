use super::*;
use crate::core::test_helpers::TestRepo;

/// Whether the watch tells a change within a few seconds: the OS delivers
/// its events on a thread of its own.
fn tells(watch: &mut TreeWatch) -> bool {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if watch.settled(Instant::now() + QUIET) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

/// What the watch tells half a second on: nothing, when it should not.
fn tells_by_then(watch: &mut TreeWatch) -> bool {
    std::thread::sleep(Duration::from_millis(500));
    watch.settled(Instant::now() + QUIET)
}

#[test]
fn what_git_ignores_is_seen_again_once_an_ignore_file_changed() {
    let repo = TestRepo::new_with_remote();
    let root = repo.workdir();
    repo.write_file(".gitignore", "out/\n");
    std::fs::create_dir(root.join("out")).unwrap();
    repo.write_file("out/a.o", "");
    let mut sight = Sight::open(&root).unwrap();
    let built = root.join("out").join("a.o");
    assert!(!sight.sees(&built));

    repo.write_file(".gitignore", "");
    let edit = Event::new(EventKind::Modify(ModifyKind::Any)).add_path(root.join(".gitignore"));
    assert!(changes(&edit, &mut sight, |_| {}));

    assert!(sight.sees(&built));
}

#[test]
fn nothing_an_ignored_directory_holds_is_kept() {
    let repo = TestRepo::new_with_remote();
    let root = repo.workdir();
    repo.write_file(".gitignore", "out/\n");
    std::fs::create_dir_all(root.join("out").join("deep")).unwrap();
    let mut sight = Sight::open(&root).unwrap();

    assert!(!sight.sees(&root.join("out").join("deep").join("a.o")));

    let kept: Vec<&Path> = sight.ignored.keys().map(PathBuf::as_path).collect();
    assert_eq!(kept, [Path::new("out")]);
}

#[test]
fn an_ignore_file_git_does_not_read_keeps_what_is_known() {
    let repo = TestRepo::new_with_remote();
    let root = repo.workdir();
    repo.write_file(".gitignore", "out/\n");
    std::fs::create_dir(root.join("out")).unwrap();
    std::fs::create_dir(root.join("src")).unwrap();
    let mut sight = Sight::open(&root).unwrap();
    assert!(!sight.sees(&root.join("out").join("a.o")));
    assert!(sight.sees(&root.join("src").join("a.rs")));

    let rules = root.join("out").join(".gitignore");
    let written = Event::new(EventKind::Modify(ModifyKind::Any)).add_path(rules);
    assert!(!changes(&written, &mut sight, |_| {}));

    assert!(sight.ignored.contains_key(Path::new("src")));
}

#[test]
fn a_directory_gone_is_not_kept() {
    let repo = TestRepo::new_with_remote();
    let root = repo.workdir();
    repo.write_file(".gitignore", "out/\n");
    let mut sight = Sight::open(&root).unwrap();

    assert!(!sight.sees(&root.join("out").join("deep").join("a.o")));

    assert!(sight.ignored.is_empty());
}

#[test]
fn a_file_written_is_told_once_the_tree_is_still() {
    let repo = TestRepo::new_with_remote();
    let mut watch = TreeWatch::start(&repo.workdir()).unwrap();

    repo.write_file("a.txt", "a\n");

    assert!(tells(&mut watch));
    assert!(!watch.settled(Instant::now() + QUIET), "told once");
}

#[test]
fn a_change_is_told_only_once_the_tree_was_still_long_enough() {
    let repo = TestRepo::new_with_remote();
    let mut watch = TreeWatch::start(&repo.workdir()).unwrap();
    repo.write_file("a.txt", "a\n");
    assert!(tells(&mut watch));

    repo.write_file("a.txt", "b\n");
    std::thread::sleep(Duration::from_millis(100));

    assert!(!watch.settled(Instant::now()), "too soon");
    assert!(tells(&mut watch));
}

#[test]
fn what_git_ignores_and_its_own_directory_are_not_told() {
    let repo = TestRepo::new_with_remote();
    repo.write_file(".gitignore", "*.log\nbuild/\n");
    std::fs::create_dir_all(repo.workdir().join("src")).unwrap();
    std::fs::create_dir_all(repo.workdir().join("build")).unwrap();
    let mut watch = TreeWatch::start(&repo.workdir()).unwrap();
    // FSEvents may still tell what was written just before it started.
    while tells_by_then(&mut watch) {}

    repo.write_file("src/out.log", "built\n");
    repo.write_file("build/out.o", "built\n");
    std::fs::write(repo.repo.path().join("loom-test"), "x").unwrap();

    assert!(!tells_by_then(&mut watch));
}

#[test]
fn a_file_of_a_directory_made_since_is_told() {
    let repo = TestRepo::new_with_remote();
    let mut watch = TreeWatch::start(&repo.workdir()).unwrap();
    std::fs::create_dir_all(repo.workdir().join("new")).unwrap();
    assert!(tells(&mut watch), "the directory made");

    repo.write_file("new/a.txt", "a\n");

    assert!(tells(&mut watch));
}

#[test]
fn a_read_forgets_what_changed_before_it() {
    let repo = TestRepo::new_with_remote();
    let mut watch = TreeWatch::start(&repo.workdir()).unwrap();
    repo.write_file("a.txt", "a\n");
    std::thread::sleep(Duration::from_millis(500));

    watch.forget();

    assert!(!watch.settled(Instant::now() + QUIET));
}

/// inotify forgets a directory moved away: the one it lands as is watched
/// again.
#[test]
fn a_directory_renamed_is_still_watched() {
    let repo = TestRepo::new_with_remote();
    std::fs::create_dir_all(repo.workdir().join("old")).unwrap();
    let mut watch = TreeWatch::start(&repo.workdir()).unwrap();
    std::fs::rename(repo.workdir().join("old"), repo.workdir().join("new")).unwrap();
    assert!(tells(&mut watch), "the rename");

    repo.write_file("new/a.txt", "a\n");

    assert!(tells(&mut watch));
}

/// What a link leads to may be anywhere.
#[cfg(target_os = "linux")]
#[test]
fn a_directory_linked_in_is_not_watched() {
    let repo = TestRepo::new_with_remote();
    let outside = tempfile::tempdir().unwrap();
    let mut watch = TreeWatch::start(&repo.workdir()).unwrap();
    std::os::unix::fs::symlink(outside.path(), repo.workdir().join("link")).unwrap();
    assert!(tells(&mut watch), "the link");

    std::fs::write(outside.path().join("a.txt"), "a\n").unwrap();

    assert!(!tells_by_then(&mut watch));
}
