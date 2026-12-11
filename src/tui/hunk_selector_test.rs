use crossterm::event::{Event, KeyEvent, MouseEvent};

use super::*;
use crate::core::diff::{BINARY_ENTRY, DELETED_ENTRY, DiffHunk};
use crate::core::graph::Theme;
use crate::core::hunks::{HunkEntry, HunkOrigin};
use crate::tui::theme::TuiTheme;

fn make_hunk(text: &str) -> DiffHunk {
    DiffHunk {
        text: text.to_string(),
        modified_lines: vec![],
    }
}

fn make_theme() -> TuiTheme {
    TuiTheme::from_graph_theme(&Theme::dark())
}

/// Root-level files (no directory grouping) — keeps existing tests simple.
fn make_files() -> Vec<FileEntry> {
    vec![
        FileEntry {
            path: "main.rs".to_string(),
            hunks: vec![
                HunkEntry {
                    hunk: make_hunk("@@ -1,3 +1,4 @@\n context\n-old\n+new\n"),
                    selected: true,
                    origin: HunkOrigin::Staged,
                },
                HunkEntry {
                    hunk: make_hunk("@@ -10,2 +11,3 @@\n context\n+added\n"),
                    selected: false,
                    origin: HunkOrigin::Unstaged,
                },
            ],
            index_status: 'M',
            worktree_status: 'M',
            binary: false,
        },
        FileEntry {
            path: "lib.rs".to_string(),
            hunks: vec![HunkEntry {
                hunk: make_hunk("@@ -5,2 +5,2 @@\n-old line\n+new line\n"),
                selected: false,
                origin: HunkOrigin::Unstaged,
            }],
            index_status: ' ',
            worktree_status: 'M',
            binary: false,
        },
    ]
}

/// Files in a subdirectory — for tree-specific tests.
fn make_files_in_dir() -> Vec<FileEntry> {
    vec![
        FileEntry {
            path: "src/main.rs".to_string(),
            hunks: vec![HunkEntry {
                hunk: make_hunk("@@ -1,1 +1,1 @@\n-a\n+b\n"),
                selected: true,
                origin: HunkOrigin::Staged,
            }],
            index_status: 'M',
            worktree_status: ' ',
            binary: false,
        },
        FileEntry {
            path: "src/lib.rs".to_string(),
            hunks: vec![HunkEntry {
                hunk: make_hunk("@@ -1,1 +1,1 @@\n-x\n+y\n"),
                selected: false,
                origin: HunkOrigin::Unstaged,
            }],
            index_status: ' ',
            worktree_status: 'M',
            binary: false,
        },
    ]
}

/// Mix of root-level files and files in directories.
fn make_files_mixed() -> Vec<FileEntry> {
    vec![
        FileEntry {
            path: "README.md".to_string(),
            hunks: vec![HunkEntry {
                hunk: make_hunk("@@ -1,1 +1,1 @@\n-a\n+b\n"),
                selected: false,
                origin: HunkOrigin::Unstaged,
            }],
            index_status: ' ',
            worktree_status: 'M',
            binary: false,
        },
        FileEntry {
            path: "src/main.rs".to_string(),
            hunks: vec![HunkEntry {
                hunk: make_hunk("@@ -1,1 +1,1 @@\n-a\n+b\n"),
                selected: true,
                origin: HunkOrigin::Staged,
            }],
            index_status: 'M',
            worktree_status: ' ',
            binary: false,
        },
        FileEntry {
            path: "src/lib.rs".to_string(),
            hunks: vec![HunkEntry {
                hunk: make_hunk("@@ -1,1 +1,1 @@\n-x\n+y\n"),
                selected: false,
                origin: HunkOrigin::Unstaged,
            }],
            index_status: ' ',
            worktree_status: 'M',
            binary: false,
        },
    ]
}

#[test]
fn new_initializes_correctly() {
    let files = make_files();
    let app = HunkSelectorApp::new(files, make_theme());
    assert_eq!(app.list.cursor(), 0);
    assert_eq!(app.hunks.index(), 0);
    assert_eq!(app.hunks.scroll(), 0);
}

