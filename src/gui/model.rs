//! The local changes, the board and diff text as the window's models hold
//! them.

use std::collections::HashSet;
use std::rc::Rc;

use slint::{Model, ModelRc, SharedString, VecModel};

use crate::core::graph::{self, FileGroup};
use crate::core::repo::{self, RemoteStatus};
use crate::core::trace_log::{self, TraceLine};
use crate::core::ui::Level;
use crate::git::raw_text;
use crate::gui::board::{self, Board, LineKind, PieceKind, Zone};
use crate::gui::commands::Entry;
use crate::gui::diff::{self, Change, Diff, Hunk, LineKind as DiffLine};
use crate::gui::drag::Role;
use crate::gui::forms::{self, Form, Input};
use crate::gui::hunks::HunkPick;
use crate::gui::state::State;
use crate::gui::ui::{
    Beside, BoardLine, ChangeRow, Choice, Dialog, DialogInput, DiffHead, DiffKind, DiffPage,
    DiffRow, DragRole, FileStatus, HunkFile, LocalChanges, MenuEntry, Picking, Piece,
    PieceKind as Kind, Remote, Strand, TextKind, TextRow, Tone,
};
use crate::session::action::LogEntry;
use crate::session::diff_text::expand_tabs;
use crate::session::paused::PausedState;
use crate::session::snapshot::CommitDest;
use crate::session::tree::RowKind;

/// The header of the local changes pane, standing for them all.
pub(crate) fn local_changes(state: &State) -> LocalChanges {
    let header = state
        .local_changes()
        .and_then(|index| match state.rows()[index].kind {
            RowKind::LocalChanges { count } => Some((index, count)),
            _ => None,
        });
    let Some((index, count)) = header else {
        // A pause lists the files it leaves, under where it stands.
        let paused = state.paused();
        return LocalChanges {
            row: -1,
            hint: match paused.map(|op| op.files.len()) {
                Some(0) => "no changes".into(),
                Some(count) => counted(count, "file").into(),
                None => "".into(),
            },
            headline: paused.map_or("", |op| headline(op.state)).into(),
            ..Default::default()
        };
    };
    LocalChanges {
        row: index as i32,
        hint: match count {
            0 => "no changes".into(),
            count => counted(count, "file").into(),
        },
        selected: state.is_selected(&state.rows()[index]),
        role: role(state.drag_role(&state.rows()[index])),
        landing: onto(state, index).into(),
        headline: "".into(),
    }
}

fn role(role: Role) -> DragRole {
    match role {
        Role::None => DragRole::None,
        Role::Source => DragRole::Source,
        Role::Target => DragRole::Target,
    }
}

/// What a drag let go onto the row at `index` does, while the pointer is on
/// it; nothing when it goes beside it (`beside`).
fn onto(state: &State, index: usize) -> &'static str {
    let landing = state.drag().and_then(|drag| drag.landing.as_ref());
    match landing {
        Some((row, effect)) if *row == index && effect.zone() == Zone::On => effect.label(),
        _ => "",
    }
}

/// The line saying where a commit dragged goes beside a card, and what it
/// does there.
pub(crate) fn beside(state: &State) -> Beside {
    let landing = state.drag().and_then(|drag| drag.landing.as_ref());
    let Some((row, effect)) = landing.filter(|(_, effect)| effect.zone() != Zone::On) else {
        return Beside::default();
    };
    let Some(line) = state.board().beside(*row, effect.zone() == Zone::Under) else {
        return Beside::default();
    };
    Beside {
        shown: true,
        x: line.x,
        y: line.y,
        w: line.w,
        h: line.h,
        label: effect.label().into(),
    }
}

/// What is dragged, and what letting it go where the pointer is does.
pub(crate) fn carried(state: &State) -> String {
    let Some(drag) = state.drag() else {
        return String::new();
    };
    match &drag.landing {
        Some((_, effect)) => format!("{}  →  {}", drag.title, effect.label()),
        None => drag.title.clone(),
    }
}

/// The files of the local changes pane, each with what its line reads.
pub(crate) fn changes(state: &State) -> Vec<ChangeRow> {
    if state.paused().is_some() {
        let files = state.paused_files().iter().enumerate();
        let selected = state.paused_file();
        let rows = files.map(|(index, file)| ChangeRow {
            selected: selected == Some(index),
            ..change(state, index, &file.path, file.index, file.worktree)
        });
        return rows.collect();
    }
    let rows = state
        .local_files()
        .map(|index| (index, &state.rows()[index]));
    let files = rows.filter_map(|(index, row)| match &row.kind {
        RowKind::WorkingFile {
            path,
            index: staged,
            worktree,
        } => Some(ChangeRow {
            selected: state.is_selected(row),
            role: role(state.drag_role(row)),
            ..change(state, index, path, *staged, *worktree)
        }),
        _ => None,
    });
    files.collect()
}

