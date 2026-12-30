use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::*;
use crate::core::test_helpers::TestRepo;
use crate::git::run_git;
use crate::gui::commands::Cmd;
use crate::gui::forms::Form;
use crate::gui::state::tests::state;
use crate::session::action::LogEntry;
use crate::session::paused::test_support::repo_with_a_paused_drop;

/// A list of its own, on no repository yet.
fn list() -> (tempfile::TempDir, Recent) {
    let dir = tempfile::tempdir().unwrap();
    let recent = Recent::at(&dir.path().join("repositories.json"));
    (dir, recent)
}

fn launch(repo: &TestRepo, recent: &Recent) -> State {
    repo.in_dir(|| State::launch(Ok(()), None, recent.clone()))
}

/// A window started in a folder of no repository.
fn launch_outside(repo: &TestRepo, recent: &Recent) -> State {
    let outside = tempfile::tempdir().unwrap();
    repo.in_dir_path(outside.path(), || {
        State::launch(Ok(()), None, recent.clone())
    })
}

/// Pick `folder`: whether the window went there, and the directory the
/// process is left in.
fn open(repo: &TestRepo, state: &mut State, folder: &Path) -> (bool, PathBuf) {
    repo.in_dir(|| {
        let went = state.folder_picked(folder);
        (went, std::env::current_dir().unwrap())
    })
}

fn canonical(path: &Path) -> PathBuf {
    path.canonicalize().unwrap()
}

/// The working tree of each repository listed, the one the window is on
/// starred.
fn listed(state: &State) -> Vec<(PathBuf, bool)> {
    let entries = state
        .repositories()
        .expect("the list, shown")
        .entries
        .iter();
    let line = |listed: &Listed| (canonical(&listed.entry.path), listed.here);
    entries.map(line).collect()
}

fn refused(state: &State) -> (&str, &str) {
    let list = state.repositories().expect("the list, shown");
    let refused = list.refused.as_ref().expect("a refusal");
    (&refused.title, &refused.why)
}

fn folder_name(repo: &TestRepo) -> String {
    dir_name(&repo.workdir())
}

#[test]
fn started_outside_a_repository_the_window_lists_those_it_was_on() {
    let (_dir, recent) = list();
    let (first, second) = (TestRepo::new_with_remote(), TestRepo::new_with_remote());
    launch(&first, &recent);
    launch(&second, &recent);

    let state = launch_outside(&first, &recent);

    assert!(state.on_none());
    let on = |repo: &TestRepo| (canonical(&repo.workdir()), false);
    assert_eq!(listed(&state), [on(&second), on(&first)]);
    assert!(state.repositories().unwrap().refused.is_none());
    let (level, said) = state.status();
    assert_eq!(level, Level::Plain);
    assert!(said.ends_with(" is not in a git repository"), "{said}");
    assert_eq!(state.repository(), "");
    assert_eq!(state.heading(), "");
    assert!(state.rows().is_empty());
}

#[test]
fn started_in_a_repository_the_window_shows_it_and_no_list() {
    let (_dir, recent) = list();
    let repo = TestRepo::new_with_remote();

    let state = launch(&repo, &recent);

    assert!(!state.on_none());
    assert!(state.repositories().is_none());
    assert_eq!(state.heading(), "integration");
    let kept = recent.list();
    assert_eq!(kept.len(), 1);
    assert_eq!(canonical(&kept[0].path), canonical(&repo.workdir()));
}

#[test]
fn a_repository_that_cannot_be_shown_is_told_by_the_start_page() {
    let (_dir, recent) = list();
    let repo = TestRepo::new();

    let state = launch(&repo, &recent);

    assert!(state.on_none());
    let (title, why) = refused(&state);
    assert_eq!(title, format!("{} cannot be opened", folder_name(&repo)));
    assert!(why.contains("has no upstream tracking branch"), "{why}");
    assert!(recent.list().is_empty());
}

#[test]
fn without_git_the_window_starts_on_the_reason() {
    let (_dir, recent) = list();
    let repo = TestRepo::new_with_remote();

    let missing = || Err(anyhow::anyhow!("Could not run git"));
    let state = repo.in_dir(|| State::launch(missing(), None, recent.clone()));

    assert!(state.on_none());
    assert_eq!(refused(&state), ("Git cannot be used", "Could not run git"));
}

#[test]
fn a_repository_picked_on_the_start_page_shows_as_a_window_started_on_it() {
    let (_dir, recent) = list();
    let repo = TestRepo::new_with_remote();
    repo.commit("On work", "work.txt");
    launch(&repo, &recent);
    let mut state = launch_outside(&repo, &recent);

    let outside = tempfile::tempdir().unwrap();
    let (went, directory) = repo.in_dir_path(outside.path(), || {
        let went = state.repository_picked(0);
        (went, std::env::current_dir().unwrap())
    });

    assert!(went);
    assert!(!state.on_none());
    assert!(state.repositories().is_none());
    assert_eq!(state.heading(), "integration");
    assert_eq!(state.repository(), folder_name(&repo));
    assert_eq!(state.status().1, "");
    assert_eq!(canonical(&directory), canonical(&repo.workdir()));
}