#[test]
fn navigate_files_in_left_pane() {
    let mut app = HunkSelectorApp::new(make_files(), make_theme());
    assert_eq!(app.list.cursor(), 0);

    app.navigate_down(PaneId::Left);
    assert_eq!(app.list.cursor(), 1);

    // Can't go past the last file.
    app.navigate_down(PaneId::Left);
    assert_eq!(app.list.cursor(), 1);

    app.navigate_up(PaneId::Left);
    assert_eq!(app.list.cursor(), 0);

    // Can't go before 0.
    app.navigate_up(PaneId::Left);
    assert_eq!(app.list.cursor(), 0);
}

#[test]
fn navigate_hunks_in_right_pane() {
    let mut app = HunkSelectorApp::new(make_files(), make_theme());

    // File 0 has 2 hunks.
    assert_eq!(app.list.cursor(), 0);
    assert_eq!(app.hunks.index(), 0);
    app.navigate_down(PaneId::Right);
    assert_eq!(app.hunks.index(), 1);

    // Past last hunk → move to next file, first hunk.
    app.navigate_down(PaneId::Right);
    assert_eq!(app.list.cursor(), 1);
    assert_eq!(app.hunks.index(), 0);

    // File 1 has 1 hunk — can't go further.
    app.navigate_down(PaneId::Right);
    assert_eq!(app.list.cursor(), 1);
    assert_eq!(app.hunks.index(), 0);

    // Up from first hunk of file 1 → last hunk of file 0.
    app.navigate_up(PaneId::Right);
    assert_eq!(app.list.cursor(), 0);
    assert_eq!(app.hunks.index(), 1);

    app.navigate_up(PaneId::Right);
    assert_eq!(app.hunks.index(), 0);

    // Can't go before first hunk of first file.
    app.navigate_up(PaneId::Right);
    assert_eq!(app.list.cursor(), 0);
    assert_eq!(app.hunks.index(), 0);
}

#[test]
fn navigate_hunks_cross_file_with_dir_headers() {
    let mut app = HunkSelectorApp::new(make_files_in_dir(), make_theme());
    // display_rows: [Dir(0..1), File(0), File(1)]
    // Start on dir header — right pane nav is no-op.
    assert_eq!(app.list.cursor(), 0);
    assert!(app.current_file_index().is_none());

    // Move cursor to file 0 first.
    app.navigate_down(PaneId::Left);
    assert_eq!(app.list.cursor(), 1);

    // File 0 has 1 hunk. Down → should skip dir headers and land on file 1.
    app.navigate_down(PaneId::Right);
    assert_eq!(app.list.cursor(), 2);
    assert_eq!(app.current_file_index(), Some(1));
    assert_eq!(app.hunks.index(), 0);

    // Up from file 1 → back to file 0's last hunk.
    app.navigate_up(PaneId::Right);
    assert_eq!(app.list.cursor(), 1);
    assert_eq!(app.current_file_index(), Some(0));
    assert_eq!(app.hunks.index(), 0); // file 0 has only 1 hunk
}

#[test]
fn toggle_hunk_in_right_pane() {
    let mut app = HunkSelectorApp::new(make_files(), make_theme());

    assert!(app.files[0].hunks[0].selected);
    app.toggle(PaneId::Right);
    assert!(!app.files[0].hunks[0].selected);
    app.toggle(PaneId::Right);
    assert!(app.files[0].hunks[0].selected);
}

#[test]
fn toggle_file_in_left_pane() {
    let mut app = HunkSelectorApp::new(make_files(), make_theme());
    // First file: one staged (selected), one unstaged (not selected) → any_selected=true
    assert!(app.files[0].hunks[0].selected);
    assert!(!app.files[0].hunks[1].selected);

    app.toggle(PaneId::Left); // deselect all (since any are selected).
    assert!(app.files[0].hunks.iter().all(|h| !h.selected));

    app.toggle(PaneId::Left); // Now none selected → select all.
    assert!(app.files[0].hunks.iter().all(|h| h.selected));
}

#[test]
fn quit_key_cancels_via_shell() {
    let mut shell = Shell::new(HunkSelectorApp::new(make_files(), make_theme()));
    let exit = shell.handle_event(Event::Key(KeyEvent::new(
        KeyCode::Char('q'),
        KeyModifiers::NONE,
    )));
    assert!(matches!(exit, Some(Verdict::Cancel)));
}