fn change(state: &State, row: usize, path: &str, staged: char, worktree: char) -> ChangeRow {
    let shown = repo::cwd_relative_path(path, state.cwd_prefix());
    let (name, dir) = name_first(&shown);
    let (added, removed) = state.lines_changed(path);
    ChangeRow {
        row: row as i32,
        name: name.into(),
        dir: dir.into(),
        status: local_status(staged, worktree),
        added: added as i32,
        removed: removed as i32,
        ..Default::default()
    }
}

/// A path as a line reads it: the name of the file, then the folder it is
/// in, none for a file at the top. An untracked folder, which ends in `/`,
/// is named as a file is.
pub(crate) fn name_first(path: &str) -> (&str, &str) {
    let named = path.strip_suffix('/').unwrap_or(path);
    match named.rfind('/') {
        Some(at) => (&path[at + 1..], &path[..at]),
        None => (path, ""),
    }
}

/// What happened to a file whose index and working tree git letters so, as
/// one icon says it: what is staged of it is not told. A file of a commit
/// has the commit's letter for its index, and none for its working tree.
fn local_status(index: char, worktree: char) -> FileStatus {
    let either = |letter: char| index == letter || worktree == letter;
    match graph::file_group(index, worktree) {
        FileGroup::Conflicted => FileStatus::Conflicted,
        FileGroup::Untracked => FileStatus::Untracked,
        FileGroup::Tracked if either('D') => FileStatus::Deleted,
        FileGroup::Tracked if index == 'A' => FileStatus::Added,
        FileGroup::Tracked if either('R') => FileStatus::Renamed,
        FileGroup::Tracked => FileStatus::Modified,
    }
}

/// What the local changes pane says of where a paused operation stands.
pub(crate) fn headline(state: PausedState) -> &'static str {
    match state {
        PausedState::Conflicts => "Conflicts — resolve them, stage each file, then continue.",
        PausedState::NoGitOp => {
            "No rebase is in progress — Continue wraps the operation up, Abort discards it."
        }
        PausedState::Resolved => "No conflicts left — review them, then continue.",
        PausedState::Stopped => "Stopped part-way — the trace says why. Continue once it is fixed.",
    }
}

/// The pieces of the board, each with what it reads.
pub(crate) fn pieces(state: &State) -> Vec<Piece> {
    let pieces = state.board().pieces.iter();
    pieces.map(|placed| piece(placed, state)).collect()
}

fn piece(placed: &board::Piece, state: &State) -> Piece {
    let mut out = Piece {
        kind: match placed.kind {
            PieceKind::Tip => Kind::Tip,
            PieceKind::Tag => Kind::Tag,
            PieceKind::Card => Kind::Card,
            PieceKind::Chip => Kind::Chip,
            PieceKind::Base => Kind::Base,
            PieceKind::Slot => Kind::Slot,
        },
        row: placed.row.map_or(-1, |index| index as i32),
        x: placed.rect.x,
        y: placed.rect.y,
        w: placed.rect.w,
        h: placed.rect.h,
        line: match placed.kind {
            PieceKind::Card => board::CARD_H,
            _ => placed.rect.h,
        },
        ..Default::default()
    };
    let Some(row) = placed.row.map(|index| &state.rows()[index]) else {
        if placed.kind == PieceKind::Tip {
            out.title = state.integration_branch().into();
        }
        return out;
    };
    out.expandable = row.expandable;
    out.expanded = row.expanded;
    out.selected = state.is_selected(row);
    out.role = role(state.drag_role(row));
    if let Some(index) = placed.row {
        out.landing = onto(state, index).into();
    }
    match &row.kind {
        RowKind::BranchName { name, remote, .. } => {
            out.title = name.as_str().into();
            out.hint = match state.owned(row) {
                0 => "no commits".into(),
                owned => counted(owned, "commit").into(),
            };
            let (remote, standing) = match (remote, state.unpushed(name)) {
                (Some(RemoteStatus::Synced), _) => (Remote::Synced, "pushed".to_string()),
                (Some(RemoteStatus::Different), Some(0)) => {
                    (Remote::Behind, "behind its remote".to_string())
                }
                (Some(RemoteStatus::Different), Some(count)) => {
                    (Remote::Different, format!("{count} to push"))
                }
                (Some(RemoteStatus::Different), None) => (Remote::Different, "to push".to_string()),
                (Some(RemoteStatus::Gone), _) => (Remote::Gone, "remote gone".to_string()),
                (None, _) => (Remote::None, String::new()),
            };
            out.remote = remote;
            out.standing = standing.into();
        }
        RowKind::Commit { message, .. } => {
            let (lead, subject) = conventional(message);
            out.lead = lead.into();
            out.text = subject.into();
        }
        RowKind::CommitFile { path, index, .. } => {
            out.status = local_status(*index, ' ');
            let shown = repo::cwd_relative_path(path, state.cwd_prefix());
            let (name, dir) = name_first(&shown);
            out.text = name.into();
            out.dir = dir.into();
        }
        RowKind::Upstream {
            label,
            base_short_id,
            base_message,
            ..
        } => {
            out.title = label.as_str().into();
            out.sid = base_short_id.as_str().into();
            out.text = base_message.as_str().into();
        }
        _ => {}
    }
    out
}

