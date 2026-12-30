use super::*;
use crate::git::git_worktree::dir_name;

fn list() -> (tempfile::TempDir, Recent) {
    let dir = tempfile::tempdir().unwrap();
    let recent = Recent::at(&dir.path().join("made/by/it/repositories.json"));
    (dir, recent)
}

/// The repository `name`, on nothing that exists.
fn entry(name: &str, opened: i64) -> Entry {
    Entry {
        path: PathBuf::from(format!("/nowhere/{name}")),
        repository: PathBuf::from(format!("/nowhere/{name}/.git")),
        opened,
    }
}

fn names(recent: &Recent) -> Vec<String> {
    let entries = recent.list().into_iter();
    entries.map(|entry| dir_name(&entry.path)).collect()
}

#[test]
fn the_repository_opened_last_comes_first_and_once() {
    let (_dir, recent) = list();
    for (name, opened) in [("a", 1), ("b", 2), ("c", 3), ("a", 4)] {
        recent.remember(entry(name, opened)).unwrap();
    }

    assert_eq!(names(&recent), ["a", "c", "b"]);
    assert_eq!(recent.list()[0], entry("a", 4));
}

#[test]
fn a_worktree_takes_the_place_of_the_last_one_of_its_repository() {
    let (_dir, recent) = list();
    recent.remember(entry("a", 1)).unwrap();
    let linked = Entry {
        path: PathBuf::from("/nowhere/a-linked"),
        ..entry("a", 2)
    };

    recent.remember(linked).unwrap();

    assert_eq!(names(&recent), ["a-linked"]);
}

#[test]
fn a_repository_forgotten_is_gone_from_the_list_alone() {
    let (dir, recent) = list();
    let git_dir = dir.path().join("kept/.git");
    std::fs::create_dir_all(&git_dir).unwrap();
    let kept = Entry {
        path: dir.path().join("kept"),
        repository: git_dir.clone(),
        opened: 1,
    };
    recent.remember(entry("a", 1)).unwrap();
    recent.remember(kept).unwrap();

    recent.forget(&git_dir).unwrap();

    assert_eq!(names(&recent), ["a"]);
    assert!(git_dir.is_dir());
}

#[test]
fn only_the_last_repositories_are_kept() {
    let (_dir, recent) = list();
    for i in 0..MOST + 2 {
        recent.remember(entry(&i.to_string(), 0)).unwrap();
    }

    let names = names(&recent);
    assert_eq!(names.len(), MOST);
    assert_eq!(names.last().unwrap(), "2");
}

#[test]
fn a_file_holding_no_list_is_written_anew() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("repositories.json");
    std::fs::write(&file, "{ not a list").unwrap();
    let recent = Recent::at(&file);
    assert!(recent.list().is_empty());

    recent.remember(entry("a", 1)).unwrap();

    assert_eq!(names(&recent), ["a"]);
}

/// Taken for an empty list, a file another program holds would be replaced
/// by the one repository opened then.
#[test]
fn a_file_that_cannot_be_read_is_not_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let unreadable = dir.path().join("repositories.json");
    std::fs::create_dir(&unreadable).unwrap();
    let recent = Recent::at(&unreadable);

    assert!(recent.remember(entry("a", 1)).is_err());

    assert!(recent.list().is_empty());
    assert!(unreadable.is_dir());
}

#[test]
fn a_repository_has_one_plain_spelling() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("sub")).unwrap();

    let spelled = resolved(&dir.path().join("sub").join(".."));

    assert_eq!(spelled, resolved(dir.path()));
    assert!(!spelled.to_str().unwrap().starts_with(r"\\?\"));
}