/// Its snapshot is a placeholder, of no repository a command could act on.
#[test]
fn the_start_page_starts_nothing_and_does_not_close() {
    let (_dir, recent) = list();
    let repo = TestRepo::new_with_remote();
    let mut state = launch_outside(&repo, &recent);
    let reads = state.reads();

    state.close_repositories();
    assert!(state.repositories().is_some());
    assert!(!state.offers_worktrees());
    assert!(!state.toggle_layout());
    state.reload_asked();
    assert!(!state.watch_repo(Instant::now() + Duration::from_secs(3)));
    assert_eq!(state.reads(), reads);
    for cmd in [Cmd::Update, Cmd::Branch, Cmd::Commit] {
        state.command(cmd);
        state.trunk_command(cmd);
        state.pane_command(cmd);
    }
    assert!(state.form().is_none());
    assert!(!state.busy());
    assert!(state.may_close());
}

#[test]
fn another_repository_takes_the_window_over() {
    let (_dir, recent) = list();
    let (one, other) = (TestRepo::new_with_remote(), TestRepo::new_with_remote());
    let mut state = launch(&one, &recent);
    state.worker.log.push(LogEntry {
        command: "loom update".to_string(),
        lines: Vec::new(),
    });
    state.draft.message = "typed on one".to_string();
    let reads = state.reads();

    state.open_repositories();
    let (went, directory) = open(&one, &mut state, &other.workdir());

    assert!(went);
    assert!(state.repositories().is_none());
    assert_eq!(
        canonical(&state.snapshot.workdir),
        canonical(&other.workdir())
    );
    assert_eq!(canonical(&directory), canonical(&other.workdir()));
    assert_eq!(state.log().len(), 1, "the window's own");
    assert_eq!(state.draft.message, "");
    assert!(state.reads() > reads, "no diff read before is still shown");
    state.open_repositories();
    assert_eq!(
        listed(&state),
        [
            (canonical(&other.workdir()), true),
            (canonical(&one.workdir()), false)
        ]
    );
    assert_eq!(state.repositories().unwrap().cursor, 1, "the last one on");
}

#[test]
fn a_folder_inside_a_repository_opens_it_at_its_root() {
    let (_dir, recent) = list();
    let (one, other) = (TestRepo::new_with_remote(), TestRepo::new_with_remote());
    let inside = other.workdir().join("src/deep");
    std::fs::create_dir_all(&inside).unwrap();
    let mut state = launch(&one, &recent);

    state.open_repositories();
    let (went, directory) = open(&one, &mut state, &inside);

    assert!(went);
    assert_eq!(canonical(&directory), canonical(&other.workdir()));
    assert_eq!(state.cwd_prefix(), "");
}

#[test]
fn each_repository_has_its_own_layout_unless_the_flag_says_which() {
    let (_dir, recent) = list();
    let (one, other) = (TestRepo::new_with_remote(), TestRepo::new_with_remote());
    repo::set_gui_layout(&other.repo, PaneLayout::Stacked).unwrap();

    let mut state = launch(&one, &recent);
    state.open_repositories();
    assert!(open(&one, &mut state, &other.workdir()).0);
    assert_eq!(state.layout(), PaneLayout::Stacked);

    let flag = Some(PaneLayout::SideBySide);
    let mut state = one.in_dir(|| State::launch(Ok(()), flag, recent.clone()));
    state.open_repositories();
    assert!(open(&one, &mut state, &other.workdir()).0);
    assert_eq!(state.layout(), PaneLayout::SideBySide);
}

#[test]
fn what_cannot_be_opened_leaves_the_window_where_it_is_and_says_why() {
    let (_dir, recent) = list();
    let (one, bare) = (TestRepo::new_with_remote(), TestRepo::new());
    let mut state = launch(&one, &recent);
    let outside = tempfile::tempdir().unwrap();
    let gone = outside.path().join("gone");
    state.open_repositories();

    for (folder, expected) in [
        (bare.workdir().as_path(), "has no upstream tracking branch"),
        (outside.path(), "is not in a git repository"),
        (gone.as_path(), "There is no folder "),
    ] {
        let (went, directory) = open(&one, &mut state, folder);

        assert!(!went);
        let (title, why) = refused(&state);
        assert_eq!(title, format!("{} cannot be opened", dir_name(folder)));
        assert!(why.contains(expected), "{why}");
        assert_eq!(canonical(&directory), canonical(&one.workdir()));
        assert_eq!(canonical(&state.snapshot.workdir), canonical(&directory));
        assert_eq!(state.heading(), "integration");
    }
    assert_eq!(recent.list().len(), 1);
}

