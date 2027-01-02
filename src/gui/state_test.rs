use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use super::*;
use crate::core::repo::{CommitInfo, FileChange, RemoteStatus, RepoInfo};
use crate::core::shortid::IdAllocator;
use crate::core::test_helpers::{
    TestRepo, base_info, branch, commit, repo_with_a_branch_rewritten_since_its_push,
};
use crate::core::ui::{self, Answer, Cancelled, PromptKind};
use crate::gui::board::{Edge, PieceKind};
use crate::gui::commands::Cmd;
use crate::gui::drag::{Hit, Zone};
use crate::session::paused::test_support::repo_with_a_paused_drop;
use crate::session::watch::repo_stamp;

fn file(path: &str, index: char, worktree: char) -> FileChange {
    FileChange {
        path: path.to_string(),
        index,
        worktree,
    }
}

/// Two branches off the base, a loose commit, three local changes.
///
/// ```text
/// ╭─ [local changes]   a.rs (staged), b.rs, new.rs (untracked)
/// ● Loose              w.rs
/// │╭─ [feature-b]
/// │● Second on b       x.rs, y.rs
/// │● First on b        x.rs
/// ├╯
/// │╭─ [feature-a] ✓
/// │● On a              z.rs
/// ├╯
/// ● upstream
/// ```
pub(crate) fn info() -> RepoInfo {
    let with_files = |mut c: CommitInfo, files: &[&str]| {
        c.files = files.iter().map(|f| file(f, 'M', ' ')).collect();
        c
    };
    RepoInfo {
        commits: vec![
            with_files(commit(0xB2, "Second on b", Some(0xB1)), &["x.rs", "y.rs"]),
            with_files(commit(0xB1, "First on b", Some(0xAA)), &["x.rs"]),
            with_files(commit(0xA1, "On a", Some(0xAA)), &["z.rs"]),
            with_files(commit(0x01, "Loose", Some(0xAA)), &["w.rs"]),
        ],
        branches: vec![
            branch("feature-b", 0xB2, None),
            branch("feature-a", 0xA1, Some(RemoteStatus::Synced)),
        ],
        working_changes: vec![
            file("a.rs", 'M', ' '),
            file("b.rs", ' ', 'M'),
            file("new.rs", '?', '?'),
        ],
        ..base_info()
    }
}

/// A state over `info`, in a working tree that does not exist.
pub(crate) fn state_of(info: RepoInfo) -> State {
    state_in(info, "")
}

/// [`state_of`], the window started in the directory `cwd_prefix` of the
/// repository.
pub(crate) fn state_in(info: RepoInfo, cwd_prefix: &str) -> State {
    let snapshot = snapshot_in(info, cwd_prefix);
    // What the fixture's repository reads as, so a check finds it unchanged.
    let stamp = repo_stamp(&snapshot.git_dir);
    State::new(snapshot, None, 1, 4, stamp, PaneLayout::SideBySide)
}

fn snapshot_in(info: RepoInfo, cwd_prefix: &str) -> Snapshot {
    let ids = IdAllocator::new(info.collect_entities());
    let nowhere = PathBuf::from("gui-test-fixture-has-no-workdir");
    Snapshot {
        workdir: nowhere.clone(),
        git_dir: nowhere,
        cwd_prefix: cwd_prefix.to_string(),
        info,
        ids,
    }
}

pub(crate) fn state() -> State {
    state_of(info())
}

/// The pointer of a drag on what stands for the row reading `text`.
pub(crate) fn on(state: &State, text: &str) -> Option<Hit> {
    let hit = Hit {
        row: row(state, text),
        zone: Zone::On,
        inside: true,
    };
    Some(hit)
}

/// Index of the row that reads `text`: a path, a branch name, a message.
pub(crate) fn row(state: &State, text: &str) -> usize {
    let found = state.rows.iter().position(|r| match &r.kind {
        RowKind::CommitFile { path, .. } | RowKind::WorkingFile { path, .. } => path == text,
        RowKind::BranchName { name, .. } => name == text,
        RowKind::Commit { message, .. } => message == text,
        RowKind::Upstream { .. } => text == "upstream",
        RowKind::LocalChanges { .. } => text == "local changes",
        _ => false,
    });
    found.unwrap_or_else(|| panic!("no row reads {text}"))
}

/// Click the piece reading `first`, then `Ctrl` click each of `more`.
pub(crate) fn select(state: &mut State, first: &str, more: &[&str]) {
    state.row_pressed(row(state, first), false, false);
    for text in more {
        state.row_pressed(row(state, text), true, false);
    }
}

/// What `row` reads, as [`row`] finds it.
fn reads(row: &Row) -> String {
    match &row.kind {
        RowKind::CommitFile { path, .. } | RowKind::WorkingFile { path, .. } => path.clone(),
        RowKind::BranchName { name, .. } => name.clone(),
        RowKind::Commit { message, .. } => message.clone(),
        RowKind::Upstream { .. } => "upstream".to_string(),
        RowKind::LocalChanges { .. } => "local changes".to_string(),
        _ => "not shown".to_string(),
    }
}

/// What the selected rows read, in tree order.
pub(crate) fn selected(state: &State) -> Vec<String> {
    let rows = state.rows.iter().filter(|row| state.is_selected(row));
    rows.map(reads).collect()
}

/// What the rows the local changes pane lists read.
fn listed(state: &State) -> Vec<String> {
    state.listed().map(|i| reads(&state.rows[i])).collect()
}

/// Whether a row of the tree reads `text`.
fn shows(state: &State, text: &str) -> bool {
    state.rows.iter().any(|r| match &r.kind {
        RowKind::CommitFile { path, .. } => path == text,
        RowKind::Commit { message, .. } => message == text,
        _ => false,
    })
}

#[test]
fn the_window_is_headed_by_the_integration_branch() {
    let repo = TestRepo::new_with_remote();

    let state = repo.in_dir(State::load).unwrap();

    assert_eq!(state.heading(), "integration");
    let workdir = repo.workdir();
    let directory = workdir.file_name().unwrap().to_string_lossy();
    assert_eq!(state.repository(), directory);
}

#[test]
fn the_window_is_headed_by_a_paused_operation() {
    let (repo, _) = repo_with_a_paused_drop();

    let state = repo.in_dir(State::load).unwrap();

    assert!(
        state.heading().starts_with("Paused: loom drop"),
        "{}",
        state.heading()
    );
}

#[test]
fn the_board_places_the_repository_it_opened_on() {
    let repo = TestRepo::new_with_remote();
    repo.commit("Loose on the line", "loose.txt");

    let state = repo.in_dir(State::load).unwrap();

    let cards =
        state
            .board()
            .pieces
            .iter()
            .filter_map(|piece| match &state.rows()[piece.row?].kind {
                RowKind::Commit { message, .. } => Some(message.as_str()),
                _ => None,
            });
    assert_eq!(cards.collect::<Vec<_>>(), ["Loose on the line"]);
}