/// `c` used to confirm; it is `commit` in the TUI the selector runs under,
/// so a habit press must not confirm a half-made pick.
#[test]
fn c_does_not_confirm() {
    let mut app = HunkSelectorApp::new(make_files(), make_theme());
    let result = app.handle_key(PaneId::Left, KeyCode::Char('c'), KeyModifiers::NONE);
    assert!(matches!(result, KeyResult::Handled));
}

#[test]
fn help_popup_owns_the_keyboard_until_closed() {
    let mut app = HunkSelectorApp::new(make_files(), make_theme());
    app.handle_key(PaneId::Left, KeyCode::Char('?'), KeyModifiers::NONE);
    assert!(app.modal_active());
    let result = app.handle_key(PaneId::Left, KeyCode::Enter, KeyModifiers::NONE);
    assert!(
        matches!(result, KeyResult::Handled),
        "Enter does not confirm under the help"
    );
    let result = app.handle_key(PaneId::Left, KeyCode::Char('q'), KeyModifiers::NONE);
    assert!(
        matches!(result, KeyResult::Handled),
        "q closes the help, not the selector"
    );
    assert!(!app.modal_active());

    let mut shell = Shell::new(HunkSelectorApp::new(make_files(), make_theme()));
    shell.handle_event(Event::Key(KeyEvent::new(
        KeyCode::Char('?'),
        KeyModifiers::NONE,
    )));
    let exit = shell.handle_event(Event::Key(KeyEvent::new(
        KeyCode::Char('c'),
        KeyModifiers::CONTROL,
    )));
    assert!(
        matches!(exit, Some(Verdict::Cancel)),
        "Ctrl-C still leaves under the help"
    );
}

#[test]
fn enter_confirms() {
    let mut app = HunkSelectorApp::new(make_files(), make_theme());
    let result = app.handle_key(PaneId::Left, KeyCode::Enter, KeyModifiers::NONE);
    assert!(matches!(result, KeyResult::Exit(Verdict::Confirm)));
}

#[test]
fn switching_file_resets_hunk_and_scroll() {
    let mut app = HunkSelectorApp::new(make_files(), make_theme());
    app.navigate_down(PaneId::Right); // Move to hunk 1
    assert_eq!(app.hunks.index(), 1);
    assert!(app.hunks.scroll() > 0);

    // Navigate to the next file in the left pane.
    app.navigate_down(PaneId::Left);
    assert_eq!(app.list.cursor(), 1);
    assert_eq!(app.hunks.index(), 0);
    assert_eq!(app.hunks.scroll(), 0);
}

#[test]
fn empty_files_returns_none() {
    let result = run_hunk_selector(vec![], make_theme()).unwrap();
    assert!(result.is_none());
}

#[test]
fn ctrl_c_cancels_via_shell() {
    let mut shell = Shell::new(HunkSelectorApp::new(make_files(), make_theme()));
    let exit = shell.handle_event(Event::Key(KeyEvent::new(
        KeyCode::Char('c'),
        KeyModifiers::CONTROL,
    )));
    assert!(matches!(exit, Some(Verdict::Cancel)));
}

#[test]
fn esc_cancels() {
    let mut app = HunkSelectorApp::new(make_files(), make_theme());
    let result = app.handle_key(PaneId::Left, KeyCode::Esc, KeyModifiers::NONE);
    assert!(matches!(result, KeyResult::Exit(Verdict::Cancel)));
}

#[test]
fn hunk_origin_preserved_through_toggle() {
    let mut app = HunkSelectorApp::new(make_files(), make_theme());

    // First hunk is Staged
    assert_eq!(app.files[0].hunks[0].origin, HunkOrigin::Staged);
    app.toggle(PaneId::Right);
    // Origin unchanged after toggle
    assert_eq!(app.files[0].hunks[0].origin, HunkOrigin::Staged);
    assert!(!app.files[0].hunks[0].selected);
}

// -- tree display tests ---------------------------------------------------

#[test]
fn display_rows_root_files_no_headers() {
    let files = make_files();
    let rows = build_display_rows(&files);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0], DisplayRow::File(0));
    assert_eq!(rows[1], DisplayRow::File(1));
}

