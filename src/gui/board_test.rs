use std::collections::HashSet;

use super::*;
use crate::core::graph;
use crate::core::repo::RepoInfo;
use crate::core::shortid::IdAllocator;
use crate::core::test_helpers::{base_info, branch, commit, oid};
use crate::gui::state::tests::info;
use crate::session::tree::build_rows;
use crate::session::tree::test_support::{branch_row, commit_row, upstream_row};

fn rows_of(info: RepoInfo) -> Vec<Row> {
    rows_with_open(info, &[])
}

/// The rows of `info`, the commits `open` listing their files.
fn rows_with_open(info: RepoInfo, open: &[u8]) -> Vec<Row> {
    let ids = IdAllocator::new(info.collect_entities());
    let expanded: HashSet<String> = open.iter().map(|byte| oid(*byte).to_string()).collect();
    build_rows(&graph::build_sections(info), &ids, "", &expanded)
}

/// What a row reads: a commit's message, a branch's name, a file's path.
fn text(rows: &[Row], row: usize) -> String {
    match &rows[row].kind {
        RowKind::Commit { message, .. } => message.clone(),
        RowKind::BranchName { name, .. } => name.clone(),
        RowKind::CommitFile { path, .. } => path.clone(),
        RowKind::Upstream { .. } => "base".to_string(),
        _ => panic!("no piece stands for the row {row}"),
    }
}

/// What a piece reads; the tip and the slot, standing for no row, read as
/// what they are.
fn read(rows: &[Row], piece: &Piece) -> String {
    match (piece.row, piece.kind) {
        (Some(row), _) => text(rows, row),
        (None, PieceKind::Slot) => "slot".to_string(),
        (None, _) => "tip".to_string(),
    }
}

/// The pieces standing for the tree and the tip, top down: all but the slot.
fn of_tree(board: &Board) -> Vec<&Piece> {
    let pieces = board.pieces.iter();
    pieces
        .filter(|piece| piece.kind != PieceKind::Slot)
        .collect()
}

/// What those pieces read.
fn reading(rows: &[Row], board: &Board) -> Vec<String> {
    let pieces = of_tree(board).into_iter();
    pieces.map(|piece| read(rows, piece)).collect()
}

fn piece<'a>(rows: &[Row], board: &'a Board, wanted: &str) -> &'a Piece {
    let found = board
        .pieces
        .iter()
        .find(|piece| read(rows, piece) == wanted);
    found.unwrap_or_else(|| panic!("no piece reads {wanted}"))
}

fn edges(piece: &Piece) -> (Edge, Edge) {
    (piece.top, piece.bottom)
}

#[test]
fn the_board_reads_top_down_as_the_tree_does() {
    let rows = rows_of(info());

    let board = Board::layout(&rows);

    assert_eq!(
        reading(&rows, &board),
        [
            "tip",
            "Loose",
            "feature-b",
            "Second on b",
            "First on b",
            "feature-a",
            "On a",
            "base",
        ]
    );
}

#[test]
fn the_two_ends_of_the_trunk_are_each_a_block_of_their_own() {
    let rows = rows_of(info());

    let board = Board::layout(&rows);

    let (tip, base) = (&board.pieces[0], board.pieces.last().unwrap());
    assert_eq!((tip.kind, tip.row), (PieceKind::Tip, None));
    assert_eq!(base.kind, PieceKind::Base);
    for end in [tip, base] {
        assert_eq!(edges(end), (Edge::End, Edge::End));
        assert_eq!((end.color, end.above, end.below), (None, None, false));
    }
}

#[test]
fn commits_no_branch_owns_are_cards_on_the_trunk_in_one_block() {
    let rows = [commit_row(0x01), commit_row(0x02), upstream_row()];

    let board = Board::layout(&rows);

    let cards = &board.pieces[1..3];
    assert!(cards.iter().all(|card| card.kind == PieceKind::Card));
    assert!(
        cards.iter().all(|card| card.color.is_none()),
        "on the trunk"
    );
    assert_eq!(edges(&cards[0]), (Edge::End, Edge::Inside));
    assert_eq!(edges(&cards[1]), (Edge::Inside, Edge::End));
    assert!(!cards[0].below, "no thread but the trunk");
}

#[test]
fn every_branch_is_a_block_from_its_name_to_its_oldest_commit() {
    let rows = rows_of(info());

    let board = Board::layout(&rows);

    let at = |text: &str| piece(&rows, &board, text);
    assert_eq!(at("feature-b").kind, PieceKind::Tag);
    assert_eq!(edges(at("feature-b")), (Edge::End, Edge::Inside));
    assert_eq!(edges(at("Second on b")), (Edge::Inside, Edge::Inside));
    assert_eq!(edges(at("First on b")), (Edge::Inside, Edge::End));
    assert_eq!(
        edges(at("feature-a")),
        (Edge::End, Edge::Inside),
        "neither is stacked"
    );
    assert_eq!(edges(at("Loose")), (Edge::End, Edge::End));
}