/// The prefix `subject` has as conventional commits do, and the rest of it:
/// a word, a scope in brackets or none, `!` or not, then `: `. No prefix for
/// a subject of another shape.
pub(crate) fn conventional(subject: &str) -> (&str, &str) {
    let Some((head, rest)) = subject.split_once(": ") else {
        return ("", subject);
    };
    let kind = head.strip_suffix('!').unwrap_or(head);
    let (kind, scope) = match kind.split_once('(') {
        Some((kind, scope)) => (kind, scope.strip_suffix(')')),
        None => (kind, Some("")),
    };
    let word = !kind.is_empty() && kind.chars().all(|c| c.is_ascii_alphabetic());
    let scoped = scope.is_some_and(|scope| !scope.contains(['(', ')', ' ']));
    match word && scoped && !rest.is_empty() {
        true => (&subject[..=head.len()], rest),
        false => ("", subject),
    }
}

/// `count` of `what`, in the plural unless there is one.
fn counted(count: usize, what: &str) -> String {
    match count {
        1 => format!("1 {what}"),
        n => format!("{n} {what}s"),
    }
}

pub(crate) fn lines(board: &Board) -> Vec<BoardLine> {
    board.lines.iter().map(line).collect()
}

fn line(drawn: &board::Line) -> BoardLine {
    let (first, last) = match drawn.kind {
        LineKind::Frame { first, last } => (first, last),
        _ => (false, false),
    };
    BoardLine {
        strand: match drawn.kind {
            LineKind::Thread => Strand::Thread,
            LineKind::Bead => Strand::Bead,
            LineKind::Ring => Strand::Ring,
            LineKind::Slot => Strand::Slot,
            LineKind::Frame { .. } => Strand::Frame,
        },
        x: drawn.rect.x,
        y: drawn.rect.y,
        w: drawn.rect.w,
        h: drawn.rect.h,
        color: drawn.color.map_or(-1, |color| color as i32),
        first,
        last,
    }
}

// How high the rows of the diff viewer are: a file's header, a hunk's, a
// line, and the room between two files.
const FILE_H: f32 = 32.0;
const BAND_H: f32 = 24.0;
const LINE_H: f32 = 20.0;
const GAP_H: f32 = 10.0;

