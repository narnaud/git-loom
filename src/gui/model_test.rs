use super::*;
use crate::core::repo::{FileChange, RepoInfo};
use crate::core::test_helpers::{base_info, branch};
use crate::core::ui::Level;
use crate::gui::drag::Spot;
use crate::gui::state::tests::{info, row, select, state, state_in, state_of};
use crate::session::snapshot::CommitDest;

#[test]
fn the_local_changes_are_headed_by_how_many_files_there_are() {
    let mut state = state();

    let header = local_changes(&state);

    assert_eq!(header.row, row(&state, "local changes") as i32);
    assert_eq!((header.hint.as_str(), header.selected), ("3 files", false));
    select(&mut state, "local changes", &[]);
    assert!(local_changes(&state).selected);
    let mut one = info();
    one.working_changes.truncate(1);
    assert_eq!(local_changes(&state_of(one)).hint, "1 file");
    let mut none = info();
    none.working_changes.clear();
    assert_eq!(local_changes(&state_of(none)).hint, "no changes");
}

#[test]
fn a_local_change_reads_its_status_then_its_name_and_its_folder() {
    let mut info = info();
    info.working_changes.push(FileChange {
        path: "docs/clash.md".to_string(),
        index: '!',
        worktree: '!',
    });
    let mut state = state_in(info, "docs");
    select(&mut state, "b.rs", &[]);

    let changes = changes(&state);

    let reading = (changes.iter()).map(|change| {
        (
            change.status,
            change.name.as_str(),
            change.dir.as_str(),
            change.selected,
        )
    });
    assert_eq!(
        reading.collect::<Vec<_>>(),
        [
            (FileStatus::Conflicted, "clash.md", "", false),
            (FileStatus::Modified, "a.rs", "..", false),
            (FileStatus::Modified, "b.rs", "..", true),
            (FileStatus::Untracked, "new.rs", "..", false),
        ]
    );
    assert_eq!(changes[2].row, row(&state, "b.rs") as i32);
    // The window scrolls the pane by that position.
    assert_eq!(state.cursor_change(), Some(2));
}

#[test]
fn a_drag_marks_what_it_carries_where_it_can_land_and_where_it_would() {
    let mut state = state();
    let loose = row(&state, "Loose");
    state.row_pressed(loose, false, false);
    assert!(state.drag_started(loose));
    state.dragged_over(Spot::LocalChanges);

    let piece = |state: &State, text: &str| {
        let index = row(state, text) as i32;
        pieces(state)
            .into_iter()
            .find(|piece| piece.row == index)
            .unwrap()
    };
    assert_eq!(piece(&state, "Loose").role, DragRole::Source);
    let on_a = piece(&state, "On a");
    assert_eq!((on_a.role, on_a.landing.as_str()), (DragRole::Target, ""));
    let header = local_changes(&state);
    assert_eq!(
        (header.role, header.landing.as_str()),
        (DragRole::Target, "UNCOMMIT")
    );
    assert_eq!(carried(&state), "Loose  →  UNCOMMIT",);

    state.dragged_over(Spot::Board {
        x: on_a.x + 1.0,
        y: on_a.y + 1.0,
    });
    let line = beside(&state);
    assert_eq!((line.shown, line.label.as_str()), (true, "MOVE HERE"));
    assert!(line.y < on_a.y, "in the gap over the card");
    assert_eq!(piece(&state, "On a").landing, "", "not onto it");
    assert_eq!(local_changes(&state).landing, "");

    state.dragged_over(Spot::Elsewhere);
    assert!(!beside(&state).shown);
    assert_eq!(carried(&state), "Loose",);
}

fn find<'a>(pieces: &'a [Piece], reading: &str) -> &'a Piece {
    let found = pieces
        .iter()
        .find(|p| p.title == reading || p.text == reading);
    found.unwrap_or_else(|| panic!("no piece reads {reading}"))
}