/// The merge weaving a branch in is a commit of the integration line, under
/// those no branch owns.
#[test]
fn the_merge_of_a_branch_has_its_dot_beside_its_name() {
    let rows = rows_of(info());

    let board = Board::layout(&rows);

    let woven: Vec<String> = reading(&rows, &board)
        .into_iter()
        .zip(of_tree(&board))
        .filter(|(_, piece)| piece.woven)
        .map(|(text, _)| text)
        .collect();
    assert_eq!(woven, ["feature-b", "feature-a"]);
}

#[test]
fn the_commits_of_a_branch_are_on_a_thread_from_its_name() {
    let rows = rows_of(info());

    let board = Board::layout(&rows);

    let thread = |text: &str| {
        let piece = piece(&rows, &board, text);
        (piece.above, piece.below)
    };
    assert_eq!(thread("feature-b"), (None, true));
    assert_eq!(thread("Second on b"), (Some(0), true));
    assert_eq!(
        thread("First on b"),
        (Some(0), false),
        "it stops at the oldest commit"
    );
    assert_eq!(thread("feature-a"), (None, true), "a thread of its own");
}

/// The tree colors the dots of a branch by its rank among the branches, and
/// the board its thread: both must read as one branch.
#[test]
fn a_branch_has_the_color_the_tree_gives_its_commits() {
    let rows = rows_of(info());

    let board = Board::layout(&rows);

    let dot_color = |text: &str| {
        let row = rows.iter().find_map(|row| match &row.kind {
            RowKind::Commit {
                message, dot_color, ..
            } if message == text => Some(*dot_color),
            _ => None,
        });
        row.unwrap()
    };
    for text in ["First on b", "On a", "Loose"] {
        assert_eq!(piece(&rows, &board, text).color, dot_color(text), "{text}");
    }
    let (tag, card) = (
        piece(&rows, &board, "feature-b"),
        piece(&rows, &board, "First on b"),
    );
    assert_eq!(tag.color, card.color);
}

/// ```text
/// │╭─ [top]      ● T
/// ││
/// │├─ [bottom]   ● B2, ● B1
/// ├╯
/// ```
#[test]
fn the_frames_of_a_stack_are_joined_on_one_thread_and_woven_in_once() {
    let stacked = RepoInfo {
        commits: vec![
            commit(0x03, "T", Some(0x02)),
            commit(0x02, "B2", Some(0x01)),
            commit(0x01, "B1", Some(0xAA)),
        ],
        branches: vec![branch("top", 0x03, None), branch("bottom", 0x02, None)],
        ..base_info()
    };
    let rows = rows_of(stacked);

    let board = Board::layout(&rows);

    assert_eq!(
        reading(&rows, &board),
        ["tip", "top", "T", "bottom", "B2", "B1", "base"]
    );
    let pieces = of_tree(&board);
    let stack = &pieces[1..6];
    let tops: Vec<Edge> = stack.iter().map(|piece| piece.top).collect();
    let bottoms: Vec<Edge> = stack.iter().map(|piece| piece.bottom).collect();
    let (inside, joint, end) = (Edge::Inside, Edge::Joint, Edge::End);
    assert_eq!(tops, [end, inside, joint, inside, inside]);
    assert_eq!(bottoms, [inside, joint, inside, inside, end]);
    let colors: Vec<Option<usize>> = stack.iter().map(|piece| piece.color).collect();
    assert_eq!(colors, [Some(0), Some(0), Some(1), Some(1), Some(1)]);
    let woven: Vec<bool> = stack.iter().map(|piece| piece.woven).collect();
    assert_eq!(woven, [true, false, false, false, false], "one merge");
    // Each stretch has the color of the piece over it, so the upper branch
    // reaches down to the name of the one it is stacked on.
    let above: Vec<Option<usize>> = stack.iter().map(|piece| piece.above).collect();
    assert_eq!(above, [None, Some(0), Some(0), Some(1), Some(1)]);
    let below: Vec<bool> = stack.iter().map(|piece| piece.below).collect();
    assert_eq!(below, [true, true, true, true, false]);
}

#[test]
fn branches_at_the_same_commit_share_a_frame() {
    let together = RepoInfo {
        commits: vec![commit(0x01, "Shared", Some(0xAA))],
        branches: vec![branch("one", 0x01, None), branch("two", 0x01, None)],
        ..base_info()
    };
    let rows = rows_of(together);

    let board = Board::layout(&rows);

    let mut names = reading(&rows, &board);
    assert_eq!(names.split_off(3), ["Shared", "base"]);
    names.sort();
    assert_eq!(
        names,
        ["one", "tip", "two"],
        "both names, over their commit"
    );
    let pieces = of_tree(&board);
    let frame = &pieces[1..4];
    assert!(frame.iter().all(|piece| piece.color == Some(0)));
    let (inside, end) = (Edge::Inside, Edge::End);
    assert_eq!(edges(frame[0]), (end, inside));
    assert_eq!(edges(frame[1]), (inside, inside), "no joint between them");
    assert_eq!(edges(frame[2]), (inside, end));
}