#[test]
fn display_rows_dir_files_have_header() {
    let files = make_files_in_dir();
    let rows = build_display_rows(&files);
    // directory header + 2 files = 3 rows
    assert_eq!(rows.len(), 3);
    assert_eq!(
        rows[0],
        DisplayRow::Directory {
            dir_start: 0,
            dir_end: 1
        }
    );
    assert_eq!(rows[1], DisplayRow::File(0));
    assert_eq!(rows[2], DisplayRow::File(1));
}

#[test]
fn display_rows_mixed_root_and_dir() {
    let files = make_files_mixed();
    let rows = build_display_rows(&files);
    // README.md (root), then ▼ src header, then src/main.rs, src/lib.rs
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[0], DisplayRow::File(0)); // README.md
    assert_eq!(
        rows[1],
        DisplayRow::Directory {
            dir_start: 1,
            dir_end: 2
        }
    );
    assert_eq!(rows[2], DisplayRow::File(1)); // src/main.rs
    assert_eq!(rows[3], DisplayRow::File(2)); // src/lib.rs
}

#[test]
fn navigate_through_dir_header() {
    let mut app = HunkSelectorApp::new(make_files_in_dir(), make_theme());
    // display_rows: [Dir(0..1), File(0), File(1)]
    assert_eq!(app.list.cursor(), 0);
    assert!(app.current_file_index().is_none()); // on dir header

    app.navigate_down(PaneId::Left);
    assert_eq!(app.list.cursor(), 1);
    assert_eq!(app.current_file_index(), Some(0)); // on first file

    app.navigate_down(PaneId::Left);
    assert_eq!(app.list.cursor(), 2);
    assert_eq!(app.current_file_index(), Some(1)); // on second file

    // Can't go past last row.
    app.navigate_down(PaneId::Left);
    assert_eq!(app.list.cursor(), 2);
}

#[test]
fn toggle_directory_toggles_all_files() {
    let mut app = HunkSelectorApp::new(make_files_in_dir(), make_theme());
    // cursor 0 = dir header
    // File 0: one hunk selected. File 1: one hunk not selected.
    assert!(app.files[0].hunks[0].selected);
    assert!(!app.files[1].hunks[0].selected);

    // Toggle dir: any_selected=true → deselect all.
    app.toggle(PaneId::Left);
    assert!(!app.files[0].hunks[0].selected);
    assert!(!app.files[1].hunks[0].selected);

    // Toggle again: none selected → select all.
    app.toggle(PaneId::Left);
    assert!(app.files[0].hunks[0].selected);
    assert!(app.files[1].hunks[0].selected);
}

#[test]
fn right_pane_noop_on_dir_header() {
    let mut app = HunkSelectorApp::new(make_files_in_dir(), make_theme());

    // On directory header — hunk navigation should be no-op.
    assert_eq!(app.hunks.index(), 0);
    app.navigate_down(PaneId::Right);
    assert_eq!(app.hunks.index(), 0);

    // Toggle on dir in right pane should be no-op.
    app.toggle(PaneId::Right);
    assert!(app.files[0].hunks[0].selected); // unchanged
}

/// Many root-level files, so the list can scroll.
fn make_many_files(n: usize) -> Vec<FileEntry> {
    (0..n)
        .map(|i| FileEntry {
            path: format!("file{:02}.rs", i),
            hunks: vec![HunkEntry {
                hunk: make_hunk("@@ -1,1 +1,1 @@\n-a\n+b\n"),
                selected: false,
                origin: HunkOrigin::Unstaged,
            }],
            index_status: ' ',
            worktree_status: 'M',
            binary: false,
        })
        .collect()
}

/// Render through the real shell path so its pane areas are populated.
fn render_shell(shell: &mut Shell<HunkSelectorApp>, width: u16, height: u16) {
    let backend = ratatui::backend::TestBackend::new(width, height);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal.draw(|f| shell.render(f)).unwrap();
}

fn click(shell: &mut Shell<HunkSelectorApp>, column: u16, row: u16) {
    shell.handle_event(Event::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column,
        row,
        modifiers: KeyModifiers::NONE,
    }));
}