#[test]
fn a_card_reads_the_subject_of_its_commit_and_nothing_else() {
    let state = state();
    let pieces = pieces(&state);

    let card = find(&pieces, "Second on b");

    assert_eq!(card.kind, Kind::Card);
    assert_eq!(
        (card.lead.as_str(), card.sid.as_str(), card.hint.as_str()),
        ("", "", ""),
        "neither a short ID nor a count of files"
    );
}

#[test]
fn a_card_sets_the_prefix_of_a_conventional_subject_apart() {
    let mut info = info();
    info.commits[0].message = "feat(stats): report the longest word".to_string();
    let pieces = pieces(&state_of(info));

    let card = find(&pieces, "report the longest word");

    assert_eq!(
        (card.kind, card.lead.as_str()),
        (Kind::Card, "feat(stats):")
    );
}

#[test]
fn a_subject_has_a_prefix_as_conventional_commits_do_or_none() {
    assert_eq!(
        conventional("fix: split on tabs"),
        ("fix:", "split on tabs")
    );
    assert_eq!(
        conventional("feat(gui)!: drop it"),
        ("feat(gui)!:", "drop it")
    );
    assert_eq!(
        conventional("refactor!: move it"),
        ("refactor!:", "move it")
    );
    for plain in [
        "Report the longest word",
        "Merge branch 'a': conflicts",
        "fix(a b): a scope with a space",
        "fix(: an open scope",
        "see: ",
        ": nothing before it",
        "fix:no space after it",
    ] {
        assert_eq!(conventional(plain), ("", plain), "{plain}");
    }
}

#[test]
fn a_tag_reads_the_name_of_its_branch_and_how_it_stands_against_its_remote() {
    let pieces = pieces(&state());

    let pushed = find(&pieces, "feature-a");
    let unpushed = find(&pieces, "feature-b");

    assert_eq!((pushed.kind, pushed.remote), (Kind::Tag, Remote::Synced));
    assert_eq!(pushed.standing, "pushed");
    assert_eq!(unpushed.remote, Remote::None);
    assert_eq!(unpushed.standing, "", "never pushed");
}

#[test]
fn a_tag_tells_a_branch_ahead_of_its_remote_from_one_whose_remote_is_gone() {
    let mut info: RepoInfo = base_info();
    info.branches = vec![
        branch("ahead", 0xAA, Some(RemoteStatus::Different)),
        branch("orphan", 0xAA, Some(RemoteStatus::Gone)),
    ];
    let mut state = state_of(info);
    let standing = |state: &State, name: &str| {
        let pieces = pieces(state);
        let tag = find(&pieces, name);
        (tag.remote, tag.standing.to_string())
    };

    let apart = (Remote::Different, "to push".to_string());
    assert_eq!(standing(&state, "ahead"), apart, "not counted");
    let gone = (Remote::Gone, "remote gone".to_string());
    assert_eq!(standing(&state, "orphan"), gone);

    state.unpushed.insert("ahead".to_string(), 2);
    let ahead = (Remote::Different, "2 to push".to_string());
    assert_eq!(standing(&state, "ahead"), ahead);
    state.unpushed.insert("ahead".to_string(), 0);
    let behind = (Remote::Behind, "behind its remote".to_string());
    assert_eq!(standing(&state, "ahead"), behind, "nothing of its own");
}

#[test]
fn a_tag_says_how_many_commits_its_branch_owns_and_whether_they_show() {
    let mut state = state();
    state.row_toggled(row(&state, "feature-a"));
    let pieces = pieces(&state);

    let open = find(&pieces, "feature-b");
    let closed = find(&pieces, "feature-a");

    assert_eq!(open.hint, "2 commits");
    assert!(open.expandable && open.expanded);
    assert_eq!(closed.hint, "1 commit");
    assert!(closed.expandable && !closed.expanded);
}

#[test]
fn the_tag_of_a_branch_owning_no_commit_says_so_and_does_not_open() {
    let mut stale: RepoInfo = base_info();
    stale.branches = vec![branch("stale", 0xAA, None)];
    let pieces = pieces(&state_of(stale));

    let tag = find(&pieces, "stale");

    assert_eq!(tag.hint, "no commits");
    assert!(!tag.expandable);
}

