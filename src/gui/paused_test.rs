use std::time::{Duration, Instant};

use super::*;
use crate::core::test_helpers::TestRepo;
use crate::core::transaction::Resumable;
use crate::gui::commands::Cmd;
use crate::gui::model;
use crate::gui::state::Read;
use crate::gui::state::tests::tick_until;
use crate::gui::ui::FileStatus;
use crate::session::action::Action;
use crate::session::paused::is_conflicted;
use crate::session::paused::test_support::repo_with_a_paused_drop;
use crate::session::watch::repo_stamp;

/// A window open on a `loom drop` paused on a conflict in `f.txt`.
fn paused() -> (TestRepo, State) {
    let (repo, _) = repo_with_a_paused_drop();
    let state = repo.in_dir(State::load).unwrap();
    (repo, state)
}

/// A window open on a `loom drop` paused on conflicts in `a.txt` to `d.txt`.
fn four_conflicts() -> (TestRepo, State) {
    let repo = TestRepo::new_with_remote();
    let files = ["a.txt", "b.txt", "c.txt", "d.txt"];
    let commit = |subject: &str| {
        for file in files {
            repo.write_file(file, &format!("{subject}\n"));
        }
        repo.stage_files(&files);
        repo.commit_staged(subject);
        repo.head_oid()
    };
    commit("base");
    let one = commit("one");
    commit("two");
    repo.in_dir(|| crate::drop::run(vec![one.to_string()], true))
        .unwrap();
    let state = repo.in_dir(State::load).unwrap();
    (repo, state)
}

fn selected_path(state: &State) -> Option<&str> {
    let index = state.paused_file()?;
    Some(state.paused_files()[index].path.as_str())
}

/// The two presses of a double click on the file at `index`, then the
/// double click.
fn double_click(state: &mut State, index: usize) {
    state.row_pressed(index, false, false);
    state.row_pressed(index, false, false);
    state.paused_file_activated(index);
}

/// As the command ended; started, it would run where the tests do.
fn ended(state: &mut State, repo: &TestRepo, command: &str) {
    state.worker.run(command.to_string(), || Ok(()));
    repo.in_dir(|| tick_until(state, |state| !state.busy()));
}

#[test]
fn a_pause_lists_the_files_it_leaves_and_shows_the_one_selected() {
    let (_repo, mut state) = paused();

    assert_eq!(state.paused_file(), Some(0), "the first, at first");
    let header = model::local_changes(&state);
    assert_eq!(
        (header.row, header.hint.as_str(), header.headline.as_str()),
        (
            -1,
            "1 file",
            "Conflicts — resolve them, stage each file, then continue."
        )
    );
    let read: Vec<_> = (model::changes(&state).iter())
        .map(|change| (change.name.to_string(), change.status, change.selected))
        .collect();
    assert_eq!(read, [("f.txt".to_string(), FileStatus::Conflicted, true)]);
    let shown = state.inspected().unwrap();
    assert_eq!(shown.title, "f.txt");
    assert!(
        shown.diff.contains("+two"),
        "against a HEAD with no f.txt: {}",
        shown.diff
    );
}

#[test]
fn only_the_commands_of_the_pause_apply() {
    let (_repo, mut state) = paused();

    let buttons: Vec<_> = (state.pane_buttons().into_iter())
        .map(|entry| (entry.title, entry.enabled))
        .collect();
    assert_eq!(
        buttons,
        [("Continue", true), ("Stage", true), ("Abort…", true)]
    );
    assert!(state.row_menu(0));
    let menu: Vec<_> = (state.menu().into_iter())
        .map(|entry| entry.map_or("-", |entry| entry.title))
        .collect();
    assert_eq!(menu, ["Stage", "-", "Continue", "Abort…"]);
    let inspector: Vec<_> = state.actions().iter().map(|entry| entry.title).collect();
    assert_eq!(inspector, ["Stage", "Continue", "Abort…"]);
    assert!(matches!(
        state.prepare(Cmd::Continue),
        Some(Action::Continue { .. })
    ));
    assert!(matches!(
        state.prepare(Cmd::Abort),
        Some(Action::Abort { .. })
    ));
    assert_eq!(state.prepare(Cmd::Absorb), None);
    assert_eq!(
        state.status(),
        (Level::Warn, "absorb: an operation is paused".to_string())
    );
}

#[test]
fn a_click_or_an_arrow_selects_a_file_and_the_view_follows_it() {
    let (_repo, mut state) = four_conflicts();

    state.row_pressed(2, false, false);
    assert_eq!(selected_path(&state), Some("c.txt"));
    state.move_cursor(true);
    assert_eq!(selected_path(&state), Some("d.txt"));
    state.move_cursor(true);
    assert_eq!(selected_path(&state), Some("d.txt"), "the last, still");
    state.move_cursor(false);
    assert_eq!(state.cursor_change(), Some(2));
}

#[test]
fn a_file_staged_is_added_and_the_one_that_followed_it_selected() {
    let (repo, mut state) = four_conflicts();
    repo.write_file("a.txt", "resolved\n");

    repo.in_dir(|| state.prepare(Cmd::Stage));

    let a = state
        .paused_files()
        .iter()
        .find(|file| file.path == "a.txt");
    assert!(a.is_some_and(|a| !is_conflicted(a)), "listed, resolved");
    assert_eq!(selected_path(&state), Some("b.txt"));
    assert_eq!(state.status(), (Level::Plain, "staged a.txt".to_string()));
    repo.write_file("b.txt", "resolved\n");
    repo.in_dir(|| double_click(&mut state, 0));
    assert_eq!(selected_path(&state), Some("c.txt"), "by a double click");
}