#[test]
fn mouse_click_accounts_for_list_scroll() {
    let mut shell = Shell::new(HunkSelectorApp::new(make_many_files(30), make_theme()));
    shell.app.list.set_cursor(29); // forces the list to scroll during render
    render_shell(&mut shell, 80, 12);
    let offset = shell.app.list.offset();
    assert!(offset > 0, "list should be scrolled");

    // Click the first visible row — must select the row at the scroll
    // offset, not display row 0.
    let left = shell.areas()[0];
    click(&mut shell, left.x + 1, left.y + 1);
    assert_eq!(shell.app.list.cursor(), offset);
}

#[test]
fn mouse_click_on_bottom_border_is_ignored() {
    let mut shell = Shell::new(HunkSelectorApp::new(make_many_files(30), make_theme()));
    render_shell(&mut shell, 80, 12);

    // The bottom border maps past the last visible row; before the guard
    // it moved the cursor to a row that was not clicked.
    let left = shell.areas()[0];
    click(&mut shell, left.x + 1, left.y + left.height - 1);
    assert_eq!(shell.app.list.cursor(), 0);
}

#[test]
fn directory_of_extracts_parent() {
    assert_eq!(directory_of("src/main.rs"), "src");
    assert_eq!(directory_of("a/b/c.rs"), "a/b");
    assert_eq!(directory_of("file.rs"), "");
}

#[test]
fn filename_of_extracts_name() {
    assert_eq!(filename_of("src/main.rs"), "main.rs");
    assert_eq!(filename_of("a/b/c.rs"), "c.rs");
    assert_eq!(filename_of("file.rs"), "file.rs");
}

/// The first screen line, where the pane titles sit.
fn title_line(app: HunkSelectorApp, width: u16) -> String {
    let mut shell = Shell::new(app);
    let backend = ratatui::backend::TestBackend::new(width, 10);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal.draw(|f| shell.render(f)).unwrap();
    let buffer = terminal.backend().buffer();
    (0..width).map(|x| buffer[(x, 0)].symbol()).collect()
}

#[test]
fn the_file_pane_is_titled_with_the_action_the_pick_is_for() {
    let mut app = HunkSelectorApp::new(make_files(), make_theme());
    app.action = Some("FOLD");
    let line = title_line(app, 100);
    assert!(line.contains(" FOLD "), "{line}");
    assert!(!line.contains(" Files "), "{line}");

    let cli = title_line(HunkSelectorApp::new(make_files(), make_theme()), 100);
    assert!(cli.contains(" Files "), "{cli}");
}

/// A deletion that is the file's only entry, then a binary file changed both in
/// the index and the worktree.
fn make_files_with_placeholders() -> Vec<FileEntry> {
    vec![
        FileEntry {
            path: "gone.rs".to_string(),
            hunks: vec![HunkEntry {
                hunk: make_hunk(DELETED_ENTRY),
                selected: false,
                origin: HunkOrigin::Unstaged,
            }],
            index_status: ' ',
            worktree_status: 'D',
            binary: false,
        },
        FileEntry {
            path: "logo.png".to_string(),
            hunks: vec![
                HunkEntry {
                    hunk: make_hunk(BINARY_ENTRY),
                    selected: true,
                    origin: HunkOrigin::Staged,
                },
                HunkEntry {
                    hunk: make_hunk(BINARY_ENTRY),
                    selected: false,
                    origin: HunkOrigin::Unstaged,
                },
            ],
            index_status: 'M',
            worktree_status: 'M',
            binary: true,
        },
    ]
}

/// Issue #273 asked to block this; toggling from the diff pane was kept.
#[test]
fn a_lone_whole_file_entry_toggles_in_the_diff_pane() {
    let mut app = HunkSelectorApp::new(make_files_with_placeholders(), make_theme());
    app.toggle(PaneId::Right);
    assert!(app.files[0].hunks[0].selected);
}

#[test]
fn whole_file_entries_are_titled_as_such() {
    let app = HunkSelectorApp::new(make_files_with_placeholders(), make_theme());
    let text = |file: &FileEntry| -> Vec<String> {
        app.hunks
            .build_lines(file, &app.theme, true)
            .iter()
            .map(|l| l.to_string())
            .collect()
    };

    let lone = text(&app.files[0]);
    assert!(lone.contains(&"[ ] Whole file".to_string()), "{lone:?}");
    let binary = text(&app.files[1]);
    assert!(
        binary.contains(&"[✓] Whole file (staged)".to_string()),
        "{binary:?}"
    );
    assert!(binary.contains(&"[ ] Whole file".to_string()), "{binary:?}");
}