#[test]
fn the_repository_the_window_is_on_is_picked_for_nothing() {
    let (_dir, recent) = list();
    let repo = TestRepo::new_with_remote();
    let mut state = launch(&repo, &recent);
    let reads = state.reads();

    state.open_repositories();
    assert!(!state.repository_picked(0));
    assert!(state.repositories().is_none());

    state.open_repositories();
    assert!(!open(&repo, &mut state, &repo.workdir()).0);
    assert!(state.repositories().is_none());
    assert_eq!(state.reads(), reads);
}

#[test]
fn a_repository_is_listed_once_and_opens_on_its_main_worktree() {
    let (_dir, recent) = list();
    let repo = TestRepo::new_with_remote();
    let foo = repo.add_worktree("work-foo", &["-b", "integration-foo", "origin/main"]);
    let mut state = launch(&repo, &recent);

    repo.in_dir(|| {
        assert!(state.worktree_menu());
        assert!(state.worktree_picked(1));
    });
    assert_eq!(canonical(&state.snapshot.workdir), canonical(&foo));
    state.open_repositories();
    assert_eq!(listed(&state), [(canonical(&repo.workdir()), true)]);

    let mut state = launch_outside(&repo, &recent);
    assert_eq!(listed(&state), [(canonical(&repo.workdir()), false)]);
    assert!(repo.in_dir(|| state.repository_picked(0)));
    assert_eq!(
        canonical(&state.snapshot.workdir),
        canonical(&repo.workdir())
    );
}

#[test]
fn a_linked_worktree_picked_as_a_folder_opens_and_is_no_line_of_its_own() {
    let (_dir, recent) = list();
    let repo = TestRepo::new_with_remote();
    let foo = repo.add_worktree("work-foo", &["-b", "integration-foo", "origin/main"]);
    let mut state = launch(&repo, &recent);

    state.open_repositories();
    let (went, directory) = open(&repo, &mut state, &foo);

    assert!(went);
    assert_eq!(canonical(&directory), canonical(&foo));
    state.open_repositories();
    assert_eq!(listed(&state), [(canonical(&repo.workdir()), true)]);
}

#[test]
fn a_bare_repository_is_listed_by_the_worktree_the_window_was_last_on() {
    let (_dir, recent) = list();
    let repo = TestRepo::new_with_remote();
    let foo = repo.add_worktree("work-foo", &["-b", "integration-foo", "origin/main"]);
    run_git(&repo.workdir(), &["config", "core.bare", "true"]).unwrap();

    let start = || State::launch(Ok(()), None, recent.clone());
    let mut state = repo.in_dir_path(&foo, start);

    state.open_repositories();
    assert_eq!(listed(&state), [(canonical(&foo), true)]);
}

/// Searched for from there, the repository around it would open in its place.
#[test]
fn a_folder_listed_that_lost_its_repository_does_not_open_the_one_around_it() {
    let (_dir, recent) = list();
    let (one, around) = (TestRepo::new_with_remote(), TestRepo::new_with_remote());
    let inside = around.workdir().join("inside");
    std::fs::create_dir(&inside).unwrap();
    let entry = Entry {
        repository: inside.join(".git"),
        path: inside,
        opened: 0,
    };
    for repo in [&one, &around] {
        let mut state = launch(repo, &recent);
        recent.remember(entry.clone()).unwrap();
        state.open_repositories();

        let (went, directory) = repo.in_dir(|| {
            let went = state.repository_picked(0);
            (went, std::env::current_dir().unwrap())
        });

        assert!(!went);
        assert_eq!(refused(&state).0, "inside cannot be opened");
        assert!(
            refused(&state)
                .1
                .ends_with("inside is not a git repository")
        );
        assert_eq!(canonical(&directory), canonical(&repo.workdir()));
    }
}

#[test]
fn the_keys_stay_on_their_repository_as_one_above_it_is_taken_off() {
    let (_dir, recent) = list();
    let repo = TestRepo::new_with_remote();
    for name in ["c", "b", "a"] {
        let path = PathBuf::from("/nowhere").join(name);
        let repository = path.join(".git");
        let entry = Entry {
            path,
            repository,
            opened: 0,
        };
        recent.remember(entry).unwrap();
    }
    let mut state = launch_outside(&repo, &recent);
    state.repository_moved(true);
    let on = |state: &State| {
        let list = state.repositories().unwrap();
        list.entries[list.cursor].names().0
    };
    assert_eq!(on(&state), "b");

    state.repository_removed(0);
    assert_eq!(on(&state), "b");

    state.repository_removed(0);
    assert_eq!(on(&state), "c", "the next one");
}