#[test]
fn a_double_click_a_read_came_between_the_clicks_of_stages_nothing() {
    let (repo, mut state) = four_conflicts();
    state.row_pressed(2, false, false);
    repo.write_file("a.txt", "resolved\n");
    repo.stage_files(&["a.txt"]);
    repo.in_dir(|| state.reload_as(Read::Watched));
    assert_eq!(selected_path(&state), Some("c.txt"));
    assert_eq!(
        state.paused_files()[2].path,
        "d.txt",
        "under the second click"
    );

    state.row_pressed(2, false, false);
    repo.in_dir(|| state.paused_file_activated(2));

    let d = state
        .paused_files()
        .iter()
        .find(|file| file.path == "d.txt");
    assert!(d.is_some_and(is_conflicted));
    assert_eq!(
        state.status(),
        (
            Level::Warn,
            "The repository changed: double click again".to_string()
        )
    );
}

#[test]
fn a_double_click_a_pause_came_between_the_clicks_of_stages_nothing() {
    let (repo, mut state) = four_conflicts();
    // An earlier double click on c.txt, then a first click on the tree.
    state.row_pressed(2, false, false);
    state.row_pressed(2, false, false);
    let pause = state.paused.take();
    state.row_pressed(0, false, false);
    state.paused = pause;

    state.row_pressed(2, false, false);
    repo.in_dir(|| state.paused_file_activated(2));

    assert!(state.paused_files().iter().all(is_conflicted));
}

#[test]
fn nothing_is_staged_under_the_log() {
    let (repo, mut state) = four_conflicts();
    state.open_log();

    repo.in_dir(|| state.paused_file_activated(0));

    assert!(state.paused_files().iter().all(is_conflicted));
}

/// Until the watch next looks, a pause ended in a terminal is still shown.
#[test]
fn a_pause_ended_elsewhere_stages_nothing_and_is_shown_no_longer() {
    let (repo, mut state) = paused();
    repo.in_dir(crate::resume::abort_run).unwrap();

    repo.in_dir(|| state.prepare(Cmd::Stage));

    assert_eq!(
        state.status().1,
        "The paused operation changed since it was shown"
    );
    let detail = state.form().map(|form| form.detail.as_str());
    assert_eq!(detail, Some("The window shows it as it is now"));
    assert!(state.paused().is_none());
    assert_eq!(state.paused_file(), None);
}

#[test]
fn a_commit_that_paused_keeps_its_message_until_it_is_continued_through() {
    let continued = |cmd: Cmd, the_commits: bool| {
        let (repo, mut state) = paused();
        state.draft.message = "Add it".to_string();
        state.draft.running = true;
        ended(&mut state, &repo, "loom commit");
        assert!(state.draft.paused);
        if the_commits {
            // The drop's pause stands for the commit's.
            state.paused.as_mut().unwrap().command = Some(Resumable::Commit);
        }
        assert!(state.prepare(cmd).is_some());
        repo.in_dir(crate::resume::abort_run).unwrap();
        ended(&mut state, &repo, "loom continue");
        state.draft.message.clone()
    };

    assert_eq!(continued(Cmd::Continue, true), "");
    assert_eq!(continued(Cmd::Abort, true), "Add it", "aborted");
    assert_eq!(continued(Cmd::Continue, false), "Add it", "another pause");
}

#[test]
fn a_read_of_the_windows_own_keeps_the_paused_file_selected() {
    let (repo, mut state) = four_conflicts();
    state.select_paused(2);

    repo.in_dir(|| state.reload_asked());
    assert_eq!(selected_path(&state), Some("c.txt"));
    repo.in_dir(|| state.reload());
    assert_eq!(selected_path(&state), Some("a.txt"), "after a command");
}

#[test]
fn a_read_of_the_windows_own_selects_no_other_paused_file() {
    let (repo, mut state) = four_conflicts();
    state.select_paused(2);
    repo.write_file("c.txt", "base\n");
    repo.stage_files(&["c.txt"]);

    repo.in_dir(|| state.reload_as(Read::Watched));

    assert!(state.paused_files().iter().all(|file| file.path != "c.txt"));
    assert_eq!(state.paused_file(), None);
}

/// A rebase run in a terminal stops between its commits as a pause does.
#[test]
fn a_pause_auto_reload_finds_shows_once_the_repository_holds_still_at_it() {
    let (repo, mut state) = paused();
    state.paused = None;

    assert!(!repo.in_dir(|| state.reload_as(Read::Watched)));
    assert!(state.paused().is_none());
    repo.write_file("f.txt", "resolved\n");
    repo.stage_files(&["f.txt"]);
    assert!(!repo.in_dir(|| state.reload_as(Read::Watched)), "moving");
    let still = repo.in_dir(|| state.reload_as(Read::Watched));
    assert!(!still, "still, but not for an interval");

    let mut state = repo.in_dir(State::load).unwrap();
    state.paused = None;
    let stamp = repo_stamp(&state.snapshot.git_dir);
    let earlier = Instant::now() - Duration::from_secs(3);
    assert!(
        !state.auto.steady_pause(&stamp, earlier),
        "found an interval ago"
    );
    assert!(repo.in_dir(|| state.reload_as(Read::Watched)));
    assert!(state.paused().is_some());
}