#[test]
fn hunk_lines_expand_tabs_to_the_theme_width() {
    let mut theme = make_theme();
    theme.tab_width = 2;
    let files = vec![FileEntry {
        path: "main.rs".to_string(),
        hunks: vec![HunkEntry {
            hunk: make_hunk("@@ -1 +1 @@\n-\told\n+\t\tnew\n"),
            selected: false,
            origin: HunkOrigin::Unstaged,
        }],
        index_status: ' ',
        worktree_status: 'M',
        binary: false,
    }];
    let app = HunkSelectorApp::new(files, theme);
    let lines: Vec<String> = app
        .hunks
        .build_lines(&app.files[0], &app.theme, true)
        .iter()
        .map(|l| l.to_string())
        .collect();
    assert!(lines.contains(&"-  old".to_string()), "{lines:?}");
    assert!(lines.contains(&"+    new".to_string()), "{lines:?}");
}

// ── Pane layout ──────────────────────────────────────────────────────────

fn nested(files: Vec<FileEntry>, layout: PaneLayout, workdir: &Path) -> HunkSelectorApp {
    nested_app(files, make_theme(), "FOLD", layout, workdir).unwrap()
}

fn ctrl_key(code: KeyCode) -> Event {
    Event::Key(KeyEvent::new(code, KeyModifiers::CONTROL))
}

fn local_config(repo: &crate::core::test_helpers::TestRepo) -> String {
    std::fs::read_to_string(repo.repo.path().join("config")).unwrap()
}

#[test]
fn the_nested_selector_starts_at_30_percent_with_the_file_pane_on_top_when_stacked() {
    for (layout, width, height) in [
        (PaneLayout::SideBySide, 100, 20),
        (PaneLayout::Stacked, 100, 40),
    ] {
        let mut shell = Shell::new(nested(make_files(), layout, Path::new("")));
        render_shell(&mut shell, width, height);
        let [files, diff] = shell.areas();
        match layout {
            PaneLayout::SideBySide => {
                assert_eq!((files.width, diff.width), (30, 70));
                assert_eq!(files.y, diff.y);
            }
            PaneLayout::Stacked => {
                assert_eq!((files.height, diff.height), (12, 27));
                assert_eq!((files.width, diff.width), (100, 100));
                assert!(diff.y > files.y);
            }
        }
        assert_eq!(shell.split(), Some(30));
    }
}

#[test]
fn ctrl_l_flips_the_nested_selector_and_saves_the_layout() {
    let repo = crate::core::test_helpers::TestRepo::new();
    let mut shell = Shell::new(nested(
        make_files(),
        PaneLayout::SideBySide,
        &repo.workdir(),
    ));
    shell.handle_event(ctrl_key(KeyCode::Char('l')));
    assert_eq!(shell.layout(), PaneLayout::Stacked);
    assert_eq!(shell.app.layout, Some(PaneLayout::Stacked));
    assert!(local_config(&repo).contains("tuiLayout = stacked"));
    assert!(shell.app.notice().is_none());

    shell.handle_event(ctrl_key(KeyCode::Char('l')));
    assert!(local_config(&repo).contains("tuiLayout = side-by-side"));
}

#[test]
fn a_flip_that_cannot_be_saved_still_applies_and_says_so() {
    let mut shell = Shell::new(nested(
        make_files(),
        PaneLayout::SideBySide,
        Path::new("no-such-workdir"),
    ));
    shell.handle_event(ctrl_key(KeyCode::Char('l')));
    assert_eq!(shell.layout(), PaneLayout::Stacked);
    assert_eq!(shell.app.notice(), Some("could not save loom.tuiLayout"));
    shell.handle_event(Event::Key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE)));
    assert!(shell.app.notice().is_none());
}

#[test]
fn ctrl_up_and_down_resize_the_stacked_selector() {
    let mut shell = Shell::new(nested(make_files(), PaneLayout::Stacked, Path::new("")));
    render_shell(&mut shell, 100, 40);
    shell.handle_event(ctrl_key(KeyCode::Down));
    assert_eq!(shell.split(), Some(32));
    shell.handle_event(ctrl_key(KeyCode::Up));
    shell.handle_event(ctrl_key(KeyCode::Up));
    assert_eq!(shell.split(), Some(28));
}

