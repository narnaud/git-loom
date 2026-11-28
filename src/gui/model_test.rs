use super::*;
use crate::core::repo::{FileChange, RepoInfo};
use crate::core::test_helpers::{base_info, branch};
use crate::core::ui::Level;
use crate::gui::state::tests::{info, on, row, select, state, state_in, state_of};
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
fn a_local_change_reads_its_status_letters_or_its_mark_then_its_path() {
    let mut info = info();
    info.working_changes.push(FileChange {
        path: "docs/clash.md".to_string(),
        index: '!',
        worktree: '!',
    });
    let mut state = state_in(info, "docs");
    select(&mut state, "b.rs", &[]);

    let changes = changes(&state);

    let reading = changes.iter().map(|change| {
        let letters = format!("{}{}", change.staged, change.unstaged);
        (change.kind, letters, change.path.as_str(), change.selected)
    });
    assert_eq!(
        reading.collect::<Vec<_>>(),
        [
            (ChangeKind::Conflicted, String::new(), "clash.md", false),
            (ChangeKind::Tracked, "M ".to_string(), "../a.rs", false),
            (ChangeKind::Tracked, " M".to_string(), "../b.rs", true),
            (ChangeKind::Untracked, String::new(), "../new.rs", false),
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
    state.dragged_over(on(&state, "local changes"));

    assert_eq!(piece(&state, "Loose").role, DragRole::Source);
    let on_a = piece(&state, "On a");
    assert_eq!((on_a.role, on_a.landing.as_str()), (DragRole::Target, ""));
    let header = local_changes(&state);
    assert_eq!(
        (header.role, header.landing.as_str()),
        (DragRole::Target, "UNCOMMIT")
    );
    assert_eq!(
        carried(&state),
        format!("{}  Loose  →  UNCOMMIT", state.rows()[loose].sid)
    );

    state.dragged_over(on(&state, "On a"));
    let on_a = piece(&state, "On a");
    assert_eq!((on_a.landing.as_str(), on_a.zone), ("AMEND", ui::Zone::On));
    assert_eq!(local_changes(&state).landing, "");

    state.dragged_over(None);
    assert_eq!(piece(&state, "On a").landing, "");
    assert_eq!(
        carried(&state),
        format!("{}  Loose", state.rows()[loose].sid)
    );
}

/// The window draws that line in the room the piece saying it has over or
/// under it: the room between two cards is the lower one's.
#[test]
fn a_commit_going_beside_a_card_is_said_over_it_or_under_the_last_of_its_branch() {
    let mut state = state();
    let loose = row(&state, "Loose");
    state.row_pressed(loose, false, false);
    assert!(state.drag_started(loose));
    let beside = |state: &mut State, text: &str, zone: Zone| {
        let row = row(state, text);
        let inside = true;
        state.dragged_over(Some(Hit { row, zone, inside }));
        let pieces = pieces(state).into_iter();
        let said = pieces.filter(|(piece, _)| !piece.landing.is_empty());
        let said = said.map(|(piece, _)| (piece.text.to_string(), piece.zone));
        said.collect::<Vec<_>>()
    };
    let (over, under) = (ui::Zone::Over, ui::Zone::Under);

    assert_eq!(
        beside(&mut state, "First on b", Zone::Over),
        [("First on b".to_string(), over)]
    );
    assert_eq!(
        beside(&mut state, "Second on b", Zone::Under),
        [("First on b".to_string(), over)],
        "one place, said one way"
    );
    assert_eq!(
        beside(&mut state, "First on b", Zone::Under),
        [("First on b".to_string(), under)]
    );
}

#[test]
fn what_the_window_finds_under_a_drag_is_a_piece_or_nothing() {
    let found = hit(3, ui::Zone::Under, false);
    let wanted = Hit {
        row: 3,
        zone: Zone::Under,
        inside: false,
    };
    assert_eq!(found, Some(wanted));
    assert_eq!(hit(-1, ui::Zone::On, false), None);
}

/// The piece standing for the row reading `text`.
fn piece(state: &State, text: &str) -> Piece {
    let index = row(state, text) as i32;
    let mut pieces = pieces(state).into_iter();
    let found = pieces.find(|(piece, _)| piece.row == index);
    found.unwrap_or_else(|| panic!("no piece reads {text}")).0
}

fn find<'a>(pieces: &'a [(Piece, Vec<Chip>)], reading: &str) -> &'a Piece {
    let found = pieces
        .iter()
        .find(|(p, _)| p.title == reading || p.text == reading);
    &found
        .unwrap_or_else(|| panic!("no piece reads {reading}"))
        .0
}

fn find_chip<'a>(pieces: &'a [(Piece, Vec<Chip>)], path: &str) -> &'a Chip {
    let mut chips = pieces.iter().flat_map(|(_, files)| files);
    let found = chips.find(|chip| chip.text == path);
    found.unwrap_or_else(|| panic!("no file reads {path}"))
}