/// The snapshot of a paused operation is a placeholder: nothing of it is
/// the repository's to show.
#[test]
fn the_board_is_bare_while_an_operation_is_paused() {
    let (repo, _) = repo_with_a_paused_drop();

    let state = repo.in_dir(State::load).unwrap();

    assert_eq!(state.board(), &Board::default());
}

#[test]
fn a_commit_opens_onto_its_files_and_closes_again() {
    let mut state = state();
    let commit = row(&state, "Second on b");
    assert!(state.rows[commit].expandable && !state.rows[commit].expanded);

    state.row_toggled(commit);

    assert!(state.rows[commit].expanded);
    assert!(shows(&state, "x.rs") && shows(&state, "y.rs"));
    assert!(!shows(&state, "z.rs"), "another commit's");
    let listed = state.board().pieces.iter().map(|piece| piece.files.len());
    assert_eq!(listed.sum::<usize>(), 2);

    state.row_toggled(commit);

    assert!(!shows(&state, "y.rs"));
    assert_eq!(state.board(), state_of(info()).board(), "as it opened");
}

#[test]
fn several_commits_can_be_open_at_once() {
    let mut state = state();

    state.row_toggled(row(&state, "Second on b"));
    state.row_toggled(row(&state, "On a"));

    assert!(shows(&state, "y.rs") && shows(&state, "z.rs"));
}

#[test]
fn closing_a_branch_hides_its_commits_and_keeps_their_count() {
    let mut state = state();
    let tag = row(&state, "feature-b");
    assert!(state.rows[tag].expandable && state.rows[tag].expanded);

    state.row_toggled(tag);

    let tag = &state.rows[row(&state, "feature-b")];
    assert!(tag.expandable && !tag.expanded);
    assert!(!shows(&state, "Second on b") && !shows(&state, "First on b"));
    assert!(shows(&state, "On a"), "the other branch keeps its own");
    assert_eq!(state.owned(tag), 2);

    state.row_toggled(row(&state, "feature-b"));

    assert!(shows(&state, "Second on b") && shows(&state, "First on b"));
}

/// What is open is kept by row key, not by where the row is.
#[test]
fn a_commit_is_still_open_once_the_branch_closed_over_it_opens_again() {
    let mut state = state();
    state.row_toggled(row(&state, "First on b"));

    state.row_toggled(row(&state, "feature-b"));
    assert!(!shows(&state, "x.rs"), "hidden with its commit");
    state.row_toggled(row(&state, "feature-b"));

    assert!(shows(&state, "x.rs"));
}

#[test]
fn names_at_the_same_commit_close_and_open_together() {
    let together = RepoInfo {
        commits: vec![commit(0x01, "Shared", Some(0xAA))],
        branches: vec![branch("one", 0x01, None), branch("two", 0x01, None)],
        ..base_info()
    };
    let mut state = state_of(together);

    state.row_toggled(row(&state, "one"));

    assert!(!shows(&state, "Shared"));
    let closed = |name: &str| !state.rows[row(&state, name)].expanded;
    assert!(closed("one") && closed("two"));
    let owned = |name: &str| state.owned(&state.rows[row(&state, name)]);
    assert_eq!((owned("one"), owned("two")), (1, 1));

    state.row_toggled(row(&state, "two"));

    assert!(shows(&state, "Shared"));
}

/// ```text
/// │╭─ [top]      ● T
/// ││
/// │├─ [bottom]   ● B
/// ├╯
/// ```
#[test]
fn each_branch_of_a_stack_closes_on_its_own() {
    let stacked = RepoInfo {
        commits: vec![commit(0x02, "T", Some(0x01)), commit(0x01, "B", Some(0xAA))],
        branches: vec![branch("top", 0x02, None), branch("bottom", 0x01, None)],
        ..base_info()
    };
    let mut state = state_of(stacked);

    state.row_toggled(row(&state, "top"));

    assert!(!shows(&state, "T") && shows(&state, "B"));
    assert!(state.rows[row(&state, "bottom")].expanded);
}

/// The frames of a stack are told apart by the spacer between its branches,
/// which a closed branch keeps: without it the two names would read as
/// branches at the same commit, in one frame.
#[test]
fn a_stack_keeps_a_frame_and_a_color_for_each_branch_closed_or_not() {
    let stacked = RepoInfo {
        commits: vec![commit(0x02, "T", Some(0x01)), commit(0x01, "B", Some(0xAA))],
        branches: vec![branch("top", 0x02, None), branch("bottom", 0x01, None)],
        ..base_info()
    };
    let mut state = state_of(stacked);
    // Where each frame starts, and its color.
    let frames = |state: &State| -> Vec<(Edge, Option<usize>)> {
        let pieces = state.board().pieces.iter();
        let heads = pieces.filter(|piece| piece.color.is_some() && piece.top != Edge::Inside);
        heads.map(|piece| (piece.top, piece.color)).collect()
    };
    let open = frames(&state);
    assert_eq!(open, [(Edge::End, Some(0)), (Edge::Joint, Some(1))]);
    let merges = |state: &State| {
        let pieces = state.board().pieces.iter();
        pieces.filter(|piece| piece.woven).count()
    };
    assert_eq!(merges(&state), 1);

    state.row_toggled(row(&state, "top"));
    assert_eq!(frames(&state), open, "the upper one closed");
    assert_eq!(merges(&state), 1);

    state.row_toggled(row(&state, "bottom"));
    assert_eq!(frames(&state), open, "both closed");
    assert_eq!(merges(&state), 1, "still woven in");
    let tags = state.board().pieces.iter();
    assert_eq!(tags.filter(|p| p.kind == PieceKind::Tag).count(), 2);
}

#[test]
fn a_branch_owning_no_commit_has_nothing_to_close_onto() {
    let stale = RepoInfo {
        branches: vec![branch("stale", 0xAA, None)],
        ..base_info()
    };
    let mut state = state_of(stale);
    let tag = row(&state, "stale");

    state.row_toggled(tag);

    assert!(!state.rows[tag].expandable);
    assert_eq!(state.owned(&state.rows[tag]), 0);
    assert!(state.collapsed.is_empty());
}

#[test]
fn what_does_not_open_ignores_being_toggled() {
    let mut state = state();
    let rows = state.rows.len();

    state.row_toggled(row(&state, "upstream"));
    state.row_toggled(row(&state, "local changes"));
    state.row_toggled(rows);

    assert_eq!(state.rows.len(), rows);
    let local = HashSet::from([tree::LOCAL_CHANGES_KEY.to_string()]);
    assert_eq!(state.expanded, local, "the local changes are always open");
    assert!(state.collapsed.is_empty());
}

#[test]
fn the_local_changes_pane_lists_what_stands_for_them_all_then_each_file() {
    let state = state();

    assert_eq!(listed(&state), ["local changes", "a.rs", "b.rs", "new.rs"]);
}

#[test]
fn no_row_of_the_tree_is_listed_or_selected_while_an_operation_is_paused() {
    let (repo, _) = repo_with_a_paused_drop();
    let mut state = repo.in_dir(State::load).unwrap();

    assert!(listed(&state).is_empty());

    state.move_cursor(true);
    assert!(selected(&state).is_empty());
}