/// The rows of the diff viewer for `diff`: what leads it line by line, then
/// each file under its header, the hunks of those at the `closed` paths left
/// out. Paths are relative to `cwd_prefix`, each tab is `tab_width` spaces.
pub(crate) fn diff_rows(
    diff: &Diff,
    id: &str,
    closed: &HashSet<String>,
    cwd_prefix: &str,
    tab_width: usize,
) -> Vec<DiffRow> {
    let row = |kind, h, text: &str| DiffRow {
        kind,
        h,
        text: expand_tabs(text, tab_width).into(),
        ..Default::default()
    };
    let shown = |path: &str| repo::cwd_relative_path(path, cwd_prefix);
    let mut rows = Vec::new();
    match diff::commit(&diff.lead) {
        // Who made the commit, when and which it is, over the rest of its
        // message: its subject is the inspector's title.
        Some(commit) => {
            let hash: String = commit.hash.chars().take(7).collect();
            let said = [commit.author.as_str(), commit.date.as_str(), &hash, id];
            let said: Vec<&str> = said.into_iter().filter(|part| !part.is_empty()).collect();
            rows.push(row(DiffKind::Gap, GAP_H, ""));
            rows.push(DiffRow {
                dim: true,
                ..row(DiffKind::Prose, LINE_H, &said.join(" · "))
            });
            if !commit.body.is_empty() {
                rows.push(row(DiffKind::Gap, GAP_H, ""));
            }
            for line in &commit.body {
                rows.push(row(DiffKind::Prose, LINE_H, line));
            }
            if !commit.rest.is_empty() {
                rows.push(row(DiffKind::Gap, GAP_H, ""));
            }
            for line in &commit.rest {
                rows.push(row(DiffKind::Text, LINE_H, line));
            }
        }
        None => {
            for line in &diff.lead {
                rows.push(row(DiffKind::Text, LINE_H, line));
            }
        }
    }
    for (index, file) in diff.files.iter().enumerate() {
        if !rows.is_empty() {
            rows.push(row(DiffKind::Gap, GAP_H, ""));
        }
        let (added, removed) = file.counts();
        let from = file.from.as_ref().map(|from| match file.change {
            Change::Copied => format!("copied from {}", shown(from)),
            _ => format!("renamed from {}", shown(from)),
        });
        let notes = from.iter().map(String::as_str).chain([file.note.as_str()]);
        let note: Vec<&str> = notes.filter(|note| !note.is_empty()).collect();
        let open = !closed.contains(&file.path);
        rows.push(DiffRow {
            file: index as i32,
            status: match file.change {
                Change::Modified => FileStatus::Modified,
                Change::Added | Change::Copied => FileStatus::Added,
                Change::Deleted => FileStatus::Deleted,
                Change::Renamed => FileStatus::Renamed,
                Change::Untracked => FileStatus::Untracked,
            },
            note: note.join(", ").into(),
            added: added as i32,
            removed: removed as i32,
            open,
            dir: name_first(&shown(&file.path)).1.into(),
            ..row(DiffKind::File, FILE_H, name_first(&shown(&file.path)).0)
        });
        if !open {
            continue;
        }
        let of_file = DiffRow {
            file: index as i32,
            ..Default::default()
        };
        for hunk in &file.hunks {
            hunk_rows(&mut rows, hunk, Some(file.change), &of_file, tab_width);
        }
    }
    rows
}

/// The band heading `hunk` and its lines, numbered, each as `of` but for
/// what it reads.
fn hunk_rows(
    rows: &mut Vec<DiffRow>,
    hunk: &Hunk,
    change: Option<Change>,
    of: &DiffRow,
    tab_width: usize,
) {
    let number = |at: Option<usize>| at.map_or(String::new(), |at| at.to_string());
    rows.push(DiffRow {
        kind: DiffKind::Band,
        h: BAND_H,
        old: hunk.label(change).into(),
        text: expand_tabs(&hunk.name, tab_width).into(),
        ..of.clone()
    });
    for line in &hunk.lines {
        // In columns, each tab before it as wide as it is shown; a marked
        // line is ASCII.
        let column = |at: usize| expand_tabs(&line.text[..at], tab_width).len() as i32;
        let (mark, marked) = match line.mark {
            (_, 0) => (0, 0),
            (start, len) => (column(start), column(start + len) - column(start)),
        };
        rows.push(DiffRow {
            kind: match line.kind {
                DiffLine::Context => DiffKind::Context,
                DiffLine::Added => DiffKind::Added,
                DiffLine::Removed => DiffKind::Removed,
                DiffLine::Note => DiffKind::Note,
            },
            h: LINE_H,
            old: number(line.old).into(),
            new: number(line.new).into(),
            text: expand_tabs(&line.text, tab_width).into(),
            mark,
            marked,
            ..of.clone()
        });
    }
}

/// The rows of the hunk picker: every file under its header, with how many
/// of its hunks are kept, then each hunk under its band, kept or not. The
/// hunk the cursor is on is marked.
pub(crate) fn pick_rows(pick: &HunkPick, cwd_prefix: &str, tab_width: usize) -> Vec<DiffRow> {
    let mut rows = Vec::new();
    for (index, file) in pick.files.iter().enumerate() {
        if !rows.is_empty() {
            rows.push(DiffRow {
                kind: DiffKind::Gap,
                h: GAP_H,
                ..Default::default()
            });
        }
        let kept = file.hunks.iter().filter(|hunk| hunk.selected).count();
        rows.push(DiffRow {
            kind: DiffKind::File,
            h: FILE_H,
            file: index as i32,
            text: name_first(&repo::cwd_relative_path(&file.path, cwd_prefix))
                .0
                .into(),
            dir: name_first(&repo::cwd_relative_path(&file.path, cwd_prefix))
                .1
                .into(),
            status: local_status(file.index_status, file.worktree_status),
            tally: format!("{kept} of {} kept", file.hunks.len()).into(),
            kept: kept == file.hunks.len(),
            mixed: kept > 0 && kept < file.hunks.len(),
            open: true,
            ..Default::default()
        });
        for (n, entry) in file.hunks.iter().enumerate() {
            let of_hunk = DiffRow {
                file: index as i32,
                hunk: n as i32,
                kept: entry.selected,
                cursor: (index, n) == (pick.current, pick.hunk),
                ..Default::default()
            };
            let text = raw_text::for_display(&entry.hunk.text);
            match diff::hunk_of(&text) {
                Some(hunk) => hunk_rows(&mut rows, &hunk, None, &of_hunk, tab_width),
                // What stands in for a whole file is a label, not a line
                // of it.
                None => rows.push(DiffRow {
                    kind: DiffKind::Band,
                    h: BAND_H,
                    old: text.trim().trim_matches(['(', ')']).into(),
                    ..of_hunk
                }),
            }
        }
    }
    rows
}