/// The window draws a card's own line `line` high, whatever the card holds
/// under it.
#[test]
fn an_open_card_keeps_the_line_it_had_closed() {
    let mut state = state();
    let closed = find(&pieces(&state), "Second on b").clone();
    assert!(closed.expandable && !closed.expanded);
    assert_eq!(closed.line, closed.h);

    state.row_toggled(row(&state, "Second on b"));
    let pieces = pieces(&state);
    let open = find(&pieces, "Second on b");

    assert!(open.expanded);
    assert_eq!(open.line, closed.line);
    assert!(open.h > open.line);
}

#[test]
fn a_chip_reads_the_status_and_the_name_of_a_file_of_its_commit() {
    let mut state = state();
    state.row_toggled(row(&state, "Second on b"));
    let pieces = pieces(&state);

    let chip = find(&pieces, "y.rs");

    assert_eq!((chip.kind, chip.status), (Kind::Chip, FileStatus::Modified));
    assert!(!chip.expandable);
    assert_eq!(chip.line, chip.h);
}

/// As `loom status` writes paths from where it runs (Spec 001).
#[test]
fn a_chip_reads_its_folder_from_the_directory_the_window_started_in() {
    let mut state = state_in(info(), "docs");
    state.row_toggled(row(&state, "On a"));

    let pieces = pieces(&state);

    let chip = find(&pieces, "z.rs");
    assert_eq!((chip.kind, chip.dir.as_str()), (Kind::Chip, ".."));
}

#[test]
fn a_piece_names_the_row_it_stands_for_and_the_tip_none() {
    let state = state();
    let pieces = pieces(&state);

    let card = find(&pieces, "On a");

    assert_eq!(card.row, row(&state, "On a") as i32);
    assert_eq!(find(&pieces, "integration").row, -1);
}

#[test]
fn the_tip_reads_the_integration_branch() {
    let pieces = pieces(&state());

    let tip = find(&pieces, "integration");

    assert_eq!(tip.kind, Kind::Tip);
}

#[test]
fn the_base_reads_the_upstream_and_the_commit_the_line_stands_on() {
    let pieces = pieces(&state());

    let base = find(&pieces, "origin/main");

    assert_eq!(base.kind, Kind::Base);
    assert_eq!(
        (base.sid.as_str(), base.text.as_str()),
        ("aaa0000", "Initial commit")
    );
}

#[test]
fn a_piece_is_where_the_board_placed_it() {
    let state = state();

    let pieces = pieces(&state);

    let placed = &state.board().pieces;
    assert_eq!(pieces.len(), placed.len());
    for (piece, placed) in pieces.iter().zip(placed) {
        let rect = placed.rect;
        assert_eq!(
            (piece.x, piece.y, piece.w, piece.h),
            (rect.x, rect.y, rect.w, rect.h)
        );
    }
}

#[test]
fn a_line_carries_its_strand_its_color_and_where_it_is_in_its_stack() {
    let state = state_of(info());

    let lines = lines(state.board());

    let trunk = &lines[0];
    assert_eq!((trunk.strand, trunk.color), (Strand::Thread, -1));
    let frames: Vec<&BoardLine> = lines.iter().filter(|l| l.strand == Strand::Frame).collect();
    assert_eq!(frames.len(), 2);
    assert_eq!((frames[0].color, frames[1].color), (0, 1));
    assert!(
        frames.iter().all(|f| f.first && f.last),
        "neither is stacked"
    );
    let rings = lines.iter().filter(|l| l.strand == Strand::Ring).count();
    assert_eq!(rings, 3, "the tip and the two branch names");
}

#[test]
fn a_model_of_as_many_rows_is_updated_in_place() {
    let model: ModelRc<i32> = Rc::new(VecModel::from(vec![1, 2, 3])).into();
    let mut replaced = false;

    update_model(&model, vec![1, 5, 3], |_| replaced = true);

    assert!(!replaced);
    assert_eq!(model.iter().collect::<Vec<_>>(), [1, 5, 3]);
}