#[test]
fn a_branch_ahead_of_its_remote_counts_what_it_has_left_to_push() {
    let repo = TestRepo::new_with_remote();
    let published = repo.commit("A1", "a.txt");
    repo.commit("A2", "a2.txt");
    repo.create_branch("feat");
    let remote = "refs/remotes/origin/feat";
    repo.repo
        .reference(remote, published, true, "test")
        .unwrap();
    let mut feat = (repo.repo)
        .find_branch("feat", git2::BranchType::Local)
        .unwrap();
    feat.set_upstream(Some("origin/feat")).unwrap();

    let state = repo.in_dir(State::load).unwrap();

    assert_eq!(state.unpushed("feat"), Some(1));
    assert_eq!(state.unpushed("integration"), None, "not a branch of it");
}

#[test]
fn a_file_of_a_diff_closes_and_opens_in_the_diff_of_its_row_alone() {
    let mut state = state();
    let closed = |state: &State, key: &str| {
        let mut paths: Vec<String> = state.closed_files(key).into_iter().collect();
        paths.sort();
        paths
    };

    state.diff_file_toggled("a", "x.rs");
    state.diff_file_toggled("a", "y.rs");
    assert_eq!(closed(&state, "a"), ["x.rs", "y.rs"]);
    assert!(closed(&state, "b").is_empty());
    state.diff_file_toggled("a", "x.rs");
    assert_eq!(closed(&state, "a"), ["y.rs"], "open again");
    assert_eq!(state.diff_closes(), 3);

    state.diff_file_toggled("b", "z.rs");
    assert!(
        closed(&state, "a").is_empty(),
        "another row's diff starts open"
    );
}

#[test]
fn a_local_change_counts_the_lines_it_adds_and_removes() {
    let repo = TestRepo::new_with_remote();
    repo.write_file("a.txt", "one\ntwo\n");
    repo.stage_files(&["a.txt"]);
    repo.commit_staged("One file");
    repo.write_file("a.txt", "one\nTWO\nthree\n");
    repo.write_file("new.txt", "x\ny\n");
    std::fs::write(repo.workdir().join("blob.bin"), [0u8, 1, 2]).unwrap();

    let state = repo.in_dir(State::load).unwrap();

    assert_eq!(state.lines_changed("a.txt"), (2, 1), "against HEAD");
    assert_eq!(state.lines_changed("new.txt"), (2, 0), "untracked: its own");
    assert_eq!(
        state.lines_changed("blob.bin"),
        (0, 0),
        "binary: not counted"
    );
}

/// Auto-reload takes a rewrite of the index for a change (Spec 020).
#[test]
fn counting_a_staged_change_leaves_a_stale_index_alone() {
    let repo = TestRepo::new_with_remote();
    repo.write_file("a.txt", "one\n");
    repo.stage_files(&["a.txt"]);
    repo.commit_staged("One file");
    repo.write_file("a.txt", "one\ntwo\n");
    repo.stage_files(&["a.txt"]);
    let index = repo.repo.path().join("index");
    let modified = |path: &std::path::Path| std::fs::metadata(path).unwrap().modified().unwrap();
    let written = modified(&index);
    let touched = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
    let path = repo.workdir().join("a.txt");
    let file = std::fs::File::options().write(true).open(path).unwrap();
    file.set_modified(touched).unwrap();

    let state = repo.in_dir(State::load).unwrap();

    assert_eq!(state.lines_changed("a.txt"), (1, 0));
    assert_eq!(modified(&index), written);
}

/// Every read of the repository counted every change again, where the
/// window draws: a hundred changed files held each reload a tenth of a
/// second longer.
#[test]
fn a_local_change_is_counted_again_only_once_it_differs() {
    let repo = TestRepo::new_with_remote();
    repo.write_file("a.txt", "one\n");
    repo.write_file("b.txt", "one\n");
    repo.stage_files(&["a.txt", "b.txt"]);
    repo.commit_staged("Two files");
    repo.write_file("a.txt", "one\ntwo\n");
    repo.write_file("b.txt", "one\ntwo\n");
    repo.write_file("new.txt", "x\n");
    let mut state = repo.in_dir(State::load).unwrap();
    let read = |state: &State| repo.in_dir(|| load_snapshot(state.context)).unwrap();

    let same = read(&state);
    assert_eq!(state.changed.follow(&same), 0, "nothing differs");

    repo.write_file("a.txt", "one\ntwo\nthree\n");
    let edited = read(&state);
    assert_eq!(state.changed.follow(&edited), 1, "a.txt alone");
    assert_eq!(state.changed.lines["a.txt"], (2, 0));
    assert_eq!(state.changed.lines["b.txt"], (1, 0), "kept");

    repo.stage_files(&["b.txt", "new.txt"]);
    repo.commit_staged("One more");
    let committed = read(&state);
    assert_eq!(
        state.changed.follow(&committed),
        1,
        "HEAD moved under a.txt"
    );
    assert_eq!(
        state.changed.lines["a.txt"],
        (2, 0),
        "which still has it as it was"
    );
    assert_eq!(
        state.changed.lines.len(),
        1,
        "what is committed is forgotten"
    );
}

/// A read that failed was stamped as counted, so never tried again until the
/// file changed.
#[test]
fn an_untracked_file_that_cannot_be_read_is_not_taken_as_counted() {
    let repo = TestRepo::new_with_remote();
    repo.write_file("a.txt", "one\ntwo\n");
    std::fs::create_dir(repo.workdir().join("dir")).unwrap();

    let lines = |path: &str| untracked_lines(&repo.workdir().join(path));
    assert_eq!(lines("a.txt").unwrap(), Some(2));
    assert_eq!(lines("dir").unwrap(), None, "a folder has no count");
    assert!(lines("gone.txt").is_err());
}

#[test]
fn nothing_is_selected_when_the_window_opens() {
    let state = state();

    assert!(selected(&state).is_empty());
    assert_eq!(state.cursor_on_board(), None);
}

#[test]
fn a_click_selects_one_piece_and_ctrl_click_adds_pieces_of_its_class() {
    let mut state = state();

    select(&mut state, "First on b", &["On a"]);
    assert_eq!(selected(&state), ["First on b", "On a"]);

    select(&mut state, "Second on b", &[]);
    assert_eq!(
        selected(&state),
        ["Second on b"],
        "a plain click starts over"
    );
}

#[test]
fn ctrl_click_takes_a_selected_piece_out_again() {
    let mut state = state();

    select(&mut state, "First on b", &["On a", "First on b"]);

    assert_eq!(selected(&state), ["On a"]);
}

#[test]
fn ctrl_click_on_a_piece_of_another_class_leaves_the_selection_as_it_is() {
    let mut state = state();

    select(&mut state, "First on b", &["feature-a", "upstream"]);

    assert_eq!(selected(&state), ["First on b"]);
}

#[test]
fn shift_click_selects_up_to_the_piece_keeping_to_the_class_of_the_first() {
    let mut state = state();
    select(&mut state, "Loose", &[]);

    state.row_pressed(row(&state, "On a"), false, true);
    assert_eq!(
        selected(&state),
        ["Loose", "Second on b", "First on b", "On a"],
        "the names between are left out"
    );

    state.row_pressed(row(&state, "Second on b"), false, true);
    assert_eq!(
        selected(&state),
        ["Loose", "Second on b"],
        "still from the first one"
    );
}