#[test]
fn a_repository_is_taken_off_the_list_and_its_folder_stays() {
    let (_dir, recent) = list();
    let (one, other) = (TestRepo::new_with_remote(), TestRepo::new_with_remote());
    launch(&other, &recent);
    let mut state = launch(&one, &recent);
    state.open_repositories();
    assert_eq!(listed(&state).len(), 2);

    state.repository_removed(1);
    assert_eq!(listed(&state), [(canonical(&one.workdir()), true)]);
    assert_eq!(state.repositories().unwrap().cursor, 0);
    assert!(other.workdir().join(".git").is_dir());

    state.repository_removed(0);
    assert_eq!(listed(&state).len(), 1, "not the one the window is on");
}

#[test]
fn a_list_that_cannot_be_saved_says_so_and_keeps_its_lines() {
    let (dir, recent) = list();
    let (one, other) = (TestRepo::new_with_remote(), TestRepo::new_with_remote());
    launch(&other, &recent);
    let mut state = launch(&one, &recent);
    state.open_repositories();
    // A folder in place of the file can be neither read nor replaced.
    let file = dir.path().join("repositories.json");
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();

    state.repository_removed(1);
    assert_eq!(refused(&state).0, "The list could not be saved");
    assert_eq!(listed(&state).len(), 2);

    let said = "could not save the list of repositories".to_string();
    assert_eq!(launch(&one, &recent).status(), (Level::Warn, said));
}

#[test]
fn a_folder_is_shown_without_the_separator_git_ends_it_with() {
    let (root, one) = match cfg!(windows) {
        true => (r"C:\", r"C:\repos\one"),
        false => ("/", "/repos/one"),
    };

    assert_eq!(
        shown(Path::new(&format!("{}/", one.replace('\\', "/")))),
        one
    );
    assert_eq!(shown(Path::new(&root.replace('\\', "/"))), root);
}

#[test]
fn a_repository_whose_folder_is_gone_stays_listed_until_taken_off() {
    let (_dir, recent) = list();
    let repo = TestRepo::new_with_remote();
    let gone = tempfile::tempdir().unwrap().path().join("gone");
    let entry = Entry {
        repository: gone.join(".git"),
        path: gone,
        opened: 0,
    };
    recent.remember(entry).unwrap();
    let mut state = launch_outside(&repo, &recent);

    assert!(!state.repository_picked(0));
    assert_eq!(refused(&state).0, "gone cannot be opened");

    state.repository_removed(0);
    let list = state.repositories().unwrap();
    assert!(list.entries.is_empty());
    assert!(list.refused.is_none());
}

#[test]
fn the_keys_stop_at_either_end_of_the_list() {
    let (_dir, recent) = list();
    let (one, other) = (TestRepo::new_with_remote(), TestRepo::new_with_remote());
    launch(&other, &recent);
    let mut state = launch(&one, &recent);
    state.open_repositories();

    let mut moved = |down| {
        state.repository_moved(down);
        state.repositories().unwrap().cursor
    };
    assert_eq!([moved(true), moved(false), moved(false)], [1, 0, 0]);
}

#[test]
fn the_list_opens_under_nothing_and_holds_the_panes() {
    let mut state = state();
    state.open_form(Form::notice("", "over the panes"));
    state.open_repositories();
    assert!(state.repositories().is_none());
    state.form_cancelled();

    state.open_repositories();
    assert!(state.repositories().is_some());
    assert!(!state.offers_worktrees());
    assert!(!state.toggle_layout());

    state.close_repositories();
    assert!(state.repositories().is_none());
    assert!(state.offers_worktrees());
}

/// The dialog picking a folder is the system's, and the list may have closed
/// under it.
#[test]
fn a_folder_picked_once_the_list_closed_goes_nowhere() {
    let (_dir, recent) = list();
    let (one, other) = (TestRepo::new_with_remote(), TestRepo::new_with_remote());
    let mut state = launch(&one, &recent);

    assert!(!open(&one, &mut state, &other.workdir()).0);

    assert_eq!(
        canonical(&state.snapshot.workdir),
        canonical(&one.workdir())
    );
}

#[test]
fn a_paused_operation_does_not_hold_the_window_on_its_repository() {
    let (_dir, recent) = list();
    let (paused, _) = repo_with_a_paused_drop();
    let other = TestRepo::new_with_remote();
    let mut state = launch(&paused, &recent);
    let heading = state.heading();
    assert_ne!(heading, "integration");

    state.open_repositories();
    assert!(open(&paused, &mut state, &other.workdir()).0);
    assert_eq!(state.heading(), "integration");

    state.open_repositories();
    assert!(open(&other, &mut state, &paused.workdir()).0);
    assert_eq!(state.heading(), heading);
}