/// What `State` leaves of a branch closed onto its name: none of its commit
/// rows.
#[test]
fn a_closed_branch_is_a_frame_around_its_name_and_keeps_its_merge_dot() {
    let mut rows = rows_of(info());
    rows.retain(
        |r| !matches!(&r.kind, RowKind::Commit { message, .. } if message.ends_with("on b")),
    );

    let board = Board::layout(&rows);

    let tag = piece(&rows, &board, "feature-b");
    assert_eq!(edges(tag), (Edge::End, Edge::End));
    assert!(tag.woven, "still woven in");
    assert!(!tag.below, "its thread has nowhere to go");
}

/// Nothing is merged for a branch still at the base.
#[test]
fn a_branch_owning_no_commit_has_no_dot_on_the_trunk() {
    let stale = RepoInfo {
        branches: vec![branch("stale", 0xAA, None)],
        ..base_info()
    };
    let rows = rows_of(stale);

    let board = Board::layout(&rows);

    assert_eq!(reading(&rows, &board), ["tip", "stale", "base"]);
    let tag = piece(&rows, &board, "stale");
    assert_eq!((tag.color, tag.woven), (Some(0), false));
}

#[test]
fn an_open_card_lists_its_files_and_nothing_else_changes() {
    let closed = Board::layout(&rows_of(info()));
    let rows = rows_with_open(info(), &[0xB2]);

    let open = Board::layout(&rows);

    let card = piece(&rows, &open, "Second on b");
    let files: Vec<String> = card.files.iter().map(|file| text(&rows, *file)).collect();
    assert_eq!(files, ["x.rs", "y.rs"], "in the order of the tree");
    assert_eq!(reading(&rows, &open), reading(&rows_of(info()), &closed));
    let stands = |board: &Board| -> Vec<Piece> {
        let pieces = board.pieces.iter().cloned();
        let bare = pieces.map(|piece| Piece {
            row: None,
            files: Vec::new(),
            ..piece
        });
        bare.collect()
    };
    assert_eq!(stands(&open), stands(&closed));
}

#[test]
fn the_rows_it_shows_are_those_of_each_piece_then_of_its_files() {
    let rows = rows_with_open(info(), &[0x01, 0xA1]);

    let board = Board::layout(&rows);

    let shown: Vec<String> = board.rows().map(|row| text(&rows, row)).collect();
    let at = |wanted: &str| shown.iter().position(|text| text == wanted).unwrap();
    assert_eq!(at("w.rs"), at("Loose") + 1, "on the trunk");
    assert_eq!(at("z.rs"), at("On a") + 1, "in a frame");
    let pieces = board.pieces.len() - 2;
    assert_eq!(shown.len(), pieces + 2, "all but the tip and the slot");
}

/// The tree always puts a spacer there; the board does not count on it.
#[test]
fn a_name_right_under_a_commit_no_branch_owns_starts_a_stack_of_its_own() {
    let rows = [
        commit_row(0x01),
        branch_row("b", None),
        commit_row(0x02),
        upstream_row(),
    ];

    let board = Board::layout(&rows);

    let kinds: Vec<PieceKind> = board.pieces.iter().map(|p| p.kind).collect();
    assert_eq!(
        kinds,
        [
            PieceKind::Tip,
            PieceKind::Card,
            PieceKind::Slot,
            PieceKind::Tag,
            PieceKind::Card,
            PieceKind::Base
        ]
    );
    let (loose, tag, owned) = (&board.pieces[1], &board.pieces[3], &board.pieces[4]);
    assert_eq!(
        (loose.color, loose.bottom),
        (None, Edge::End),
        "on the trunk"
    );
    assert_eq!(tag.top, Edge::End);
    assert_eq!(owned.color, tag.color, "the branch's");
}

#[test]
fn a_branch_is_made_from_a_row_of_the_trunk_over_the_first_branch() {
    let rows = rows_of(info());
    let board = Board::layout(&rows);

    let all: Vec<String> = board.pieces.iter().map(|p| read(&rows, p)).collect();
    assert_eq!(all[1..4], ["Loose", "slot", "feature-b"]);
    let slot = piece(&rows, &board, "slot");
    assert_eq!(
        (slot.row, slot.color),
        (None, None),
        "on the trunk, of no row"
    );
    assert_eq!(edges(slot), (Edge::End, Edge::End));

    let bare = rows_of(base_info());
    let board = Board::layout(&bare);
    let all: Vec<String> = board.pieces.iter().map(|p| read(&bare, p)).collect();
    assert_eq!(all, ["tip", "slot", "base"], "over the base");
}

#[test]
fn an_empty_board_keeps_the_names_at_the_ends_of_its_trunk() {
    let rows = rows_of(base_info());

    let board = Board::layout(&rows);

    assert_eq!(reading(&rows, &board), ["tip", "base"]);
}