#[test]
fn a_card_reads_the_short_id_the_subject_and_the_file_count_of_its_commit() {
    let state = state();
    let pieces = pieces(&state);

    let card = find(&pieces, "Second on b");

    assert_eq!(card.kind, Kind::Card);
    let sid = state.rows().iter().find_map(|row| match &row.kind {
        RowKind::Commit { message, .. } if message == "Second on b" => Some(row.sid.clone()),
        _ => None,
    });
    assert_eq!(Some(card.sid.to_string()), sid);
    assert!(!card.sid.is_empty());
    assert_eq!(card.hint, "2 files");
    assert_eq!(find(&pieces, "First on b").hint, "1 file");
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

#[test]
fn an_open_card_lists_the_files_of_its_commit() {
    let mut state = state();
    let closed = pieces(&state);
    assert!(closed.iter().all(|(_, files)| files.is_empty()));

    state.row_toggled(row(&state, "Second on b"));
    let pieces = pieces(&state);

    let open = pieces.iter().find(|(piece, _)| piece.text == "Second on b");
    let (card, files) = open.unwrap();
    assert!(card.expanded);
    let paths: Vec<&str> = files.iter().map(|chip| chip.text.as_str()).collect();
    assert_eq!(paths, ["x.rs", "y.rs"]);
}

#[test]
fn a_chip_reads_the_status_and_the_path_of_a_file_of_its_commit() {
    let mut state = state();
    state.row_toggled(row(&state, "Second on b"));
    select(&mut state, "y.rs", &[]);
    let pieces = pieces(&state);

    let chip = find_chip(&pieces, "y.rs");

    assert_eq!((chip.status.as_str(), chip.selected), ("M", true));
    assert_eq!(chip.row, row(&state, "y.rs") as i32);
    assert!(!find_chip(&pieces, "x.rs").selected);
}

/// As `loom status` writes paths from where it runs (Spec 001).
#[test]
fn a_chip_reads_its_path_from_the_directory_the_window_started_in() {
    let mut state = state_in(info(), "docs");
    state.row_toggled(row(&state, "On a"));

    let pieces = pieces(&state);

    assert_eq!(find_chip(&pieces, "../z.rs").status, "M");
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
fn a_piece_says_how_the_board_has_it_stand_among_the_others() {
    let state = state();

    let pieces = pieces(&state);

    assert_eq!(pieces.len(), state.board().pieces.len(), "in its order");
    let (end, inside) = (ui::Edge::End, ui::Edge::Inside);
    let loose = find(&pieces, "Loose");
    assert_eq!((loose.color, loose.above, loose.below), (-1, -1, false));
    assert_eq!((loose.top, loose.bottom), (end, end));
    let tag = find(&pieces, "feature-b");
    assert_eq!((tag.color, tag.above, tag.below), (0, -1, true));
    assert_eq!((tag.top, tag.bottom, tag.woven), (end, inside, true));
    let last = find(&pieces, "First on b");
    assert_eq!((last.color, last.above, last.below), (0, 0, false));
    assert_eq!((last.top, last.bottom, last.woven), (inside, end, false));
    assert_eq!(find(&pieces, "feature-a").color, 1);
}

#[test]
fn the_pieces_of_a_board_of_as_many_keep_their_model_and_those_of_their_files() {
    let mut state = state();
    state.row_toggled(row(&state, "Second on b"));
    let mut installed = None;
    update_pieces(&model_of(Vec::new()), pieces(&state), |new| {
        installed = Some(new)
    });
    let model = installed.expect("a model for another count of pieces");
    let card = |model: &ModelRc<Piece>| {
        let mut pieces = model.iter();
        pieces.find(|piece| piece.text == "Second on b").unwrap()
    };
    let files = card(&model).files;
    assert_eq!(files.row_count(), 2);

    select(&mut state, "y.rs", &[]);
    update_pieces(&model, pieces(&state), |_| panic!("as many pieces"));

    assert!(card(&model).files == files, "the model the window drew");
    let selected: Vec<bool> = files.iter().map(|chip| chip.selected).collect();
    assert_eq!(selected, [false, true]);

    select(&mut state, "Second on b", &[]);
    update_pieces(&model, pieces(&state), |_| panic!("as many pieces"));

    assert!(card(&model).selected);
    assert!(card(&model).files == files);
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
        .filter(|(piece, _)| piece.selected)
        .map(|(piece, _)| piece.title.as_str())
        .collect();
    assert_eq!(selected, ["feature-b", "feature-a"]);
}

#[test]
fn diff_text_becomes_one_row_a_line_each_of_its_kind_with_tabs_as_spaces() {
    let rows = diff_rows(
        "diff --git a/x b/x\nindex 1..2\n@@ -1 +1 @@\n-\told\n+\tnew\n same",
        2,
    );

    let kinds: Vec<TextKind> = rows.iter().map(|row| row.kind).collect();
    assert_eq!(
        kinds,
        [
            TextKind::FileHeader,
            TextKind::Index,
            TextKind::HunkHeader,
            TextKind::Removed,
            TextKind::Added,
            TextKind::Context,
        ]
    );
    assert_eq!(rows[3].text, "-  old");
}

/// The message of a commit is indented as context lines are.
#[test]
fn what_git_show_says_before_the_first_file_is_not_read_as_a_diff() {
    let rows = diff_rows(
        "commit abc\nAuthor: A\n\n    + not an added line\n\ndiff --git a/x b/x\n+added",
        4,
    );

    let kinds: Vec<TextKind> = rows.iter().map(|row| row.kind).collect();
    assert_eq!(
        kinds,
        [
            TextKind::CommitLine,
            TextKind::CommitHeader,
            TextKind::CommitHeader,
            TextKind::CommitHeader,
            TextKind::CommitHeader,
            TextKind::FileHeader,
            TextKind::Added,
        ]
    );
}

#[test]
fn no_diff_is_no_row() {
    assert!(diff_rows("", 4).is_empty());
}

#[test]
fn the_longest_line_counts_its_characters_not_its_bytes() {
    let rows = diff_rows("+short\n+\tlonger, é\n same", 4);

    assert_eq!(columns(&rows), 14);
    assert_eq!(columns(&[]), 0);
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
