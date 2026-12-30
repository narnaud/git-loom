use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::*;
use crate::core::layout::PaneLayout;
use crate::core::test_helpers::TestRepo;
use crate::gui::state::tests::{select, selected, state};
use crate::session::action::LogEntry;
use crate::session::paused::test_support::repo_with_a_paused_drop;
use crate::session::tree::RowKind;

/// A second worktree, `foo`, holding a commit of its own.
fn with_foo_worktree() -> (TestRepo, PathBuf) {
    let repo = TestRepo::new_with_remote();
    let path = repo.add_worktree("work-foo", &["-b", "integration-foo", "origin/main"]);
    std::fs::write(path.join("foo.txt"), "foo\n").unwrap();
    crate::git::run_git(&path, &["add", "foo.txt"]).unwrap();
    crate::git::run_git(&path, &["commit", "-q", "-m", "On foo"]).unwrap();
    (repo, path)
}

/// Each worktree as the menu lists it, the one the window is on starred.
fn listed(state: &State) -> Vec<String> {
    let line = |(name, current): (String, bool)| match current {
        true => format!("{name} *"),
        false => name,
    };
    state.worktrees().map(line).collect()
}

fn commits(state: &State) -> Vec<&str> {
    let commits = state.rows().iter().filter_map(|row| match &row.kind {
        RowKind::Commit { message, .. } => Some(message.as_str()),
        _ => None,
    });
    commits.collect()
}

fn local_files(state: &State) -> Vec<&str> {
    let files = state.rows().iter().filter_map(|row| match &row.kind {
        RowKind::WorkingFile { path, .. } => Some(path.as_str()),
        _ => None,
    });
    files.collect()
}

fn canonical(path: &Path) -> PathBuf {
    path.canonicalize().unwrap()
}

/// Pick the worktree at `index` of the bar's menu: whether the window went
/// to it, and the directory the process is left in.
fn pick(repo: &TestRepo, state: &mut State, index: usize) -> (bool, PathBuf) {
    repo.in_dir(|| {
        assert!(state.worktree_menu());
        let went = state.worktree_picked(index);
        (went, std::env::current_dir().unwrap())
    })
}

#[test]
fn a_lone_worktree_offers_no_other() {
    let repo = TestRepo::new_with_remote();

    let mut state = repo.in_dir(State::load).unwrap();

    assert_eq!(listed(&state), ["work *"]);
    assert!(!state.has_worktrees());
    assert!(!state.worktree_menu());
}

#[test]
fn the_worktrees_are_listed_main_first_by_their_directories() {
    let (repo, foo) = with_foo_worktree();

    let state = repo.in_dir(State::load).unwrap();
    assert_eq!(listed(&state), ["work *", "work-foo"]);
    assert!(state.has_worktrees());

    let state = repo.in_dir_path(&foo, State::load).unwrap();
    assert_eq!(listed(&state), ["work", "work-foo *"]);
}

#[test]
fn worktrees_of_one_directory_name_are_told_apart_by_their_parents() {
    let repo = TestRepo::new_with_remote();
    for (dir, branch) in [
        ("a/work", "on-a"),
        ("b/work", "on-b"),
        ("b/other", "on-other"),
    ] {
        repo.add_worktree(dir, &["-b", branch, "origin/main"]);
    }

    let mut state = repo.in_dir(State::load).unwrap();

    // Git lists the linked ones in no order of ours.
    let names = listed(&state);
    assert!(names[0].ends_with("/work *"), "{names:?}");
    let mut linked = names[1..].to_vec();
    linked.sort();
    assert_eq!(linked, ["a/work", "b/work", "other"]);

    state.held_on = Some("GIT_DIR");
    let on_b = names.iter().position(|name| name == "b/work").unwrap();
    pick(&repo, &mut state, on_b);
    let (_, said) = state.status();
    assert!(said.ends_with("start a window in b/work"), "{said}");
}

#[test]
fn a_label_takes_only_the_parents_it_needs() {
    let entry = |path: &str| Entry {
        path: PathBuf::from(path),
        name: String::new(),
        branch: None,
        main: false,
        current: false,
    };
    let entries = ["/x/a/work", "/y/a/work", "/b/work", "/work", "/x/lone"].map(entry);

    let labels: Vec<String> = (0..entries.len()).map(|i| label(&entries, i)).collect();

    assert_eq!(labels, ["x/a/work", "y/a/work", "b/work", "/work", "lone"]);
}

#[test]
fn where_the_worktrees_cannot_be_listed_the_bar_offers_no_other() {
    let mut state = state();

    state.list_worktrees();

    assert!(listed(&state).is_empty());
    assert!(!state.has_worktrees());
}