#[test]
fn shift_click_with_nothing_selected_before_selects_that_piece_alone() {
    let mut state = state();

    state.row_pressed(row(&state, "On a"), false, true);

    assert_eq!(selected(&state), ["On a"]);
}

#[test]
fn shift_click_with_no_cursor_or_from_the_base_puts_the_cursor_on_the_piece() {
    let mut state = state();

    state.row_pressed(row(&state, "First on b"), false, true);
    state.move_cursor(true);
    assert_eq!(selected(&state), ["feature-a"], "with no cursor");

    select(&mut state, "upstream", &[]);
    state.row_pressed(row(&state, "Second on b"), false, true);
    state.move_cursor(true);
    assert_eq!(selected(&state), ["First on b"], "from the base");
}

#[test]
fn shift_click_across_a_closed_branch_leaves_its_hidden_commits_out() {
    let mut state = state();
    state.row_toggled(row(&state, "feature-b"));
    select(&mut state, "Loose", &[]);

    state.row_pressed(row(&state, "On a"), false, true);

    assert_eq!(selected(&state), ["Loose", "On a"]);
}

#[test]
fn shift_click_upwards_selects_the_same_range() {
    let mut state = state();
    select(&mut state, "On a", &[]);

    state.row_pressed(row(&state, "First on b"), false, true);

    assert_eq!(selected(&state), ["First on b", "On a"]);
}

#[test]
fn the_upstream_is_selected_alone() {
    let mut state = state();

    select(&mut state, "upstream", &["On a"]);
    assert_eq!(selected(&state), ["upstream"]);

    state.row_pressed(row(&state, "First on b"), false, true);
    assert_eq!(selected(&state), ["First on b"]);
}

#[test]
fn a_local_change_is_selected_as_a_piece_is_and_keeps_to_its_class() {
    let mut state = state();

    select(&mut state, "a.rs", &["new.rs", "local changes", "Loose"]);
    assert_eq!(selected(&state), ["a.rs", "new.rs"]);

    select(&mut state, "local changes", &["b.rs"]);
    assert_eq!(
        selected(&state),
        ["local changes"],
        "which stands for them all"
    );
}

#[test]
fn shift_click_from_a_local_file_onto_the_board_keeps_to_the_local_files() {
    let mut state = state();
    select(&mut state, "a.rs", &[]);

    state.row_pressed(row(&state, "Loose"), false, true);

    assert_eq!(selected(&state), ["a.rs", "b.rs", "new.rs"]);
}

#[test]
fn a_press_on_a_row_neither_pane_shows_selects_nothing() {
    let mut state = state();
    select(&mut state, "On a", &[]);
    let spacer = state
        .rows
        .iter()
        .position(|r| matches!(r.kind, RowKind::Spacer(_)));

    state.row_pressed(spacer.unwrap(), false, false);
    state.row_pressed(state.rows.len(), false, false);

    assert_eq!(selected(&state), ["On a"]);
}

#[test]
fn the_arrow_keys_step_through_the_local_changes_then_the_board_and_stop_at_its_ends() {
    let mut state = state();
    let mut walk = Vec::new();

    for _ in 0..12 {
        state.move_cursor(true);
        walk.extend(selected(&state));
    }

    assert_eq!(
        walk,
        [
            "local changes",
            "a.rs",
            "b.rs",
            "new.rs",
            "Loose",
            "feature-b",
            "Second on b",
            "First on b",
            "feature-a",
            "On a",
            "upstream",
            "upstream",
        ]
    );
    for _ in 0..12 {
        state.move_cursor(false);
    }
    assert_eq!(selected(&state), ["local changes"]);
}

#[test]
fn with_nothing_selected_the_up_arrow_starts_from_the_base() {
    let mut state = state();

    state.move_cursor(false);

    assert_eq!(selected(&state), ["upstream"]);
}

#[test]
fn an_arrow_key_narrows_a_selection_to_the_piece_it_moves_to() {
    let mut state = state();
    select(&mut state, "Second on b", &["On a"]);

    state.move_cursor(false);

    assert_eq!(selected(&state), ["feature-a"], "from the last one picked");
}

#[test]
fn right_opens_and_left_closes_what_the_selection_was_last_put_on() {
    let mut state = state();
    select(&mut state, "Second on b", &[]);

    state.expand_cursor();
    assert!(shows(&state, "y.rs"));
    state.expand_cursor();
    assert!(shows(&state, "y.rs"), "open already");

    state.collapse_cursor();
    assert!(!shows(&state, "y.rs"));
    assert_eq!(selected(&state), ["Second on b"]);

    select(&mut state, "feature-a", &[]);
    state.collapse_cursor();
    assert!(!shows(&state, "On a"));
    state.expand_cursor();
    assert!(shows(&state, "On a"));
}

#[test]
fn left_on_a_file_goes_up_to_its_commit() {
    let mut state = state();
    state.row_toggled(row(&state, "Second on b"));
    select(&mut state, "y.rs", &[]);

    state.collapse_cursor();

    assert_eq!(selected(&state), ["Second on b"]);
    assert!(shows(&state, "y.rs"), "which stays open");
}

#[test]
fn left_on_a_local_file_goes_up_to_the_local_changes_which_stay_listed() {
    let mut state = state();
    select(&mut state, "new.rs", &[]);

    state.collapse_cursor();
    assert_eq!(selected(&state), ["local changes"]);

    state.collapse_cursor();
    state.expand_cursor();
    assert_eq!(selected(&state), ["local changes"]);
    assert_eq!(listed(&state).len(), 4);
}

#[test]
fn what_is_closed_over_selected_rows_takes_them_out_of_the_selection() {
    let mut state = state();
    select(&mut state, "First on b", &["On a"]);

    state.row_toggled(row(&state, "feature-b"));

    assert_eq!(selected(&state), ["On a"]);
    state.row_toggled(row(&state, "feature-b"));
    assert_eq!(selected(&state), ["On a"], "and does not give them back");
}

#[test]
fn escape_selects_nothing_and_remembers_where_the_selection_was() {
    let mut state = state();
    select(&mut state, "feature-a", &[]);

    state.clear_selection();
    assert!(selected(&state).is_empty());
    assert_eq!(state.cursor_on_board(), None, "nothing to keep in view");

    state.move_cursor(true);
    assert_eq!(selected(&state), ["On a"]);
}

#[test]
fn the_window_is_told_where_the_selection_was_last_put() {
    let mut state = state();
    select(&mut state, "Loose", &["On a"]);

    assert_eq!(state.cursor_on_board(), Some(row(&state, "On a")));

    state.row_toggled(row(&state, "On a"));
    select(&mut state, "z.rs", &[]);
    assert_eq!(
        state.cursor_on_board(),
        Some(row(&state, "z.rs")),
        "a file of an open card"
    );
}