/// Where the hunk the cursor is on lies in the picker, and how high it is,
/// band and lines.
pub(crate) fn pick_spot(rows: &[DiffRow]) -> Option<(f32, f32)> {
    let band = |row: &DiffRow| row.cursor && row.kind == DiffKind::Band;
    let first = rows.iter().position(band)?;
    let y: f32 = rows[..first].iter().map(|row| row.h).sum();
    let of_it = rows[first..].iter().take_while(|row| row.cursor);
    Some((y, of_it.map(|row| row.h).sum()))
}

/// Where the header of the file at `file` lies in the picker.
pub(crate) fn pick_file_y(rows: &[DiffRow], file: usize) -> f32 {
    let header = |row: &&DiffRow| !(row.kind == DiffKind::File && row.file == file as i32);
    rows.iter().take_while(header).map(|row| row.h).sum()
}

/// Where each file of `rows` with lines under its header starts and ends:
/// its header stays in the pane while they scroll.
pub(crate) fn diff_heads(rows: &[DiffRow]) -> Vec<DiffHead> {
    let mut heads: Vec<DiffHead> = Vec::new();
    let mut within = false;
    let mut y = 0.0;
    for row in rows {
        match row.kind {
            DiffKind::File => {
                within = true;
                heads.push(DiffHead {
                    data: row.clone(),
                    top: y,
                    bottom: y,
                });
            }
            DiffKind::Gap => within = false,
            _ => {}
        }
        y += row.h;
        if let Some(head) = heads.last_mut().filter(|_| within) {
            head.bottom = y;
        }
    }
    heads.retain(|head| head.bottom - head.top > head.data.h);
    heads
}

/// How high a page of the diff viewer is at most.
const PAGE_H: f32 = 240.0;

/// `rows` in pages of one height, given first: each page holds the rows that
/// reach into it, placed down it. A list places its rows by their average
/// height, which says where one is only when all are as high. That height is
/// a whole number of pixels, which the list adds up exactly: with a fraction
/// of one it never settles where its rows are, and builds them again and
/// again. The last page ends less than a page below the last row.
pub(crate) fn diff_pages(rows: &[DiffRow]) -> (f32, Vec<Vec<DiffRow>>) {
    let total: f32 = rows.iter().map(|row| row.h).sum();
    if total <= 0.0 {
        return (0.0, Vec::new());
    }
    let count = (total / PAGE_H).ceil() as usize;
    let h = (total / count as f32).ceil();
    let mut pages = vec![Vec::new(); count];
    let mut top = 0.0;
    for row in rows {
        let first = ((top / h) as usize).min(count - 1);
        // A row ending where a page does is not in the next.
        let last = (((top + row.h) / h - 0.001).ceil() as usize).clamp(first + 1, count);
        for (page, held) in pages.iter_mut().enumerate().take(last).skip(first) {
            held.push(DiffRow {
                y: top - page as f32 * h,
                ..row.clone()
            });
        }
        top += row.h;
    }
    (h, pages)
}

/// The pages of `diff_pages` as the window takes them.
pub(crate) fn pages_of((h, pages): (f32, Vec<Vec<DiffRow>>)) -> ModelRc<DiffPage> {
    let pages = pages.into_iter().map(|rows| DiffPage {
        h,
        rows: model_of(rows),
    });
    model_of(pages.collect())
}

/// Give `model` the pages of `diff_pages`: each in place while their count
/// and their height hold, so a row unchanged is not drawn again; `replace`
/// installs a new model otherwise.
pub(crate) fn update_pages(
    model: &ModelRc<DiffPage>,
    (h, pages): (f32, Vec<Vec<DiffRow>>),
    replace: impl FnOnce(ModelRc<DiffPage>),
) {
    if model.row_count() != pages.len() || model.iter().any(|page| page.h != h) {
        return replace(pages_of((h, pages)));
    }
    for (i, rows) in pages.into_iter().enumerate() {
        if let Some(page) = model.row_data(i) {
            update_model(&page.rows, rows, |rows| {
                model.set_row_data(i, DiffPage { h, rows })
            });
        }
    }
}