#[test]
fn a_model_of_another_length_is_replaced() {
    let model: ModelRc<i32> = Rc::new(VecModel::from(vec![1, 2, 3])).into();
    let mut installed = None;

    update_model(&model, vec![7, 8], |new| installed = Some(new));

    let installed = installed.expect("a new model");
    assert_eq!(installed.iter().collect::<Vec<_>>(), [7, 8]);
    assert_eq!(
        model.iter().collect::<Vec<_>>(),
        [1, 2, 3],
        "left as it was"
    );
}

#[test]
fn a_piece_says_whether_its_row_is_selected() {
    let mut state = state();
    select(&mut state, "feature-a", &["feature-b"]);

    let pieces = pieces(&state);

    let selected: Vec<&str> = pieces
        .iter()
        .filter(|piece| piece.selected)
        .map(|piece| piece.title.as_str())
        .collect();
    assert_eq!(selected, ["feature-b", "feature-a"]);
}

/// A diff of two files: one modified, with a hunk git names and a tab in a
/// line, one renamed with nothing else.
const TWO_FILES: &str = "\
commit abc
Author: A

    Subject

diff --git a/src/a.rs b/src/a.rs
--- a/src/a.rs
+++ b/src/a.rs
@@ -98,3 +98,4 @@ fn far() {
 \tsame
-\told
+\tnew
+\tmore, é
 end
diff --git a/src/b.rs b/src/c.rs
similarity index 100%
rename from src/b.rs
rename to src/c.rs
";

fn viewed(closed: &[&str], cwd_prefix: &str) -> Vec<DiffRow> {
    let closed = closed.iter().map(|path| path.to_string()).collect();
    diff_rows(
        &crate::gui::diff::parse(TWO_FILES),
        "",
        &closed,
        cwd_prefix,
        2,
    )
}

#[test]
fn a_diff_is_a_header_per_file_a_band_per_hunk_and_numbered_lines() {
    let rows = viewed(&[], "");

    let kinds: Vec<DiffKind> = rows.iter().map(|row| row.kind).collect();
    assert_eq!(
        kinds,
        [
            DiffKind::Gap,
            DiffKind::Prose,
            DiffKind::Gap,
            DiffKind::File,
            DiffKind::Band,
            DiffKind::Context,
            DiffKind::Removed,
            DiffKind::Added,
            DiffKind::Added,
            DiffKind::Context,
            DiffKind::Gap,
            DiffKind::File,
        ]
    );
    assert!(rows[1].dim, "who made the commit, and which it is");
    assert_eq!(rows[1].text, "A · abc");
    let file = &rows[3];
    assert_eq!(
        (file.text.as_str(), file.status, file.added, file.removed),
        ("a.rs", FileStatus::Modified, 2, 1)
    );
    assert!(file.open);
    let band = &rows[4];
    assert_eq!(
        (band.old.as_str(), band.text.as_str()),
        ("Lines 98–101", "fn far() {")
    );
    let numbers = |row: &DiffRow| (row.old.to_string(), row.new.to_string());
    assert_eq!(numbers(&rows[5]), ("98".to_string(), "98".to_string()));
    assert_eq!(numbers(&rows[6]), ("99".to_string(), String::new()));
    assert_eq!(numbers(&rows[7]), (String::new(), "99".to_string()));
    assert_eq!(rows[7].text, "  new", "its sign apart, a tab as two spaces");
    let renamed = &rows[11];
    assert_eq!(
        (renamed.text.as_str(), renamed.status, renamed.note.as_str()),
        ("c.rs", FileStatus::Renamed, "renamed from src/b.rs")
    );
    assert_eq!(rows.iter().filter(|row| row.file == 1).count(), 1);
}

#[test]
fn what_an_edit_changed_in_a_line_is_marked_by_its_columns() {
    let text = "diff --git a/a.rs b/a.rs\n--- a/a.rs\n+++ b/a.rs\n@@ -1 +1 @@\n-\t\tcount(a)\n+\t\tcount(a, b)\n";
    let diff = crate::gui::diff::parse(text);

    let rows = diff_rows(&diff, "", &HashSet::new(), "", 4);

    let marks: Vec<_> = (rows.iter())
        .filter(|row| matches!(row.kind, DiffKind::Removed | DiffKind::Added))
        .map(|row| (row.mark, row.marked))
        .collect();
    assert_eq!(marks, [(0, 0), (15, 3)], "after two tabs of four columns");
}

#[test]
fn one_icon_says_what_happened_to_a_file_staged_or_not() {
    let status = |letters: &str| {
        let mut letters = letters.chars();
        local_status(letters.next().unwrap(), letters.next().unwrap())
    };

    assert_eq!(status(" M"), FileStatus::Modified);
    assert_eq!(status("M "), FileStatus::Modified, "staged or not");
    assert_eq!(status("MM"), FileStatus::Modified);
    assert_eq!(status("A "), FileStatus::Added);
    assert_eq!(status("AM"), FileStatus::Added, "new, then edited again");
    assert_eq!(status("D "), FileStatus::Deleted);
    assert_eq!(status(" D"), FileStatus::Deleted);
    assert_eq!(status("AD"), FileStatus::Deleted, "added, then gone");
    assert_eq!(status("R "), FileStatus::Renamed);
    assert_eq!(status("??"), FileStatus::Untracked);
    assert_eq!(status("T "), FileStatus::Modified, "a change of type");
}

#[test]
fn a_commit_is_headed_by_who_made_it_then_the_rest_of_its_message() {
    let text = "commit b2e13ae94516dc05\nAuthor: Demo <demo@example.com>\nDate:   Sun Nov 22 16:37:06 2026 +0100\n\n    Subject\n    \n    Why it is so.\n    \n    Change-Id: I6194\n---\n a.rs | 1 +\n";
    let diff = crate::gui::diff::parse(text);

    let rows = diff_rows(&diff, "pop", &HashSet::new(), "", 4);

    let read: Vec<_> = (rows.iter())
        .map(|row| (row.kind, row.dim, row.text.as_str()))
        .collect();
    assert_eq!(
        read,
        [
            (DiffKind::Gap, false, ""),
            (
                DiffKind::Prose,
                true,
                "Demo · 22 Nov 2026, 16:37 · b2e13ae · pop"
            ),
            (DiffKind::Gap, false, ""),
            (DiffKind::Prose, false, "Why it is so."),
        ],
        "neither the subject, which the title has, nor the diffstat"
    );
}

#[test]
fn a_file_is_named_before_the_folder_it_is_in() {
    assert_eq!(name_first("src/gui/mod.rs"), ("mod.rs", "src/gui"));
    assert_eq!(name_first("README.md"), ("README.md", ""));
    assert_eq!(name_first("../a.rs"), ("a.rs", ".."));
    assert_eq!(name_first("notes/drafts/"), ("drafts/", "notes"));
    assert_eq!(name_first("drafts/"), ("drafts/", ""));

    let rows = viewed(&[], "");
    let folders: Vec<_> = (rows.iter())
        .filter(|row| row.kind == DiffKind::File)
        .map(|row| (row.text.as_str(), row.dir.as_str()))
        .collect();
    assert_eq!(folders, [("a.rs", "src"), ("c.rs", "src")]);
}

#[test]
fn a_local_file_reads_the_lines_its_change_adds_and_removes() {
    let mut state = state();
    state.changed.lines.insert("b.rs".to_string(), (3, 1));

    let changes = changes(&state);

    let counts: Vec<_> = (changes.iter())
        .map(|change| (change.name.as_str(), change.added, change.removed))
        .collect();
    assert!(counts.contains(&("b.rs", 3, 1)), "{counts:?}");
    assert!(counts.contains(&("a.rs", 0, 0)), "not counted: {counts:?}");
}

#[test]
fn a_closed_file_keeps_its_header_and_its_counts() {
    let rows = viewed(&["src/a.rs"], "");

    let files: Vec<&DiffRow> = (rows.iter())
        .filter(|row| row.kind == DiffKind::File)
        .collect();
    assert_eq!((files[0].open, files[0].added), (false, 2));
    assert!(files[1].open);
    let lines = rows.iter().filter(|row| row.kind == DiffKind::Added);
    assert_eq!(lines.count(), 0);
}

#[test]
fn the_paths_of_a_diff_are_relative_to_where_the_window_was_started() {
    let rows = viewed(&[], "src");

    let renamed = rows.last().unwrap();
    assert_eq!(
        (renamed.text.as_str(), renamed.note.as_str()),
        ("c.rs", "renamed from b.rs")
    );
}

#[test]
fn text_that_is_no_diff_is_read_line_by_line() {
    let none = crate::gui::diff::parse("no changes");

    let rows = diff_rows(&none, "", &HashSet::new(), "", 4);

    let read: Vec<_> = (rows.iter())
        .map(|row| (row.kind, row.text.as_str()))
        .collect();
    assert_eq!(read, [(DiffKind::Text, "no changes")]);
    let empty = crate::gui::diff::parse("");
    assert!(diff_rows(&empty, "", &HashSet::new(), "", 4).is_empty());
}

#[test]
fn a_file_with_lines_under_its_header_says_where_it_starts_and_ends() {
    let rows = viewed(&[], "");
    let before: f32 = rows[..3].iter().map(|row| row.h).sum();
    assert_eq!(rows[3].kind, DiffKind::File);

    let heads = diff_heads(&rows);

    let read: Vec<_> = (heads.iter())
        .map(|head| (head.data.text.as_str(), head.top, head.bottom))
        .collect();
    let lines = BAND_H + 5.0 * LINE_H;
    assert_eq!(
        read,
        [("a.rs", before, before + FILE_H + lines)],
        "not the renamed file, a header alone"
    );
    assert!(diff_heads(&viewed(&["src/a.rs"], "")).is_empty(), "closed");
    assert!(diff_heads(&[]).is_empty());
}

fn tall(text: &str) -> DiffRow {
    DiffRow {
        kind: DiffKind::Context,
        h: 100.0,
        text: text.into(),
        ..Default::default()
    }
}

fn placed(page: &[DiffRow]) -> Vec<(&str, f32)> {
    let rows = page.iter();
    rows.map(|row| (row.text.as_str(), row.y.round())).collect()
}

/// A list of rows of several heights says where a row is by their average:
/// the header pinned over it and a scroll to a hunk went astray.
#[test]
fn the_rows_of_a_diff_go_in_pages_of_one_height() {
    let rows = ["a", "b", "c", "d", "e"].map(tall);

    let (h, pages) = diff_pages(&rows);

    assert_eq!(pages.len(), 3, "500 px in pages of 240 at most");
    assert_eq!(placed(&pages[0]), [("a", 0.0), ("b", 100.0)]);
    assert_eq!(
        placed(&pages[1]),
        [("b", -67.0), ("c", 33.0), ("d", 133.0)],
        "a row reaching into two pages is in both"
    );
    assert_eq!(placed(&pages[2]), [("d", -34.0), ("e", 66.0)]);
    // A fraction of a pixel, and the list never settled where its rows were.
    assert_eq!(
        h, 167.0,
        "a whole number of pixels, a page ending past the rows"
    );
}

#[test]
fn a_row_ending_where_a_page_does_is_not_in_the_next() {
    let rows = ["a", "b", "c", "d", "e", "f"].map(tall);

    let (h, pages) = diff_pages(&rows);

    assert_eq!((h, pages.len()), (200.0, 3));
    assert_eq!(placed(&pages[1]), [("c", 0.0), ("d", 100.0)]);
    assert_eq!(
        diff_pages(&rows[..2]).0,
        200.0,
        "one page, as high as its rows"
    );
    assert_eq!(diff_pages(&[]), (0.0, Vec::new()));
}

#[test]
fn pages_are_updated_in_place_while_their_count_and_their_height_hold() {
    let model = pages_of(diff_pages(&[tall("a")]));
    let page = model.row_data(0).unwrap().rows;

    update_pages(&model, diff_pages(&[tall("b")]), |_| panic!("replaced"));
    assert_eq!(page.row_data(0).unwrap().text, "b", "in the model it had");

    let mut replaced = None;
    let taller = diff_pages(&[tall("b"), tall("c")]);
    update_pages(&model, taller, |pages| replaced = Some(pages));
    assert_eq!(replaced.map(|pages| pages.row_count()), Some(1));
}

#[test]
fn the_viewer_is_as_wide_as_the_longest_line_and_the_largest_number_take() {
    let diff = crate::gui::diff::parse(TWO_FILES);
    let rows = diff_rows(&diff, "", &HashSet::new(), "", 4);

    assert_eq!(diff_columns(&rows), 11, "characters, each tab four");
    assert_eq!(diff_digits(&rows), 3, "line 101 is the last numbered");
    assert_eq!(diff_columns(&[]), 0);
    assert_eq!(diff_digits(&[]), 2);
}

#[test]
fn a_message_drops_the_backticks_the_cli_highlights_with() {
    assert_eq!(
        plain("Dropped `a.rs` from `feature`"),
        "Dropped a.rs from feature"
    );
    assert_eq!(plain("an `odd one"), "an `odd one", "one alone is kept");
    assert_eq!(plain(""), "");
}

#[test]
fn the_log_reads_each_command_then_what_it_said() {
    let log = [
        LogEntry {
            command: "loom drop a".to_string(),
            lines: vec![
                (Level::Plain, "git said".to_string()),
                (
                    Level::Success,
                    "Dropped `a`\nIts commits went too".to_string(),
                ),
            ],
        },
        LogEntry {
            command: "loom push b".to_string(),
            lines: vec![
                (Level::Warn, "Nothing new".to_string()),
                (Level::Error, "Push refused".to_string()),
            ],
        },
    ];

    let rows = log_rows(&log);

    let read: Vec<(&str, TextKind)> = rows
        .iter()
        .map(|row| (row.text.as_str(), row.kind))
        .collect();
    assert_eq!(
        read,
        [
            ("$ loom drop a", TextKind::Command),
            ("git said", TextKind::Context),
            ("• Dropped a", TextKind::Success),
            ("  › Its commits went too", TextKind::Index),
            ("", TextKind::Context),
            ("$ loom push b", TextKind::Command),
            ("! Nothing new", TextKind::Warning),
            ("! Push refused", TextKind::Failure),
        ]
    );
    assert_eq!(log_rows(&[])[0].text, "No command has run yet.");
}

#[test]
fn the_keys_step_over_the_lines_and_greyed_entries_of_a_menu() {
    let entry = |id: i32, enabled: bool| MenuEntry {
        id,
        enabled,
        ..Default::default()
    };
    let menu = [
        entry(0, true),
        entry(-1, false),
        entry(1, false),
        entry(2, true),
    ];

    assert_eq!(menu_step(&menu, -1, true), 0);
    assert_eq!(menu_step(&menu, 0, true), 3);
    assert_eq!(menu_step(&menu, 3, true), 3);
    assert_eq!(menu_step(&menu, 3, false), 0);
    assert_eq!(menu_step(&menu, -1, false), 3);
    assert_eq!(menu_step(&[entry(0, false)], -1, true), -1);
}

#[test]
fn a_menu_draws_a_line_between_its_groups() {
    let mut state = state();
    select(&mut state, "local changes", &[]);

    let menu = menu(&state.menu());

    let read: Vec<(&str, bool)> = menu
        .iter()
        .map(|entry| (entry.title.as_str(), entry.id < 0))
        .collect();
    assert_eq!(
        read,
        [
            ("Commit…", false),
            ("Commit hunks…", false),
            ("", true),
            ("Fold into…", false),
            ("Fold hunks into…", false),
            ("Absorb", false),
            ("", true),
            ("Drop all local changes", false)
        ]
    );
}

#[test]
fn a_dialog_reads_its_form_without_backticks_but_for_the_command() {
    let form = Form::notice("loom drop `a`", "Could not drop `a`\nRun `loom trace`");

    let dialog = dialog(&form, "integration");

    assert_eq!(dialog.title, "loom drop `a`");
    assert_eq!(dialog.body, "Could not drop a");
    assert_eq!(dialog.detail, "Run loom trace");
    assert_eq!(
        (dialog.confirm.as_str(), dialog.cancellable),
        ("Close", false)
    );
}

#[test]
fn a_commit_dialog_names_where_a_commit_can_go() {
    let mut form = Form::complete("Commit 1 file".to_string(), Input::Text, "Commit");
    form.dests = vec![
        CommitDest::Integration,
        CommitDest::Branch("feature-b".to_string()),
        CommitDest::Branch("feature-a".to_string()),
    ];

    let dialog = dialog(&form, "integration");

    assert_eq!(dialog.input, DialogInput::Text);
    let destinations: Vec<String> = dialog.destinations.iter().map(|d| d.to_string()).collect();
    assert_eq!(
        destinations,
        ["integration (loose commit)", "feature-b", "feature-a"]
    );
}

fn texts(rows: &[TextRow]) -> Vec<(&str, TextKind)> {
    rows.iter()
        .map(|row| (row.text.as_str(), row.kind))
        .collect()
}

#[test]
fn the_trace_reads_as_loom_trace_prints_it() {
    let rule = "=".repeat(80);
    let content = format!(
        "[10:00:00] loom fold\n{rule}\n  [1ms] git status\n  [2ms] git rebase FAILED\n    [stderr] could not apply\n"
    );

    let rows = trace_rows("repo/.git/loom/logs/1.log", &content);

    assert_eq!(
        texts(&rows),
        [
            ("[10:00:00] loom fold", TextKind::Command),
            (rule.as_str(), TextKind::Index),
            ("  [1ms] git status", TextKind::HunkHeader),
            ("  [2ms] git rebase", TextKind::FailedCommand),
            ("    [stderr] could not apply", TextKind::Failure),
            ("", TextKind::Context),
            ("Log path: repo/.git/loom/logs/1.log", TextKind::Context),
        ]
    );
    assert_eq!(columns(&rows), 80, "the widest, its mark counted");
    let marked = trace_rows("", "  [2ms] git rebase with a long command line FAILED\n");
    assert_eq!(
        columns(&marked) as usize,
        "  [2ms] git rebase with a long command line FAILED".len()
    );
    let listed = trace_rows(
        "",
        "  [git] checkout  [1ms] FAILED\n    [stderr]\n\tsrc/x.rs\n",
    );
    assert_eq!(listed[2].text.as_str(), " ".repeat(8) + "src/x.rs");
}

#[test]
fn the_help_heads_each_section_and_lines_its_inputs_up() {
    let rows = help_rows();

    let titles: Vec<&str> = rows
        .iter()
        .filter(|row| row.kind == TextKind::Command)
        .map(|row| row.text.as_str())
        .collect();
    assert_eq!(
        titles,
        ["Selection", "Commands", "Dialogs", "Hunk picker", "Window"]
    );
    let at = |input: &str, does: &str| {
        let lead = format!("  {input} ");
        let row = rows.iter().find(|row| row.text.starts_with(&lead)).unwrap();
        row.text.find(does).unwrap()
    };
    assert_eq!(
        at("F5", "Read the repository again"),
        at("Click a chevron", "Open or close"),
        "one column"
    );
}

#[test]
fn the_about_says_which_git_loom_it_is() {
    let rows = about_rows();

    let lines: Vec<(&str, TextKind)> = rows
        .iter()
        .map(|row| (row.text.as_str(), row.kind))
        .collect();
    assert_eq!(
        lines,
        [
            (
                concat!("git-loom ", env!("CARGO_PKG_VERSION")),
                TextKind::Command
            ),
            ("MIT License", TextKind::Context),
            ("https://narnaud.github.io/git-loom", TextKind::Link),
        ]
    );
}