#[test]
fn the_window_is_told_which_local_file_the_selection_was_last_put_on() {
    let mut state = state();

    select(&mut state, "a.rs", &["new.rs"]);
    assert_eq!(state.cursor_change(), Some(2));
    assert_eq!(state.cursor_on_board(), None, "which is not on the board");

    state.clear_selection();
    assert_eq!(state.cursor_change(), None, "nothing to keep in view");

    select(&mut state, "local changes", &[]);
    assert_eq!(state.cursor_change(), None, "which is always in view");

    select(&mut state, "On a", &[]);
    assert_eq!(state.cursor_change(), None);
    assert!(state.cursor_on_board().is_some());
}

/// As in the TUI: the arrow keys go on from where they were.
#[test]
fn the_arrow_keys_go_on_from_the_piece_that_hid_the_one_they_were_on() {
    let mut state = state();
    select(&mut state, "First on b", &[]);

    state.row_toggled(row(&state, "feature-b"));
    state.move_cursor(true);

    assert_eq!(selected(&state), ["feature-a"]);
}

#[test]
fn closing_a_card_puts_the_arrow_keys_on_it_from_its_file() {
    let mut state = state();
    state.row_toggled(row(&state, "Second on b"));
    select(&mut state, "y.rs", &[]);

    state.row_toggled(row(&state, "Second on b"));
    state.move_cursor(true);

    assert_eq!(selected(&state), ["First on b"]);
}

#[test]
fn an_arrow_key_at_either_end_selects_the_piece_it_is_on_alone() {
    let mut state = state();
    select(&mut state, "local changes", &[]);
    state.clear_selection();

    state.move_cursor(false);
    assert_eq!(selected(&state), ["local changes"]);

    select(&mut state, "upstream", &[]);
    state.clear_selection();
    state.move_cursor(true);
    assert_eq!(selected(&state), ["upstream"]);
}

/// What the inspector names, or nothing.
fn inspected_title(state: &mut State) -> Option<String> {
    state.inspected().map(|shown| shown.title)
}

#[test]
fn the_inspector_shows_nothing_with_nothing_selected() {
    let mut state = state();

    assert!(state.inspected().is_none());

    select(&mut state, "On a", &[]);
    state.clear_selection();
    assert!(state.inspected().is_none(), "nor what was selected before");
}

#[test]
fn the_inspector_names_each_kind_of_piece() {
    let mut state = state();
    state.row_toggled(row(&state, "Second on b"));
    let commit = state.rows[row(&state, "Second on b")].sid.clone();
    let mut title = |text: &str| {
        select(&mut state, text, &[]);
        inspected_title(&mut state).unwrap()
    };

    assert_eq!(title("local changes"), "Local changes");
    assert_eq!(title("b.rs"), "b.rs");
    assert_eq!(title("feature-a"), "Branch feature-a");
    assert_eq!(title("Second on b"), "Second on b");
    assert_eq!(title("y.rs"), format!("y.rs  in {commit}"));
    assert_eq!(title("upstream"), "Upstream origin/main");
}

/// As the board and the local changes write the path of that file (Spec 001).
#[test]
fn the_inspector_names_a_file_from_the_directory_the_window_started_in() {
    let mut state = state_in(info(), "docs");
    state.row_toggled(row(&state, "On a"));
    select(&mut state, "z.rs", &[]);

    let title = inspected_title(&mut state).unwrap();

    assert!(title.starts_with("../z.rs  in "), "{title}");
    select(&mut state, "a.rs", &[]);
    assert_eq!(inspected_title(&mut state).unwrap(), "../a.rs");
}

#[test]
fn the_inspector_shows_the_diff_of_a_local_file_and_of_all_of_them() {
    let repo = TestRepo::new_with_remote();
    repo.commit("Loose on the line", "loose.txt");
    repo.write_file("loose.txt", "new line\n");
    let mut state = repo.in_dir(State::load).unwrap();

    select(&mut state, "loose.txt", &[]);
    let file = state.inspected().unwrap().diff.to_string();
    select(&mut state, "local changes", &[]);
    let all = state.inspected().unwrap().diff.to_string();

    assert!(file.contains("+new line"), "{file}");
    assert!(all.contains("+new line"), "{all}");
}

#[test]
fn the_inspector_shows_the_piece_the_selection_was_last_put_on() {
    let mut state = state();

    select(&mut state, "First on b", &["On a"]);

    assert!(inspected_title(&mut state).unwrap().ends_with("On a"));
}

/// The one it was last put on can be taken out of the selection again.
#[test]
fn the_inspector_falls_back_on_the_first_selected_piece() {
    let mut state = state();

    select(&mut state, "Second on b", &["First on b", "On a", "On a"]);

    assert!(
        inspected_title(&mut state)
            .unwrap()
            .ends_with("Second on b")
    );
}

#[test]
fn the_inspector_keeps_to_what_is_selected_when_a_branch_closes_over_the_rest() {
    let mut state = state();
    select(&mut state, "On a", &["First on b"]);

    state.row_toggled(row(&state, "feature-b"));

    assert!(inspected_title(&mut state).unwrap().ends_with("On a"));
}

#[test]
fn the_inspector_says_what_the_upstream_holds() {
    let mut state = state();
    select(&mut state, "upstream", &[]);

    let shown = state.inspected().unwrap();

    assert_eq!(
        shown.diff,
        "upstream: origin/main\ncommon base: aaa0000 Initial commit\n0 new commit(s) on the remote"
    );
}

/// The window asks at each sync: a resize must not start git again.
#[test]
fn the_diff_of_a_piece_is_read_from_git_once() {
    let repo = TestRepo::new_with_remote();
    repo.commit("Loose on the line", "loose.txt");
    let mut state = repo.in_dir(State::load).unwrap();
    select(&mut state, "Loose on the line", &[]);

    let first = state.inspected().unwrap().diff.to_string();
    assert!(first.starts_with("commit "), "{first}");
    assert!(first.contains("+++ b/loose.txt"), "{first}");

    state.snapshot.workdir = PathBuf::from("gui-test-fixture-has-no-workdir");
    assert_eq!(state.inspected().unwrap().diff, first);
}

#[test]
fn each_inspected_piece_is_told_from_the_others_by_its_key() {
    let mut state = state();
    select(&mut state, "On a", &[]);
    let commit = state.inspected().unwrap().key.to_string();

    select(&mut state, "feature-a", &[]);
    let branch = state.inspected().unwrap().key.to_string();

    assert_ne!(commit, branch);
    select(&mut state, "On a", &[]);
    assert_eq!(state.inspected().unwrap().key, commit);
}

#[test]
fn the_width_of_a_tab_is_the_repositorys() {
    let repo = TestRepo::new_with_remote();
    repo.set_config("loom.tuiTabWidth", "2");

    let state = repo.in_dir(State::load).unwrap();

    assert_eq!(state.tab_width(), 2);
}

// ── Commands ──