/// How many characters the longest line of `rows` has: a header keeps to the
/// pane, whatever it holds.
pub(crate) fn diff_columns(rows: &[DiffRow]) -> i32 {
    let lines = rows
        .iter()
        .filter(|row| !matches!(row.kind, DiffKind::File | DiffKind::Band | DiffKind::Gap));
    longest(lines.map(|row| row.text.as_str()))
}

/// How many digits the largest line number of `rows` has; two at least.
pub(crate) fn diff_digits(rows: &[DiffRow]) -> i32 {
    let lines = (rows.iter()).filter(|row| !matches!(row.kind, DiffKind::File | DiffKind::Band));
    let digits = lines.map(|row| row.old.len().max(row.new.len())).max();
    digits.unwrap_or(0).max(2) as i32
}

/// How many characters the longest of `rows` has.
pub(crate) fn columns(rows: &[TextRow]) -> i32 {
    let failed = rows
        .iter()
        .filter(|row| row.kind == TextKind::FailedCommand);
    let marked = failed.map(|row| row.text.chars().count() + FAILED.len());
    let longest = longest(rows.iter().map(|row| row.text.as_str()));
    marked.fold(longest, |most, count| most.max(count as i32))
}

/// What `text.slint` writes after a command of the trace that failed.
const FAILED: &str = " FAILED";

fn longest<'a>(texts: impl Iterator<Item = &'a str>) -> i32 {
    let longest = texts.map(|text| text.chars().count()).max();
    i32::try_from(longest.unwrap_or(0)).unwrap_or(i32::MAX)
}

/// The context menu, a line between its groups.
pub(crate) fn menu(menu: &[Option<Entry>]) -> Vec<MenuEntry> {
    let line = MenuEntry {
        id: -1,
        ..Default::default()
    };
    let lines = menu
        .iter()
        .map(|entry| entry.as_ref().map_or(line.clone(), button));
    lines.collect()
}

/// The entry of `menu` the keys go to from `from` (-1 for none), down or up:
/// the next that can be picked, past lines and greyed entries, else `from`.
pub(crate) fn menu_step(menu: &[MenuEntry], from: i32, down: bool) -> i32 {
    let pickable = |&i: &usize| menu[i].id >= 0 && menu[i].enabled;
    let next = match usize::try_from(from) {
        Ok(from) if down => (from + 1..menu.len()).find(pickable),
        Ok(from) => (0..from.min(menu.len())).rev().find(pickable),
        Err(_) if down => (0..menu.len()).find(pickable),
        Err(_) => (0..menu.len()).rev().find(pickable),
    };
    next.and_then(|i| i32::try_from(i).ok()).unwrap_or(from)
}

/// The buttons of the inspector, or of the bar.
pub(crate) fn buttons(entries: &[Entry]) -> Vec<MenuEntry> {
    entries.iter().map(button).collect()
}

pub(crate) fn button(entry: &Entry) -> MenuEntry {
    MenuEntry {
        id: entry.cmd.id(),
        title: entry.title.into(),
        enabled: entry.enabled,
    }
}

pub(crate) fn tone(level: Level) -> Tone {
    match level {
        Level::Success => Tone::Success,
        Level::Warn => Tone::Warn,
        Level::Error => Tone::Error,
        Level::Plain => Tone::Plain,
    }
}

