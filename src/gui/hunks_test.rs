use super::*;
use crate::core::diff::DiffHunk;
use crate::core::hunk_select::{self, HunkArgs};
use crate::core::hunks::{HunkEntry, HunkOrigin};
use crate::core::staging;
use crate::core::test_helpers::TestRepo;
use crate::core::test_helpers::oid;
use crate::gui::commands::Cmd;
use crate::gui::drag::{Hit, Role};
use crate::gui::model;
use crate::gui::state::tests::{on, row, select, state, tick_until};
use crate::gui::ui::{DiffKind, DiffRow, FileStatus};
use crate::session::action::LogEntry;
use crate::session::snapshot::CommitDest;
use crate::session::tree::RowKind;

/// A file of a commit changed in a hunk per text, none kept.
fn file(path: &str, hunks: &[&str]) -> FileEntry {
    let hunks = hunks.iter().map(|text| HunkEntry {
        hunk: DiffHunk {
            text: format!("@@ -1 +1 @@\n-{text}\n+{text}, changed\n"),
            modified_lines: vec![1],
        },
        selected: false,
        origin: HunkOrigin::Commit,
    });
    FileEntry {
        path: path.to_string(),
        hunks: hunks.collect(),
        index_status: 'M',
        worktree_status: ' ',
        binary: false,
    }
}

/// The picker open on `files`, to split the commit "On a".
fn picking(files: Vec<FileEntry>) -> (State, git2::Oid) {
    let mut state = state();
    let commit = match state.rows[row(&state, "On a")].kind {
        RowKind::Commit { oid, .. } => oid,
        _ => unreachable!(),
    };
    open(&mut state, files, Vec::new(), PickFor::Split { commit });
    (state, commit)
}

fn open(state: &mut State, files: Vec<FileEntry>, stamp: Stamp, purpose: PickFor) {
    state.pick = Some(Pick::Open(HunkPick {
        files,
        current: 0,
        hunk: 0,
        stamp,
        purpose,
        title: String::new(),
        error: String::new(),
    }));
}

/// The rows of `pick` as the window shows them.
fn rows_of(pick: &HunkPick, cwd_prefix: &str) -> Vec<DiffRow> {
    let mut rows = model::pick_lines(pick, cwd_prefix, 4);
    model::mark_pick(&mut rows, pick);
    rows
}

fn kept(state: &State) -> Vec<Vec<bool>> {
    let files = &state.hunk_pick().unwrap().files;
    let hunks = files
        .iter()
        .map(|f| f.hunks.iter().map(|h| h.selected).collect());
    hunks.collect()
}

#[test]
fn a_hunk_is_kept_alone_or_with_its_whole_file() {
    let (mut state, _) = picking(vec![
        file("a.rs", &["one", "two"]),
        file("b.rs", &["three"]),
    ]);

    state.hunk_toggled(1);
    assert_eq!(kept(&state), [vec![false, true], vec![false]]);
    state.hunk_file_toggled(0);
    assert_eq!(kept(&state), [vec![true, true], vec![false]], "some: all");
    state.hunk_file_toggled(0);
    assert_eq!(kept(&state), [vec![false, false], vec![false]], "all: none");

    state.hunk_file_picked(1);
    state.hunk_toggled(0);
    assert_eq!(kept(&state), [vec![false, false], vec![true]]);
    state.hunks_kept(true);
    assert_eq!(state.hunk_pick().unwrap().kept(), (3, 3));
}