#[test]
fn the_nested_selector_hands_back_the_layout_it_left_saved_or_not() {
    let repo = crate::core::test_helpers::TestRepo::new();
    for workdir in [repo.workdir(), PathBuf::from("no-such-workdir")] {
        for confirm in [true, false] {
            let mut shell = Shell::new(nested(make_files(), PaneLayout::SideBySide, &workdir));
            shell.handle_event(ctrl_key(KeyCode::Char('l')));
            let verdict = if confirm {
                Verdict::Confirm
            } else {
                Verdict::Cancel
            };
            let (pick, layout) = left(shell.app, Ok(verdict), PaneLayout::SideBySide);
            assert_eq!(pick.unwrap().is_some(), confirm);
            assert_eq!(layout, PaneLayout::Stacked);
        }
    }
}

#[test]
fn a_failed_selector_hands_back_its_error_and_the_layout_it_left() {
    let mut shell = Shell::new(nested(
        make_files(),
        PaneLayout::SideBySide,
        Path::new("no-such-workdir"),
    ));
    shell.handle_event(ctrl_key(KeyCode::Char('l')));
    let (pick, layout) = left(
        shell.app,
        Err(anyhow::anyhow!("the terminal is gone")),
        PaneLayout::SideBySide,
    );
    assert!(pick.is_err());
    assert_eq!(layout, PaneLayout::Stacked);
}

#[test]
fn an_unflipped_selector_hands_back_the_layout_it_was_given() {
    let app = nested(make_files(), PaneLayout::Stacked, Path::new(""));
    let (_, layout) = left(app, Ok(Verdict::Cancel), PaneLayout::Stacked);
    assert_eq!(layout, PaneLayout::Stacked);
}

#[test]
fn nothing_to_pick_opens_no_selector() {
    assert!(
        nested_app(
            vec![],
            make_theme(),
            "FOLD",
            PaneLayout::Stacked,
            Path::new("")
        )
        .is_none()
    );
}

#[test]
fn the_cli_selector_ignores_ctrl_l_and_the_vertical_resize() {
    let mut shell = Shell::new(HunkSelectorApp::new(make_files(), make_theme()));
    render_shell(&mut shell, 100, 20);
    let before = shell.areas();
    assert!(shell.app.config().layout.is_none());

    for code in [KeyCode::Char('l'), KeyCode::Up, KeyCode::Down] {
        assert!(shell.handle_event(ctrl_key(code)).is_none());
    }
    render_shell(&mut shell, 100, 20);
    assert_eq!(shell.layout(), PaneLayout::SideBySide);
    assert_eq!(shell.split(), Some(30));
    assert_eq!(shell.areas(), before);
    assert_eq!(shell.app.list.cursor(), 0, "Ctrl-Down is not a file move");
    assert!(shell.app.notice().is_none());
}

fn help_rows(app: &HunkSelectorApp) -> Vec<(&'static str, &'static str)> {
    app.help_sections()
        .iter()
        .flat_map(|(_, rows)| rows.iter().copied())
        .collect()
}

#[test]
fn the_nested_help_lists_the_layout_keys() {
    let rows = help_rows(&nested(make_files(), PaneLayout::SideBySide, Path::new("")));
    assert!(rows.iter().any(|(key, _)| *key == "Ctrl-L"));
    assert!(rows.iter().any(|(key, _)| *key == "Ctrl-↑/↓"));
    let sideways = rows.iter().find(|(key, _)| *key == "Ctrl-←/→").unwrap();
    assert!(sideways.1.contains("side by side only"));
}

#[test]
fn the_cli_help_leaves_out_the_keys_it_ignores() {
    let rows = help_rows(&HunkSelectorApp::new(make_files(), make_theme()));
    assert!(!rows.iter().any(|(key, _)| *key == "Ctrl-L"));
    assert!(!rows.iter().any(|(key, _)| *key == "Ctrl-↑/↓"));
    let sideways = rows.iter().find(|(key, _)| *key == "Ctrl-←/→").unwrap();
    assert!(!sideways.1.contains("side by side only"));
}