#[test]
fn a_worktree_picked_shows_as_a_window_started_on_it() {
    let (repo, foo) = with_foo_worktree();
    repo.commit("On work", "work.txt");
    repo.write_file("local-work.txt", "work\n");
    std::fs::write(foo.join("local-foo.txt"), "foo\n").unwrap();
    let mut state = repo.in_dir(State::load).unwrap();
    assert_eq!(local_files(&state), ["local-work.txt"]);
    select(&mut state, "On work", &[]);
    state.inspected().expect("its diff, read");
    let reads = state.reads();

    let (went, directory) = pick(&repo, &mut state, 1);

    assert!(went);
    assert_eq!(state.heading(), "integration-foo");
    assert_eq!(state.repository(), "work-foo");
    assert_eq!(listed(&state), ["work", "work-foo *"]);
    assert_eq!(commits(&state), ["On foo"]);
    assert_eq!(local_files(&state), ["local-foo.txt"]);
    assert!(selected(&state).is_empty());
    assert_eq!(state.status().1, "");
    assert_eq!(canonical(&directory), canonical(&foo), "commands run there");
    assert!(state.reads() > reads, "no diff read before is still shown");
}

/// The window is the same one: what it logged stays, and a dialog, reader or
/// picker opened next is told from the last one it showed.
#[test]
fn the_log_the_layout_and_the_counts_of_the_window_outlive_a_switch() {
    let (repo, _foo) = with_foo_worktree();
    let mut state = repo
        .in_dir(|| State::load_with(Some(PaneLayout::Stacked)))
        .unwrap();
    state.picks_opened = 3;
    state.worker.log.push(LogEntry {
        command: "loom update".to_string(),
        lines: Vec::new(),
    });
    state.open_form(Form::notice("", "seen"));
    state.form_cancelled();
    state.open_help();
    state.close_reader();

    pick(&repo, &mut state, 1);

    assert_eq!(state.heading(), "integration-foo");
    assert_eq!(state.log().len(), 1);
    assert_eq!(state.layout(), PaneLayout::Stacked);
    assert_eq!(state.forms_opened(), 1);
    assert_eq!(state.readers_opened(), 1);
    assert_eq!(state.picks_opened(), 3);
}

/// A commit that failed or paused keeps its message for the next (Spec 024):
/// going to another worktree and back must not lose it.
#[test]
fn the_commit_message_a_worktree_waits_on_is_there_when_the_window_comes_back() {
    let (repo, _foo) = with_foo_worktree();
    let mut state = repo.in_dir(State::load).unwrap();
    state.draft.message = "typed on work".to_string();

    pick(&repo, &mut state, 1);
    assert_eq!(state.draft.message, "", "another worktree's commit");

    pick(&repo, &mut state, 0);
    assert_eq!(state.draft.message, "typed on work");
}

/// The start directory may be spelled otherwise than git lists it: in
/// another case on Windows, here through `..`.
#[test]
fn the_commit_message_is_there_however_the_start_directory_was_spelled() {
    let (repo, foo) = with_foo_worktree();
    let mut state = repo.in_dir(State::load).unwrap();
    let spelled = foo.join("..").join("work");
    assert_ne!(spelled, state.snapshot.workdir);
    state.snapshot.workdir = spelled;
    state.draft.message = "typed on work".to_string();

    pick(&repo, &mut state, 1);
    pick(&repo, &mut state, 0);

    assert_eq!(state.draft.message, "typed on work");
}

/// Started under `GIT_DIR`, as a `!` alias of git starts it in a linked
/// worktree, every git of the window stays on that worktree: gone to
/// another, a command would act on the first one's HEAD and index over the
/// files of the second.
#[test]
fn a_window_whose_environment_holds_git_on_its_worktree_goes_to_no_other() {
    let (repo, _foo) = with_foo_worktree();
    let mut state = repo.in_dir(State::load).unwrap();
    assert_eq!(state.held_on, None);
    state.held_on = Some("GIT_DIR");

    let (went, directory) = pick(&repo, &mut state, 1);

    assert!(!went);
    assert_eq!(state.heading(), "integration");
    assert_eq!(canonical(&directory), canonical(&repo.workdir()));
    assert_eq!(
        state.status(),
        (
            Level::Warn,
            "GIT_DIR holds git on this worktree: start a window in work-foo".to_string()
        )
    );
}

#[test]
fn the_variables_that_place_git_hold_it_and_no_other() {
    assert_eq!(holding(|_| false), None);
    assert_eq!(holding(|name| name == "GIT_EDITOR"), None);
    assert_eq!(
        holding(|name| name == "GIT_INDEX_FILE"),
        Some("GIT_INDEX_FILE")
    );
    assert_eq!(
        holding(|name| name == "GIT_WORK_TREE"),
        Some("GIT_WORK_TREE")
    );
    assert_eq!(holding(|_| true), Some("GIT_DIR"));
}

#[test]
fn the_window_reads_the_worktree_it_went_to_from_then_on() {
    let (repo, foo) = with_foo_worktree();
    let mut state = repo.in_dir(State::load).unwrap();
    pick(&repo, &mut state, 1);
    std::fs::write(foo.join("more.txt"), "more\n").unwrap();
    crate::git::run_git(&foo, &["add", "more.txt"]).unwrap();
    crate::git::run_git(&foo, &["commit", "-q", "-m", "More on foo"]).unwrap();

    let later = Instant::now() + Duration::from_secs(3);
    assert!(repo.in_dir_path(&foo, || state.watch_repo(later)));

    assert_eq!(commits(&state), ["More on foo", "On foo"]);
}