#[test]
fn the_picker_shows_every_file_and_each_hunk_under_its_band() {
    let mut deleted = file("gone.rs", &["gone"]);
    deleted.hunks[0].hunk.text = "(file deleted)".to_string();
    let (mut state, _) = picking(vec![file("src/a.rs", &["one", "two"]), deleted]);
    state.hunk_toggled(1);

    let pick = state.hunk_pick().unwrap();
    let rows = rows_of(pick, "src");
    let read: Vec<_> = (rows.iter())
        .map(|r| {
            (
                r.kind,
                r.file,
                r.hunk,
                r.kept,
                r.cursor,
                r.old.as_str(),
                r.text.as_str(),
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            (DiffKind::File, 0, 0, false, false, "", "a.rs"),
            (DiffKind::Band, 0, 0, false, false, "Line 1", ""),
            (DiffKind::Removed, 0, 0, false, false, "1", "one"),
            (DiffKind::Added, 0, 0, false, false, "", "one, changed"),
            (DiffKind::Band, 0, 1, true, true, "Line 1", ""),
            (DiffKind::Removed, 0, 1, true, true, "1", "two"),
            (DiffKind::Added, 0, 1, true, true, "", "two, changed"),
            (DiffKind::Gap, 0, 0, false, false, "", ""),
            (DiffKind::File, 1, 0, false, false, "", "gone.rs"),
            (DiffKind::Band, 1, 0, false, false, "file deleted", ""),
        ],
        "a label for a whole file, not a line of it"
    );
    let headers: Vec<_> = (rows.iter())
        .filter(|r| r.kind == DiffKind::File)
        .map(|r| (r.status, r.tally.as_str(), r.kept, r.mixed))
        .collect();
    assert_eq!(
        headers,
        [
            (FileStatus::Modified, "1 of 2 kept", false, true),
            (FileStatus::Modified, "0 of 1 kept", false, false)
        ]
    );
    let files = model::hunk_files(pick, "src");
    let read: Vec<_> = (files.iter())
        .map(|f| {
            (
                f.name.as_str(),
                f.status,
                f.kept.as_str(),
                f.checked,
                f.mixed,
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            ("a.rs", FileStatus::Modified, "1/2", false, true),
            ("gone.rs", FileStatus::Modified, "0/1", false, false)
        ]
    );
    let picking = model::picking(pick);
    assert_eq!(picking.summary, "1 of 3 hunks");
    assert_eq!(picking.confirm, "Split off 1 hunk…");
}

// The window reads the hunks of a picker once, as it opens, and marks those
// rows again at each change.
#[test]
fn rows_read_as_the_picker_opens_follow_what_it_keeps() {
    let files = vec![file("a.rs", &["one", "two"]), file("b.rs", &["three"])];
    let (mut state, _) = picking(files);
    let mut read = model::pick_lines(state.hunk_pick().unwrap(), "", 4);

    state.hunk_toggled(1);
    state.hunk_cursor_moved(true);
    state.hunk_file_toggled(1);

    let pick = state.hunk_pick().unwrap();
    model::mark_pick(&mut read, pick);
    assert!(read == rows_of(pick, ""), "as if read anew");
    assert!(read.iter().any(|row| row.kept), "marked");
}

#[test]
fn the_picker_says_where_the_hunk_of_the_cursor_and_each_file_lie() {
    let files = vec![file("a.rs", &["one", "two"]), file("b.rs", &["three"])];
    let (mut state, _) = picking(files);
    state.hunk_cursor_moved(true);

    let rows = rows_of(state.hunk_pick().unwrap(), "");

    // Each hunk is its band and two lines; the files are a row apart.
    assert_eq!(model::pick_spot(&rows), Some((4, 3)));
    assert_eq!(model::pick_file_row(&rows, 0), 0);
    assert_eq!(model::pick_file_row(&rows, 1), 8);
}

// A file emptied but kept once read `Deleted`, and one that was empty `New
// file`: their hunks' headers say so, their status letters do not.
#[test]
fn the_picker_names_hunks_by_what_happened_to_their_file() {
    let with = |path: &str, text: &str, index: char| {
        let mut entry = file(path, &[""]);
        entry.hunks[0].hunk.text = text.to_string();
        entry.index_status = index;
        entry
    };
    let files = vec![
        with("emptied.rs", "@@ -1,2 +0,0 @@\n-one\n-two\n", 'M'),
        with("filled.rs", "@@ -0,0 +1 @@\n+one\n", 'M'),
        with("added.rs", "@@ -0,0 +1 @@\n+one\n", 'A'),
    ];
    let (state, _) = picking(files);

    let rows = rows_of(state.hunk_pick().unwrap(), "");

    let bands: Vec<&str> = (rows.iter())
        .filter(|r| r.kind == DiffKind::Band)
        .map(|r| r.old.as_str())
        .collect();
    assert_eq!(bands, ["After line 0", "Line 1", "New file, 1 line"]);
}

#[test]
fn the_cursor_goes_from_hunk_to_hunk_across_the_files() {
    let files = vec![file("a.rs", &["one", "two"]), file("b.rs", &["three"])];
    let (mut state, _) = picking(files);
    let at = |state: &State| {
        let pick = state.hunk_pick().unwrap();
        (pick.current, pick.hunk)
    };

    assert_eq!(at(&state), (0, 0));
    state.hunk_cursor_moved(false);
    assert_eq!(at(&state), (0, 0), "nothing over the first");
    state.hunk_cursor_moved(true);
    state.hunk_cursor_moved(true);
    assert_eq!(at(&state), (1, 0), "into the next file");
    state.hunk_cursor_moved(true);
    assert_eq!(at(&state), (1, 0), "nothing under the last");
    state.hunk_cursor_toggled();
    assert_eq!(kept(&state), [vec![false, false], vec![true]]);
    state.hunk_cursor_moved(false);
    assert_eq!(at(&state), (0, 1), "the last hunk of the file before");
    state.hunk_cursor_file_toggled();
    assert_eq!(kept(&state), [vec![true, true], vec![true]]);

    state.hunk_clicked(1, 0);
    assert_eq!(at(&state), (1, 0), "a click takes the cursor");
    assert_eq!(kept(&state), [vec![true, true], vec![false]]);
    state.hunk_clicked(0, 2);
    state.hunk_clicked(2, 0);
    assert_eq!(at(&state), (1, 0), "a hunk that is not there takes nothing");
    state.hunk_file_picked(0);
    assert_eq!(at(&state), (0, 0), "a file picked: its first hunk");
}

#[test]
fn a_split_keeps_a_hunk_on_each_side_then_asks_its_message() {
    let (mut state, commit) = picking(vec![file("a.rs", &["one", "two"])]);

    assert_eq!(state.confirm_pick(), None);
    let pick = state.hunk_pick().expect("still open");
    assert_eq!(pick.error, "Nothing kept for the first commit");
    state.hunks_kept(true);
    assert_eq!(state.confirm_pick(), None);
    let pick = state.hunk_pick().expect("still open");
    assert_eq!(pick.error, "Nothing left for the second commit");

    state.hunk_toggled(1);
    assert_eq!(state.confirm_pick(), None);
    assert!(state.hunk_pick().is_none());
    let form = state.form().expect("the message asked");
    assert!(form.detail.starts_with("The hunks kept"), "{}", form.detail);
    let read = [file("a.rs", &["one", "two"])];
    let from = hunk_select::fingerprint(&commit.to_string(), None, &read);
    assert_eq!(
        state.accept("First half", None, 0),
        Some(Action::Split {
            commit: commit.to_string(),
            files: Vec::new(),
            hunks: Some(HunkArgs::new(vec!["a.rs:1".to_string()], Some(from))),
            message: Some("First half".to_string()),
        })
    );
}

/// `Tab` still reaches the panes under it.
#[test]
fn nothing_starts_under_the_hunk_picker() {
    let (mut state, _) = picking(vec![file("a.rs", &["one"])]);
    select(&mut state, "Loose", &[]);

    assert_eq!(state.prepare(Cmd::Drop), None);
    assert!(!state.row_menu(row(&state, "Loose")));
    state.hunks_cancelled();
    assert!(matches!(
        state.prepare(Cmd::Drop),
        Some(Action::Drop { .. })
    ));
}

#[test]
fn a_pick_to_commit_asks_its_message_and_destination_next() {
    let mut state = state();
    let stamp = vec![None];
    let files = vec![file("a.rs", &["one", "two"])];
    open(&mut state, files, stamp.clone(), PickFor::CommitHunks);

    assert_eq!(state.confirm_pick(), None);
    let pick = state.hunk_pick().expect("still open");
    assert_eq!(pick.error, "Nothing kept for the commit");
    state.hunk_toggled(1);
    assert_eq!(state.confirm_pick(), None);

    assert!(state.hunk_pick().is_none());
    assert_eq!(state.form().expect("its dialog").body, "Commit 1 hunk");
    assert_eq!(state.accept("Add a", None, usize::MAX), None);
    assert_eq!(state.form().unwrap().error, "Pick where the commit goes");
    let read = [file("a.rs", &["one", "two"])];
    let from = hunk_select::fingerprint(&staging::stamp_source(&stamp), None, &read);
    assert_eq!(
        state.accept(" Add a \n", None, 2),
        Some(Action::CommitHunks {
            dest: CommitDest::Branch("feature-a".to_string()),
            message: "Add a".to_string(),
            hunks: HunkArgs::new(vec!["a.rs:2".to_string()], Some(from)),
        })
    );
}

#[test]
fn a_pick_to_commit_keeps_the_files_selected_and_only_those_at_first() {
    let mut files = vec![
        file("a.rs", &["one", "two"]),
        file("b.rs", &["three"]),
        file("lib/x.rs", &["four"]),
        file("libx.rs", &["five"]),
    ];
    // Read kept, as a staged hunk is.
    files[1].hunks[0].selected = true;

    keep_only(&mut files, &["a.rs".to_string(), "lib/".to_string()]);

    let kept: Vec<Vec<bool>> = (files.iter())
        .map(|file| file.hunks.iter().map(|hunk| hunk.selected).collect())
        .collect();
    assert_eq!(
        kept,
        [vec![true, true], vec![false], vec![true], vec![false]],
        "the files of a directory selected, and nothing of a file not"
    );
}

#[test]
fn hunks_to_commit_are_read_with_those_of_the_files_selected_kept() {
    let repo = TestRepo::new_with_remote();
    repo.write_file("a.txt", "a\n");
    repo.write_file("b.txt", "b\n");
    repo.stage_files(&["a.txt", "b.txt"]);
    repo.commit_staged("Two files");
    repo.write_file("a.txt", "a, changed\n");
    repo.write_file("b.txt", "b, changed\n");
    let mut state = repo.in_dir(State::load).unwrap();
    select(&mut state, "a.txt", &[]);

    assert_eq!(state.prepare(Cmd::CommitHunks), None);
    select(&mut state, "b.txt", &[]);

    assert_eq!(state.reading(), Some("loom commit -p"), "nothing is staged");
    tick_until(&mut state, |state| state.hunk_pick().is_some());
    let pick = state.hunk_pick().unwrap();
    assert_eq!(pick.title, "Commit: keep the hunks to commit");
    let kept: Vec<(&str, bool)> = (pick.files.iter())
        .map(|file| (file.path.as_str(), file.hunks[0].selected))
        .collect();
    assert_eq!(
        kept,
        [("a.txt", true), ("b.txt", false)],
        "as selected when it started"
    );
}

/// The hunks staged were kept, of whatever file, and not the file the menu
/// was opened on.
#[test]
fn hunks_to_fold_are_read_with_those_of_the_files_selected_kept() {
    let repo = TestRepo::new_with_remote();
    repo.write_file("a.txt", "a\n");
    repo.write_file("b.txt", "b\n");
    repo.stage_files(&["a.txt", "b.txt"]);
    repo.commit_staged("Two files");
    repo.write_file("a.txt", "a, changed\n");
    repo.write_file("b.txt", "b, changed\n");
    repo.stage_files(&["b.txt"]);
    let mut state = repo.in_dir(State::load).unwrap();
    select(&mut state, "a.txt", &[]);

    assert_eq!(state.prepare(Cmd::FoldHunksInto), None);

    assert_eq!(state.reading(), Some("loom fold -p zz"));
    tick_until(&mut state, |state| state.hunk_pick().is_some());
    let pick = state.hunk_pick().unwrap();
    assert_eq!(pick.title, "Fold: keep the hunks to fold");
    let kept: Vec<(&str, bool)> = (pick.files.iter())
        .map(|file| (file.path.as_str(), file.hunks[0].selected))
        .collect();
    assert_eq!(kept, [("a.txt", true), ("b.txt", false)]);
}

#[test]
fn hunks_to_commit_from_the_pane_are_all_kept_with_no_local_file_selected() {
    let repo = TestRepo::new_with_remote();
    repo.write_file("a.txt", "a\n");
    repo.stage_files(&["a.txt"]);
    repo.commit_staged("One file");
    repo.write_file("a.txt", "a, changed\n");
    repo.write_file("b.txt", "new\n");
    let mut state = repo.in_dir(State::load).unwrap();
    select(&mut state, "One file", &[]);

    assert_eq!(state.prepare(Cmd::CommitHunks), None);
    assert_eq!(state.reading(), None, "the selection's takes no commit");
    assert_eq!(state.prepare_pane(Cmd::CommitHunks), None);

    tick_until(&mut state, |state| state.hunk_pick().is_some());
    let pick = state.hunk_pick().unwrap();
    let kept: Vec<(&str, bool)> = (pick.files.iter())
        .map(|file| (file.path.as_str(), file.hunks[0].selected))
        .collect();
    assert_eq!(kept, [("a.txt", true), ("b.txt", true)]);
}

#[test]
fn a_pick_to_commit_keeps_everything_for_the_header() {
    let mut state = state();

    assert_eq!(state.keep_selected(), Keep::All, "nothing selected");
    select(&mut state, "Loose", &[]);
    assert_eq!(state.keep_selected(), Keep::All, "no local change selected");
    select(&mut state, "local changes", &[]);
    assert_eq!(state.keep_selected(), Keep::All);
    select(&mut state, "b.rs", &["new.rs"]);
    let paths = vec!["b.rs".to_string(), "new.rs".to_string()];
    assert_eq!(state.keep_selected(), Keep::Paths(paths));
}

/// The header kept the files the window had read, so one changed since
/// was shown left out.
#[test]
fn a_pick_to_commit_from_the_header_keeps_a_file_changed_since_the_load() {
    let repo = TestRepo::new_with_remote();
    repo.write_file("a.txt", "a\n");
    repo.write_file("b.txt", "b\n");
    repo.stage_files(&["a.txt", "b.txt"]);
    repo.commit_staged("Two files");
    repo.write_file("a.txt", "a, changed\n");
    let mut state = repo.in_dir(State::load).unwrap();
    repo.write_file("b.txt", "b, changed\n");
    assert_eq!(state.local_files().count(), 1);
    select(&mut state, "local changes", &[]);

    assert_eq!(state.prepare(Cmd::CommitHunks), None);
    tick_until(&mut state, |state| state.hunk_pick().is_some());

    let pick = state.hunk_pick().unwrap();
    let kept: Vec<(&str, bool)> = (pick.files.iter())
        .map(|file| (file.path.as_str(), file.hunks[0].selected))
        .collect();
    assert_eq!(kept, [("a.txt", true), ("b.txt", true)]);
}

#[test]
fn the_dialog_of_a_commit_of_hunks_cancelled_ends_it_as_its_picker_would() {
    let mut state = state();
    state.worker.log.push(LogEntry {
        command: "loom commit -p".to_string(),
        lines: Vec::new(),
    });
    open(
        &mut state,
        vec![file("a.rs", &["one"])],
        vec![None],
        PickFor::CommitHunks,
    );
    state.hunk_toggled(0);
    assert_eq!(state.confirm_pick(), None, "its message is asked");

    state.form_cancelled();

    assert_eq!(
        state.status(),
        (Level::Plain, "commit cancelled".to_string())
    );
    let lines = &state.log().last().unwrap().lines;
    assert_eq!(lines, &[(Level::Warn, "Cancelled".to_string())]);
}

#[test]
fn a_pick_cancelled_runs_nothing() {
    let (mut state, _) = picking(vec![file("a.rs", &["one", "two"])]);

    state.hunks_cancelled();

    assert!(state.hunk_pick().is_none());
    assert!(state.form().is_none());
    assert_eq!(
        state.status(),
        (Level::Plain, "split cancelled".to_string())
    );
}

#[test]
fn the_hunks_of_a_commit_are_read_before_the_picker_opens() {
    let repo = TestRepo::new_with_remote();
    repo.write_file("a.txt", "a\n");
    repo.write_file("b.txt", "b\n");
    repo.stage_files(&["a.txt", "b.txt"]);
    repo.commit_staged("Two files");
    // Through git, as the commit above: `TestRepo::commit` would write the
    // index libgit2 read before it, which has neither file.
    repo.write_file("c.txt", "c\n");
    repo.stage_files(&["c.txt"]);
    repo.commit_staged("One file");
    let mut state = repo.in_dir(State::load).unwrap();

    select(&mut state, "Two files", &[]);
    assert_eq!(state.prepare(Cmd::SplitHunks), None);
    let sid = state.rows[row(&state, "Two files")].sid.clone();
    let reading = format!("loom split -p {sid}");
    assert_eq!(state.reading(), Some(reading.as_str()));
    assert!(state.busy());
    tick_until(&mut state, |state| state.hunk_pick().is_some());
    let paths: Vec<&str> = (state.hunk_pick().unwrap().files.iter())
        .map(|file| file.path.as_str())
        .collect();
    assert_eq!(paths, ["a.txt", "b.txt"]);
    assert!(!state.busy());

    state.hunks_cancelled();
    select(&mut state, "One file", &[]);
    state.prepare(Cmd::SplitHunks);
    tick_until(&mut state, |state| !state.busy());
    assert!(state.hunk_pick().is_none());
    assert_eq!(
        state.status(),
        (
            Level::Warn,
            "split: one hunk only, nothing to split".to_string()
        )
    );
}

#[test]
fn a_cancel_while_the_hunks_are_read_leaves_the_read_to_end() {
    let repo = TestRepo::new_with_remote();
    repo.write_file("a.txt", "a\n");
    repo.write_file("b.txt", "b\n");
    repo.stage_files(&["a.txt", "b.txt"]);
    repo.commit_staged("Two files");
    let mut state = repo.in_dir(State::load).unwrap();
    select(&mut state, "Two files", &[]);
    assert_eq!(state.prepare(Cmd::SplitHunks), None);

    state.hunks_cancelled();

    assert!(state.reading().is_some());
    assert!(state.busy());
    tick_until(&mut state, |state| state.hunk_pick().is_some());
}

#[test]
fn a_close_refused_while_the_hunks_are_read_is_not_said_once_they_are() {
    let repo = TestRepo::new_with_remote();
    repo.write_file("a.txt", "a\n");
    repo.write_file("b.txt", "b\n");
    repo.stage_files(&["a.txt", "b.txt"]);
    repo.commit_staged("Two files");
    let mut state = repo.in_dir(State::load).unwrap();
    select(&mut state, "Two files", &[]);
    state.prepare(Cmd::SplitHunks);

    assert!(!state.may_close());
    tick_until(&mut state, |state| state.hunk_pick().is_some());

    assert_eq!(state.status(), (Level::Plain, String::new()));
}

#[test]
fn what_a_read_sent_last_is_logged_before_how_it_ended() {
    let mut state = state();
    let command = "loom split -p a1".to_string();
    let job = state
        .worker
        .read(command.clone(), &state.snapshot.git_dir, || {
            crate::core::ui::message(Level::Warn, "Skipped `c.txt`");
            Ok((Vec::new(), Vec::new()))
        });
    while !job.is_finished() {
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    state.pick = Some(Pick::Reading {
        job,
        purpose: PickFor::Split {
            commit: git2::Oid::ZERO_SHA1,
        },
        command,
        keep: Keep::AsRead,
    });

    assert!(state.advance_pick());

    assert_eq!(
        state.log().last().unwrap().lines,
        [
            (Level::Warn, "Skipped `c.txt`".to_string()),
            (Level::Warn, "No changes to pick".to_string()),
        ]
    );
}

#[test]
fn why_a_confirm_was_refused_goes_once_the_pick_changes() {
    let (mut state, _) = picking(vec![file("a.rs", &["one", "two"])]);
    state.confirm_pick();
    assert_eq!(
        state.hunk_pick().unwrap().error,
        "Nothing kept for the first commit"
    );

    state.hunk_toggled(0);

    assert_eq!(state.hunk_pick().unwrap().error, "");
}

#[test]
fn the_message_of_a_split_cancelled_ends_it_as_its_picker_would() {
    let (mut state, _) = picking(vec![file("a.rs", &["one", "two"])]);
    state.worker.log.push(LogEntry {
        command: "loom split -p a".to_string(),
        lines: Vec::new(),
    });
    state.hunk_toggled(0);
    assert_eq!(state.confirm_pick(), None, "its message is asked");

    state.form_cancelled();

    assert_eq!(
        state.status(),
        (Level::Plain, "split cancelled".to_string())
    );
    let lines = &state.log().last().unwrap().lines;
    assert_eq!(lines, &[(Level::Warn, "Cancelled".to_string())]);
}

/// The picker open on `files`, read with `stamp`, to fold out of the row
/// reading `text`, and the argument the fold names it by.
fn folding(text: &str, files: Vec<FileEntry>, stamp: Stamp) -> (State, String) {
    let mut state = state();
    select(&mut state, text, &[]);
    let purpose = {
        let rows = state.selection();
        PickFor::fold(&state.rows, &state.snapshot.workdir, &rows, "zz").unwrap()
    };
    let PickFor::Fold { sources, .. } = &purpose else {
        unreachable!()
    };
    let source = sources[0].clone();
    open(&mut state, files, stamp, purpose);
    (state, source)
}

#[test]
fn the_hunks_kept_to_fold_go_into_the_commit_clicked_next() {
    let files = vec![file("a.rs", &["one", "two"]), file("b.rs", &["three"])];
    let (mut state, _) = folding("local changes", files, vec![None, None]);

    assert_eq!(state.confirm_pick(), None);
    let pick = state.hunk_pick().expect("still open");
    assert_eq!(pick.error, "Nothing kept to fold");
    state.hunk_toggled(1);
    assert_eq!(state.confirm_pick(), None);

    assert!(state.hunk_pick().is_none());
    assert_eq!(
        state.status(),
        (
            Level::Plain,
            "Fold 1 hunk into… — click where it goes, Esc to cancel".to_string()
        )
    );
    let role = |state: &State, text: &str| state.drag_role(&state.rows[row(state, text)]);
    assert_eq!(
        role(&state, "a.rs"),
        Role::Source,
        "where the hunk kept comes from"
    );
    assert_eq!(role(&state, "b.rs"), Role::None);
    state.dragged_over(on(&state, "Loose"));
    let mut picked = vec![file("a.rs", &["one", "two"]), file("b.rs", &["three"])];
    picked[0].hunks[1].selected = true;
    assert_eq!(
        state.click(),
        Some(Action::FoldHunks {
            sources: vec!["zz".to_string()],
            picked,
            stamp: vec![None, None],
            target: oid(0x01).to_string(),
        })
    );
}

/// `fold -p` numbers a commit's hunks against where they land, so the
/// fingerprint is made once the click says where.
#[test]
fn the_hunks_of_a_commit_go_into_a_card_or_back_to_the_local_changes() {
    let read = [file("a.rs", &["one", "two"])];
    let fold = |onto: &str| {
        let (mut state, source) = folding("On a", vec![file("a.rs", &["one", "two"])], Vec::new());
        state.hunk_toggled(1);
        assert_eq!(state.confirm_pick(), None);
        let hit: Option<Hit> = on(&state, onto);
        state.dragged_over(hit);
        (state.click(), source)
    };
    let hunks = |into: Option<&str>, source: &str| {
        let from = hunk_select::fingerprint(source, into, &read);
        Some(HunkArgs::new(vec!["a.rs:2".to_string()], Some(from)))
    };

    let (action, source) = fold("Loose");
    let target = oid(0x01).to_string();
    assert_eq!(
        action,
        Some(Action::Fold {
            sources: vec![source.clone()],
            target: target.clone(),
            hunks: hunks(Some(&target), &source),
        })
    );
    let (action, source) = fold("local changes");
    assert_eq!(
        action,
        Some(Action::Fold {
            sources: vec![source.clone()],
            target: "zz".to_string(),
            hunks: hunks(None, &source),
        }),
        "uncommitted: no commit to number them against"
    );
}

#[test]
fn a_fold_of_hunks_ended_before_its_click_ends_as_its_picker_would() {
    let files = vec![file("a.rs", &["one", "two"])];
    let (mut state, _) = folding("local changes", files, vec![None]);
    state.worker.log.push(LogEntry {
        command: "loom fold -p zz".to_string(),
        lines: Vec::new(),
    });
    state.hunk_toggled(0);
    assert_eq!(state.confirm_pick(), None);

    state.drag_cancelled();

    assert!(state.drag().is_none());
    assert_eq!(state.status(), (Level::Plain, "fold cancelled".to_string()));
    let lines = &state.log().last().unwrap().lines;
    assert_eq!(lines, &[(Level::Warn, "Cancelled".to_string())]);
}

#[test]
fn a_toggle_of_the_layout_works_under_the_picker() {
    let (mut state, _) = picking(vec![file("a.rs", &["one"])]);

    assert!(state.toggle_layout());

    assert_eq!(state.layout(), crate::core::layout::PaneLayout::Stacked);
    assert!(state.hunk_pick().is_some(), "the pick stays open");
}