/// Take in what the worker sent until `done` holds.
pub(crate) fn tick_until(state: &mut State, done: impl Fn(&State) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !done(state) {
        assert!(Instant::now() < deadline, "timed out");
        state.tick();
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn the_status_bar_names_the_command_running_and_the_step_it_is_at() {
    let mut state = state();
    let (go, wait) = channel::<()>();
    state.worker.run("loom update".to_string(), move || {
        ui::spinner(Some("Fetching"));
        let _ = wait.recv();
        Err(Cancelled.into())
    });

    tick_until(&mut state, |state| {
        state.status().1 == "loom update — Fetching"
    });
    assert!(state.busy());
    assert!(!state.may_close(), "its git would be killed mid-way");
    assert_eq!(
        state.status(),
        (
            Level::Warn,
            "A command is running: wait for it to end".to_string()
        )
    );
    go.send(()).unwrap();
    tick_until(&mut state, |state| !state.busy());

    assert_eq!(state.status(), (Level::Plain, "Cancelled".to_string()));
    assert!(state.may_close());
}

#[test]
fn what_the_command_running_asks_is_asked_over_the_window() {
    let mut state = state();
    let (seen, answers) = channel();
    state.worker.run("loom drop a".to_string(), move || {
        let answer = ui::prompt(PromptKind::Confirm, "Drop it?", None)?;
        seen.send(answer).unwrap();
        Err(Cancelled.into())
    });

    tick_until(&mut state, |state| state.form().is_some());
    let form = state.form().unwrap();
    assert_eq!(
        (form.title.as_str(), form.body.as_str()),
        ("loom drop a", "Drop it?")
    );
    state.form_accepted("", None, 0);

    assert_eq!(answers.recv().unwrap(), Answer::Bool(true));
    tick_until(&mut state, |state| !state.busy());
}

#[test]
fn a_command_that_went_through_is_summed_up_by_its_last_success() {
    let mut state = state();
    state.worker.log.push(LogEntry {
        command: "loom drop a b".to_string(),
        lines: vec![
            (Level::Success, "Dropped `a`".to_string()),
            (Level::Plain, "a note".to_string()),
            (Level::Success, "Dropped `b`\nwith a hint".to_string()),
        ],
    });

    state.report(Ended::Done);

    assert_eq!(
        state.status(),
        (
            Level::Success,
            "Dropped `b` (and 1 more in the log)".to_string()
        )
    );
    assert!(state.form().is_none());
}

#[test]
fn a_command_that_failed_says_why_over_the_window_unless_the_log_shows_it() {
    let mut state = state();
    let error = "Push refused\nIf `a` has diverged on the remote, pick Force push in its menu";
    state.worker.log.push(LogEntry {
        command: "loom push a".to_string(),
        lines: vec![(Level::Error, error.to_string())],
    });

    state.report(Ended::Failed(error.to_string()));

    assert_eq!(state.status(), (Level::Error, "Push refused".to_string()));
    let form = state.form().unwrap();
    assert_eq!(
        (form.title.as_str(), form.body.as_str()),
        ("loom push a", "Push refused")
    );
    state.form_accepted("", None, 0);
    state.open_log();
    state.report(Ended::Failed(error.to_string()));
    assert!(state.form().is_none());
}

#[test]
fn a_command_that_ended_shows_the_repository_as_it_left_it() {
    let repo = TestRepo::new_with_remote();
    repo.commit("Loose on the line", "loose.txt");
    let mut state = repo.in_dir(State::load).unwrap();
    select(&mut state, "Loose on the line", &[]);
    state.worker.run("loom commit".to_string(), || Ok(()));
    repo.write_file("made.txt", "by the command\n");

    repo.in_dir(|| tick_until(&mut state, |state| !state.busy()));

    assert_eq!(listed(&state), ["local changes", "made.txt"]);
    assert_eq!(selected(&state), ["Loose on the line"]);
    assert_eq!(state.status(), (Level::Success, "Done".to_string()));
}

#[test]
fn a_selection_goes_to_the_cursor_row_after_a_command_else_to_its_place() {
    let mut state = state();
    select(&mut state, "feature-a", &[]);
    state.apply(snapshot_in(info(), ""), Read::Command);
    assert_eq!(selected(&state), ["feature-a"], "the same row");

    select(&mut state, "On a", &[]);
    let mut reworded = info();
    reworded.commits[2] = commit(0xA2, "On a, reworded", Some(0xAA));
    reworded.branches[1] = branch("feature-a", 0xA2, Some(RemoteStatus::Synced));
    state.apply(snapshot_in(reworded, ""), Read::Command);
    assert_eq!(selected(&state), ["On a, reworded"], "what is in its place");

    select(&mut state, "a.rs", &["b.rs"]);
    let mut committed = info();
    committed
        .working_changes
        .retain(|change| change.path == "new.rs");
    state.apply(snapshot_in(committed, ""), Read::Command);
    assert_eq!(selected(&state), ["new.rs"], "the nearest above its place");
}

#[test]
fn nothing_is_selected_after_a_command_run_with_nothing_selected() {
    let mut state = state();
    select(&mut state, "feature-a", &[]);
    state.clear_selection();

    state.apply(snapshot_in(info(), ""), Read::Command);

    assert!(selected(&state).is_empty());
}

#[test]
fn the_log_or_the_help_opens_over_the_window_and_closes_again() {
    let mut state = state();
    assert_eq!(state.reader(), None);

    state.open_log();
    assert_eq!(state.reader(), Some(&Reader::Log));
    assert!(state.held(), "nothing starts under it");
    state.close_reader();
    state.open_help();
    assert_eq!(state.reader(), Some(&Reader::Help));
    state.close_reader();

    assert_eq!(state.reader(), None);
}

#[test]
fn the_about_opens_over_the_window_as_the_log_does() {
    let mut state = state();

    state.open_about();

    assert_eq!(state.reader(), Some(&Reader::About));
    assert!(state.held(), "nothing starts under it");
    state.close_reader();
    assert_eq!(state.reader(), None);
}

#[test]
fn the_trace_opens_on_the_latest_one() {
    let repo = TestRepo::new_with_remote();
    let mut state = repo.in_dir(State::load).unwrap();

    state.open_trace();
    assert_eq!(state.reader(), None);
    assert_eq!(
        state.status(),
        (
            Level::Plain,
            "No trace yet: run a command first".to_string()
        )
    );
    let logs = repo.repo.path().join("loom").join("logs");
    std::fs::create_dir_all(&logs).unwrap();
    std::fs::write(logs.join("1.log"), "older").unwrap();
    std::fs::write(logs.join("2.log"), "latest").unwrap();
    state.open_trace();
    let Some(Reader::Trace { path, content }) = state.reader() else {
        panic!("no trace");
    };
    assert_eq!(content, "latest");
    assert!(path.ends_with("loom/logs/2.log"), "{path}");
}

#[test]
fn the_window_reads_the_repository_again_once_it_changed() {
    let repo = TestRepo::new_with_remote();
    let mut state = repo.in_dir(State::load).unwrap();
    let mut later = Instant::now();
    let mut check = |state: &mut State| {
        later += Duration::from_secs(3);
        repo.in_dir(|| state.watch_repo(later))
    };
    assert!(!check(&mut state), "nothing changed");

    repo.write_file("new.txt", "new\n");
    repo.stage_files(&["new.txt"]);
    repo.commit_staged("Add new");
    state.open_log();
    let reads = state.reads();
    assert!(!check(&mut state), "not under the log");
    state.close_reader();
    assert!(check(&mut state), "at the first check after it");

    assert_eq!(state.reads(), reads + 1);
    assert_eq!(
        state.status(),
        (Level::Plain, "Reloaded: the repository changed".to_string())
    );
    assert!(!check(&mut state), "its own read taken as the last");
    repo.in_dir(|| state.reload_asked());
    assert_eq!(state.reads(), reads + 2);
    assert_eq!(state.status(), (Level::Plain, "Reloaded".to_string()));
}

#[test]
fn a_branch_a_command_created_or_renamed_is_selected_once_it_is_read() {
    let mut state = state();
    state.next_cursor = Some(tree::branch_key("feature-a"));

    state.apply(snapshot_in(info(), ""), Read::Command);

    assert_eq!(selected(&state), ["feature-a"]);
    assert!(state.next_cursor.is_none());
}

#[test]
fn each_read_of_the_repository_is_counted() {
    let mut state = state();
    let before = state.reads();

    state.apply(snapshot_in(info(), ""), Read::Command);

    assert_eq!(state.reads(), before + 1);
}

#[test]
fn a_read_of_the_windows_own_keeps_what_is_selected_and_still_shown() {
    let mut state = state();
    select(&mut state, "a.rs", &["b.rs"]);
    state.apply(snapshot_in(info(), ""), Read::Watched);
    assert_eq!(selected(&state), ["a.rs", "b.rs"]);

    let mut committed = info();
    committed
        .working_changes
        .retain(|change| change.path != "a.rs");
    state.apply(snapshot_in(committed.clone(), ""), Read::Asked);
    assert_eq!(selected(&state), ["b.rs"], "what is left of it");
    assert_eq!(inspected_title(&mut state).as_deref(), Some("b.rs"));

    committed
        .working_changes
        .retain(|change| change.path == "new.rs");
    state.apply(snapshot_in(committed, ""), Read::Asked);
    assert!(selected(&state).is_empty(), "nothing else");
}

#[test]
fn a_read_of_the_windows_own_leaves_the_cursor_on_its_row() {
    let mut state = state();
    // Control-clicked twice, b.rs keeps the cursor but not the selection.
    select(&mut state, "new.rs", &["b.rs", "b.rs"]);

    state.apply(snapshot_in(info(), ""), Read::Watched);

    assert_eq!(selected(&state), ["new.rs"]);
    assert_eq!(state.cursor_index(), Some(row(&state, "b.rs")));
    let mut gone = info();
    gone.working_changes.retain(|change| change.path != "b.rs");
    state.apply(snapshot_in(gone, ""), Read::Watched);
    let to_new = Some(row(&state, "new.rs"));
    assert_eq!(state.cursor_index(), to_new, "once its row is gone");
}

/// The read may have put another piece under the menu.
#[test]
fn a_menu_picked_after_the_repository_was_read_again_runs_nothing() {
    let mut state = state();
    assert!(state.row_menu(row(&state, "feature-a")));
    state.apply(snapshot_in(info(), ""), Read::Watched);

    state.menu_picked(Cmd::Reword);

    assert!(state.form().is_none());
    assert_eq!(
        state.status(),
        (
            Level::Warn,
            "The repository changed: open the menu again".to_string()
        )
    );
    assert!(state.row_menu(row(&state, "feature-a")));
    state.menu_picked(Cmd::Reword);
    assert!(state.form().is_some());
}

#[test]
fn a_file_saved_is_read_again_without_a_word() {
    let repo = TestRepo::new_with_remote();
    let mut state = repo.in_dir(State::load).unwrap();
    let reads = state.reads();

    repo.write_file("saved.txt", "saved\n");
    // The OS tells the change on a thread of its own.
    let deadline = Instant::now() + Duration::from_secs(5);
    while state.reads() == reads && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
        repo.in_dir(|| state.watch_repo(Instant::now() + Duration::from_millis(300)));
    }

    assert!(listed(&state).contains(&"saved.txt".to_string()));
    assert_ne!(state.status().1, "Reloaded: the repository changed");
}

#[test]
fn a_failure_auto_reload_meets_again_is_said_once_in_the_status_bar() {
    let repo = TestRepo::new_with_remote();
    let mut state = repo.in_dir(State::load).unwrap();
    repo.create_branch("side");
    repo.switch_branch("side");

    repo.in_dir(|| {
        assert!(!state.reload_as(Read::Watched));
        assert!(state.form().is_none(), "not over the window");
        assert_eq!(state.status().0, Level::Error);
        state.say(Level::Plain, "Done");
        assert!(!state.reload_as(Read::Watched));
        assert_eq!(state.status().1, "Done", "the same failure");
        state.reload_asked();
        assert!(state.form().is_some(), "asked for, it is shown");
    });
}

#[test]
fn the_watch_waits_for_a_dialog_and_a_command_running() {
    let repo = TestRepo::new_with_remote();
    let mut state = repo.in_dir(State::load).unwrap();
    let mut later = Instant::now();
    let mut check = |state: &mut State| {
        later += Duration::from_secs(3);
        repo.in_dir(|| state.watch_repo(later))
    };
    let commit = |path: &str| {
        repo.write_file(path, "new\n");
        repo.stage_files(&[path]);
        repo.commit_staged(path);
    };

    commit("one.txt");
    state.open_form(Form::notice("", "over the panes"));
    assert!(!check(&mut state), "under a dialog");
    state.form_cancelled();
    assert!(check(&mut state), "at the first check after it");

    commit("two.txt");
    let (go, wait) = channel::<()>();
    state.worker.run("loom update".to_string(), move || {
        let _ = wait.recv();
        Err(Cancelled.into())
    });
    assert!(!check(&mut state), "while a command runs");
    assert!(!shows(&state, "two.txt"));
    go.send(()).unwrap();
    repo.in_dir(|| tick_until(&mut state, |state| !state.busy()));
    check(&mut state);
    assert!(shows(&state, "two.txt"), "by a check after it");
}

fn local_layout(repo: &TestRepo) -> Option<String> {
    let config = std::fs::read_to_string(repo.repo.path().join("config")).unwrap();
    let line = config.lines().find(|line| line.contains("guiLayout"))?;
    Some(line.split('=').nth(1)?.trim().to_string())
}

#[test]
fn the_layout_is_the_key_else_side_by_side() {
    let repo = TestRepo::new_with_remote();
    assert_eq!(
        repo.in_dir(State::load).unwrap().layout(),
        PaneLayout::SideBySide
    );

    repo.set_config("loom.tuiLayout", "stacked");
    assert_eq!(
        repo.in_dir(State::load).unwrap().layout(),
        PaneLayout::SideBySide,
        "the TUI's key is not the window's"
    );

    repo.set_config("loom.guiLayout", "stacked");
    assert_eq!(
        repo.in_dir(State::load).unwrap().layout(),
        PaneLayout::Stacked
    );

    repo.set_config("loom.guiLayout", "sideways");
    assert_eq!(
        repo.in_dir(State::load).unwrap().layout(),
        PaneLayout::SideBySide
    );
}

#[test]
fn the_layout_flag_wins_over_the_key_and_writes_nothing() {
    let repo = TestRepo::new_with_remote();
    repo.set_config("loom.guiLayout", "stacked");

    let state = repo
        .in_dir(|| State::load_with(Some(PaneLayout::SideBySide), Recent::default()))
        .unwrap();
    assert_eq!(state.layout(), PaneLayout::SideBySide);
    assert_eq!(local_layout(&repo).as_deref(), Some("stacked"));

    let state = repo
        .in_dir(|| State::load_with(None, Recent::default()))
        .unwrap();
    assert_eq!(state.layout(), PaneLayout::Stacked, "no flag: the key");

    let repo = TestRepo::new_with_remote();
    let state = repo
        .in_dir(|| State::load_with(Some(PaneLayout::Stacked), Recent::default()))
        .unwrap();
    assert_eq!(state.layout(), PaneLayout::Stacked);
    assert_eq!(
        local_layout(&repo).as_deref(),
        Some("side-by-side"),
        "the flag alone writes nothing"
    );
}

#[test]
fn a_toggle_flips_the_layout_and_saves_the_one_it_goes_to() {
    let repo = TestRepo::new_with_remote();
    // No layout, so a write on load shows.
    repo.set_config("loom.guiLayout", "sideways");
    let mut state = repo.in_dir(State::load).unwrap();
    assert_eq!(
        local_layout(&repo).as_deref(),
        Some("sideways"),
        "loading writes nothing"
    );

    assert!(state.toggle_layout());
    assert_eq!(state.layout(), PaneLayout::Stacked);
    assert_eq!(local_layout(&repo).as_deref(), Some("stacked"));

    assert!(state.toggle_layout());
    assert_eq!(state.layout(), PaneLayout::SideBySide);
    assert_eq!(local_layout(&repo).as_deref(), Some("side-by-side"));
    assert_eq!(state.status().1, "", "nothing to say");
}

#[test]
fn a_toggle_that_cannot_be_saved_still_applies_and_says_so() {
    let mut state = state();

    assert!(state.toggle_layout());

    assert_eq!(state.layout(), PaneLayout::Stacked);
    assert_eq!(
        state.status(),
        (Level::Warn, "could not save loom.guiLayout".to_string())
    );
}

#[test]
fn a_toggle_is_refused_under_a_dialog_a_reader_and_a_drag() {
    let mut state = state();

    state.open_form(Form::notice("", "over the panes"));
    assert!(!state.toggle_layout());
    state.form_cancelled();

    state.open_help();
    assert!(!state.toggle_layout());
    state.close_reader();

    select(&mut state, "b.rs", &[]);
    assert!(state.drag_started(row(&state, "b.rs")));
    assert!(!state.toggle_layout(), "a held drag");
    state.drag_cancelled();

    select(&mut state, "Loose", &[]);
    state.prepare(Cmd::Move);
    assert!(state.drag().is_some_and(|drag| !drag.held()));
    assert!(!state.toggle_layout(), "the click pick");
    state.drag_cancelled();

    assert_eq!(state.layout(), PaneLayout::SideBySide);
    assert_eq!(state.status().0, Level::Plain, "no write was tried");
    assert!(state.toggle_layout(), "free again");
}

#[test]
fn a_toggle_works_while_a_command_runs() {
    let repo = TestRepo::new_with_remote();
    let mut state = repo.in_dir(State::load).unwrap();
    let (go, wait) = channel::<()>();
    state.worker.run("loom update".to_string(), move || {
        let _ = wait.recv();
        Err(Cancelled.into())
    });
    assert!(state.busy());

    assert!(state.toggle_layout());

    assert_eq!(state.layout(), PaneLayout::Stacked);
    assert_eq!(local_layout(&repo).as_deref(), Some("stacked"));
    go.send(()).unwrap();
    repo.in_dir(|| tick_until(&mut state, |state| !state.busy()));
}

#[test]
fn a_toggle_makes_the_watch_read_nothing_again() {
    let repo = TestRepo::new_with_remote();
    let mut state = repo.in_dir(State::load).unwrap();
    let reads = state.reads();
    let mut later = Instant::now();

    assert!(state.toggle_layout());

    later += Duration::from_secs(3);
    assert!(!repo.in_dir(|| state.watch_repo(later)));
    later += Duration::from_secs(3);
    assert!(!repo.in_dir(|| state.watch_repo(later)));
    assert_eq!(state.reads(), reads);
}

// ── The diff against what is pushed ──

/// The key, the diff and the view of what the inspector shows.
fn inspector(state: &mut State) -> (String, String, Option<DiffView>) {
    let shown = state.inspected().unwrap();
    (shown.key.to_string(), shown.diff.to_string(), shown.view)
}

#[test]
fn a_piece_with_a_pushed_version_shows_its_full_diff_or_what_changed_since_the_push() {
    let repo = repo_with_a_branch_rewritten_since_its_push();
    let mut state = repo.in_dir(State::load).unwrap();
    select(&mut state, "feature", &[]);
    let (full_key, full, view) = inspector(&mut state);
    assert_eq!(view, Some(DiffView::Full));
    assert!(full.contains("+new") && !full.contains("-old"), "{full}");

    state.show_diff(DiffView::Remote);
    let (key, remote, view) = inspector(&mut state);
    assert_eq!(view, Some(DiffView::Remote));
    assert!(
        remote.contains("-old") && remote.contains("+new"),
        "{remote}"
    );
    assert!(!remote.contains("upstream.txt"), "{remote}");
    // The window builds the lines of a diff again once its key is another.
    assert_ne!(key, full_key);

    state.show_diff(DiffView::Full);
    let again = inspector(&mut state);
    assert_eq!(again, (full_key, full, Some(DiffView::Full)));
}

#[test]
fn a_piece_with_no_pushed_version_keeps_its_full_diff_and_offers_no_other() {
    let repo = repo_with_a_branch_rewritten_since_its_push();
    let mut state = repo.in_dir(State::load).unwrap();
    state.show_diff(DiffView::Remote);

    for piece in ["Loose", "upstream"] {
        select(&mut state, piece, &[]);
        let (key, _, view) = inspector(&mut state);
        assert_eq!(view, None, "{piece}");
        assert!(!key.starts_with("remote:"), "{piece}");
    }
}

#[test]
fn a_paused_operation_offers_no_other_diff() {
    let (repo, _) = repo_with_a_paused_drop();
    let mut state = repo.in_dir(State::load).unwrap();
    state.show_diff(DiffView::Remote);

    assert_eq!(inspector(&mut state).2, None);
}

/// `Tab` still reaches the switch under a dialog.
#[test]
fn the_switch_turns_nothing_under_a_dialog() {
    let mut state = state();
    select(&mut state, "feature-a", &[]);
    state.open_form(Form::notice("", "over the panes"));

    state.show_diff(DiffView::Remote);
    state.form_cancelled();

    assert_eq!(state.inspected().unwrap().view, Some(DiffView::Full));
}