#[test]
fn a_paused_operation_holds_the_window_on_no_worktree() {
    let (repo, _) = repo_with_a_paused_drop();
    repo.add_worktree("work-foo", &["-b", "integration-foo", "origin/main"]);
    let mut state = repo.in_dir(State::load).unwrap();
    let paused = state.heading();
    assert_ne!(paused, "integration");

    assert!(pick(&repo, &mut state, 1).0);
    assert_eq!(state.heading(), "integration-foo");

    assert!(pick(&repo, &mut state, 0).0);
    assert_eq!(state.heading(), paused);
}

#[test]
fn a_worktree_that_cannot_be_opened_leaves_the_window_where_it_is() {
    let repo = TestRepo::new_with_remote();
    repo.add_worktree("work-loose", &["--detach", "origin/main"]);
    repo.commit("On work", "work.txt");
    let mut state = repo.in_dir(State::load).unwrap();

    let (went, directory) = pick(&repo, &mut state, 1);

    assert!(!went);
    assert_eq!(state.heading(), "integration");
    assert_eq!(commits(&state), ["On work"]);
    assert_eq!(canonical(&directory), canonical(&repo.workdir()));
    assert_eq!(
        state.status(),
        (Level::Error, "HEAD is detached".to_string())
    );
    let form = state.form().expect("why, over the panes");
    assert_eq!(form.title, "Worktree work-loose");
    assert_eq!(form.body, "HEAD is detached");
}

#[test]
fn the_worktree_the_window_is_on_is_picked_for_nothing() {
    let (repo, _foo) = with_foo_worktree();
    let mut state = repo.in_dir(State::load).unwrap();
    let reads = state.reads();

    let (went, _) = pick(&repo, &mut state, 0);

    assert!(!went);
    assert_eq!(state.heading(), "integration");
    assert_eq!(state.reads(), reads);
    assert!(state.form().is_none());
}

#[test]
fn a_pick_made_once_the_repository_was_read_again_goes_nowhere() {
    let (repo, _foo) = with_foo_worktree();
    let mut state = repo.in_dir(State::load).unwrap();

    repo.in_dir(|| {
        assert!(state.worktree_menu());
        state.reload_asked();
        assert!(!state.worktree_picked(1));
    });

    assert_eq!(state.heading(), "integration");
    let changed = "The repository changed: open the menu again".to_string();
    assert_eq!(state.status(), (Level::Warn, changed));
}

#[test]
fn no_menu_of_the_worktrees_opens_under_a_dialog() {
    let (repo, _foo) = with_foo_worktree();
    let mut state = repo.in_dir(State::load).unwrap();

    state.open_form(Form::notice("", "over the panes"));
    assert!(!state.offers_worktrees());
    assert!(!state.worktree_menu());

    state.form_cancelled();
    assert!(state.offers_worktrees());
    assert!(state.worktree_menu());
}

#[test]
fn a_pick_made_once_a_dialog_opened_over_the_panes_goes_nowhere() {
    let (repo, _foo) = with_foo_worktree();
    let mut state = repo.in_dir(State::load).unwrap();

    let directory = repo.in_dir(|| {
        assert!(state.worktree_menu());
        state.open_form(Form::notice("", "over the panes"));
        assert!(!state.worktree_picked(1));
        std::env::current_dir().unwrap()
    });

    assert_eq!(state.heading(), "integration");
    assert_eq!(canonical(&directory), canonical(&repo.workdir()));
}

#[test]
fn a_worktree_made_since_is_listed_by_the_next_read_and_by_the_menu() {
    let repo = TestRepo::new_with_remote();
    let mut state = repo.in_dir(State::load).unwrap();
    assert!(!state.has_worktrees());

    repo.add_worktree("work-foo", &["-b", "integration-foo", "origin/main"]);
    repo.in_dir(|| state.reload_asked());
    assert_eq!(listed(&state), ["work *", "work-foo"]);

    repo.add_worktree("work-bar", &["-b", "integration-bar", "origin/main"]);
    let later = Instant::now() + Duration::from_secs(3);
    assert!(repo.in_dir(|| state.watch_repo(later)));
    assert_eq!(listed(&state).len(), 3, "the repository changed");

    repo.add_worktree("work-still", &["--detach", "origin/main"]);
    let later = Instant::now() + Duration::from_secs(3);
    assert!(repo.in_dir(|| state.watch_repo(later)));
    assert_eq!(listed(&state).len(), 4, "no ref moved");

    repo.add_worktree("work-loose", &["--detach", "origin/main"]);
    assert!(state.worktree_menu());
    assert_eq!(listed(&state).len(), 5, "listed anew as it opens");
}