/// A message as the window words it: the CLI highlights what `msg` puts
/// between backticks, which the window has no highlight for.
pub(crate) fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('`') {
        let after = &rest[start + 1..];
        let Some(end) = after.find('`') else {
            break;
        };
        out.push_str(&rest[..start]);
        out.push_str(&after[..end]);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

/// Where a commit can go, as it is picked; `integration` names a loose
/// commit's destination.
fn destinations(dests: &[CommitDest], integration: &str) -> Vec<SharedString> {
    let labels = dests
        .iter()
        .map(|dest| forms::dest_label(dest, integration));
    labels.map(SharedString::from).collect()
}

/// What `form` asks, but for what its fields start with; `integration`
/// names a loose commit's destination.
pub(crate) fn dialog(form: &Form, integration: &str) -> Dialog {
    let destinations = destinations(&form.dests, integration);
    Dialog {
        title: form.title.as_str().into(),
        body: plain(&form.body).into(),
        detail: plain(&form.detail).into(),
        error: plain(&form.error).into(),
        input: match form.input {
            Input::None => DialogInput::None,
            Input::Line => DialogInput::Line,
            Input::Text => DialogInput::Text,
        },
        placeholder: form.placeholder.as_str().into(),
        choices: model_of(choices(form)),
        multi: form.multi,
        destinations: model_of(destinations),
        confirm: form.confirm.into(),
        cancellable: form.cancellable,
    }
}

pub(crate) fn choices(form: &Form) -> Vec<Choice> {
    let choices = form.choices.iter().map(|choice| Choice {
        text: choice.text.as_str().into(),
        heading: choice.heading,
        checked: choice.checked,
    });
    choices.collect()
}

/// What the hunk picker is for, and how many hunks it keeps.
pub(crate) fn picking(pick: &HunkPick) -> Picking {
    let (kept, all) = pick.kept();
    Picking {
        title: pick.title.as_str().into(),
        summary: format!("{kept} of {}", counted(all, "hunk")).into(),
        confirm: pick.confirm().into(),
        error: pick.error.as_str().into(),
    }
}

/// The files of the hunk picker, paths relative to `cwd_prefix`.
pub(crate) fn hunk_files(pick: &HunkPick, cwd_prefix: &str) -> Vec<HunkFile> {
    let files = pick.files.iter().map(|file| {
        let kept = file.hunks.iter().filter(|hunk| hunk.selected).count();
        let shown = repo::cwd_relative_path(&file.path, cwd_prefix);
        let (name, dir) = name_first(&shown);
        HunkFile {
            name: name.into(),
            dir: dir.into(),
            status: local_status(file.index_status, file.worktree_status),
            kept: format!("{kept}/{}", file.hunks.len()).into(),
            checked: kept == file.hunks.len(),
            mixed: kept > 0 && kept < file.hunks.len(),
        }
    });
    files.collect()
}

/// The log: each command's line, then what it said, a hint a line under
/// what it hints at.
pub(crate) fn log_rows(log: &[LogEntry]) -> Vec<TextRow> {
    let row = |text: String, kind| TextRow {
        text: text.into(),
        kind,
    };
    let mut rows = Vec::new();
    for entry in log {
        if !rows.is_empty() {
            rows.push(row(String::new(), TextKind::Context));
        }
        rows.push(row(format!("$ {}", entry.command), TextKind::Command));
        for (level, text) in &entry.lines {
            let (mark, kind) = match level {
                Level::Success => ("• ", TextKind::Success),
                Level::Warn => ("! ", TextKind::Warning),
                Level::Error => ("! ", TextKind::Failure),
                Level::Plain => ("", TextKind::Context),
            };
            for (n, line) in text.lines().enumerate() {
                let hint = n > 0 && !mark.is_empty();
                let (lead, kind) = if hint {
                    ("  › ", TextKind::Index)
                } else {
                    (mark, kind)
                };
                rows.push(row(format!("{lead}{}", plain(line)), kind));
            }
        }
    }
    if rows.is_empty() {
        rows.push(row("No command has run yet.".to_string(), TextKind::Index));
    }
    rows
}

/// The trace at `path`, holding `content`, as `loom trace` prints it.
pub(crate) fn trace_rows(path: &str, content: &str) -> Vec<TextRow> {
    let row = |text: &str, kind| TextRow {
        text: expand_tabs(text, TRACE_TAB).into(),
        kind,
    };
    let mut rows: Vec<TextRow> = trace_log::classify_log(content)
        .into_iter()
        .map(|line| match line {
            TraceLine::Blank => row("", TextKind::Context),
            TraceLine::Header(text) => row(text, TextKind::Command),
            TraceLine::Rule(text) | TraceLine::Content(text) => row(text, TextKind::Index),
            TraceLine::Command { text, failed: true } => row(text, TextKind::FailedCommand),
            TraceLine::Command { text, .. } => row(text, TextKind::HunkHeader),
            TraceLine::Stderr(text) => row(text, TextKind::Failure),
            TraceLine::Label(text) => row(text, TextKind::Warning),
        })
        .collect();
    rows.push(row("", TextKind::Context));
    rows.push(row(&format!("Log path: {path}"), TextKind::Context));
    rows
}

/// Spaces a tab of the trace shows as, as in the terminal `loom trace`
/// prints to: git lists paths after one.
const TRACE_TAB: usize = 8;

/// The window's inputs, by what they act on.
const HELP: &[(&str, &[(&str, &str)])] = &[
    (
        "Selection",
        &[
            ("Click", "Select a piece alone"),
            (
                "Click a chevron",
                "Open or close a card or a branch, selecting nothing",
            ),
            (
                "Ctrl+click",
                "Add a piece of the same class, or take it out",
            ),
            (
                "Shift+click",
                "Select from the piece last put on to this one",
            ),
            ("Up, Down", "Select the previous or next piece alone"),
            (
                "Left, Right",
                "Close or open a card or a branch; Left on a file selects its commit",
            ),
            (
                "Double click",
                "Open or close a card or a branch; stage a paused file",
            ),
            ("Esc", "Select nothing"),
        ],
    ),
    (
        "Commands",
        &[
            ("Right click", "The menu of the selection"),
            ("⋯", "That menu, from the inspector"),
            (
                "Buttons",
                "The bar's, the trunk's, the inspector's, and those over the local changes",
            ),
            (
                "Drag",
                "A piece onto another, as the one under the pointer says",
            ),
            (
                "Esc, right click",
                "Let a drag go, or end a pick by click, running nothing",
            ),
        ],
    ),
    (
        "Dialogs",
        &[
            ("Enter", "Confirm; a message takes Ctrl+Enter"),
            ("Esc", "Cancel"),
            ("Up, Down", "Pick the previous or next item of a list"),
            ("Space", "Tick the item, in a list of boxes"),
            ("Double click", "Pick an item of a list and confirm"),
        ],
    ),
    (
        "Hunk picker",
        &[
            ("Click a file", "Go to its hunks"),
            ("Up, Down", "Move to the previous or next hunk"),
            ("Space", "Keep the hunk, or leave it out; as a click on it"),
            (
                "F",
                "Keep every hunk of its file, or none; as the file's box",
            ),
            ("All, None", "Every hunk of every file"),
            ("Enter", "Confirm the pick"),
            ("Esc", "Cancel"),
        ],
    ),
    (
        "Window",
        &[
            ("F5", "Read the repository again"),
            ("F1, ?", "This help"),
            ("Log", "What each command run here said"),
            ("Trace", "What the last command ran of git"),
            ("About", "Which git-loom this is, and what it is made with"),
            (
                "Esc, Enter",
                "Close the log, the trace, the help or the about, as a click outside does",
            ),
            ("Tab", "Move the keyboard to the next button or field"),
            (
                "Up, Down, PgUp, PgDn",
                "Scroll the log, the trace or the help",
            ),
            ("Drag a divider", "Widen one pane and narrow the other"),
            (
                "Click a file of a diff",
                "Close it onto its header, or open it again",
            ),
            (
                "Drag the title bar",
                "Move the window; a double click maximizes or restores it",
            ),
            ("Drag an edge", "Resize the window"),
        ],
    ),
];

/// The help: each section's inputs under its name.
pub(crate) fn help_rows() -> Vec<TextRow> {
    let row = |text: String, kind| TextRow {
        text: text.into(),
        kind,
    };
    let inputs = HELP.iter().flat_map(|(_, inputs)| inputs.iter());
    let width = inputs
        .map(|(input, _)| input.chars().count())
        .max()
        .unwrap_or(0)
        + 2;
    let mut rows = Vec::new();
    for (section, inputs) in HELP {
        if !rows.is_empty() {
            rows.push(row(String::new(), TextKind::Context));
        }
        rows.push(row(section.to_string(), TextKind::Command));
        for (input, does) in *inputs {
            rows.push(row(format!("  {input:<width$}{does}"), TextKind::Context));
        }
    }
    rows
}

/// The about: which git-loom this is, as its manifest has it.
pub(crate) fn about_rows() -> Vec<TextRow> {
    let row = |text: String, kind| TextRow {
        text: text.into(),
        kind,
    };
    vec![
        row(
            format!("git-loom {}", env!("CARGO_PKG_VERSION")),
            TextKind::Command,
        ),
        row(
            format!("{} License", env!("CARGO_PKG_LICENSE")),
            TextKind::Context,
        ),
        row(env!("CARGO_PKG_HOMEPAGE").to_string(), TextKind::Link),
    ]
}

pub(crate) fn model_of<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    Rc::new(VecModel::from(items)).into()
}

/// Give `model` the rows `items`: in place when their count is unchanged, so
/// the window keeps what it drew each with; `replace` installs a new model
/// otherwise.
pub(crate) fn update_model<T: Clone + PartialEq + 'static>(
    model: &ModelRc<T>,
    items: Vec<T>,
    replace: impl FnOnce(ModelRc<T>),
) {
    if model.row_count() != items.len() {
        return replace(model_of(items));
    }
    for (i, item) in items.into_iter().enumerate() {
        if model.row_data(i).as_ref() != Some(&item) {
            model.set_row_data(i, item);
        }
    }
}

#[cfg(test)]
#[path = "model_test.rs"]
mod tests;
