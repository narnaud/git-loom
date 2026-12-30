//! The local changes, the board and diff text as the window's models hold
//! them.

use std::collections::HashSet;
use std::rc::Rc;

use chrono::{DateTime, Local};
use slint::{Model, ModelRc, SharedString, VecModel};

use crate::core::graph::{self, FileGroup};
use crate::core::repo::{self, RemoteStatus};
use crate::core::trace_log::{self, TraceLine};
use crate::core::ui::Level;
use crate::git::raw_text;
use crate::gui::board::{self, Edge, PieceKind};
use crate::gui::commands::Entry;
use crate::gui::diff::{self, Change, Diff, Hunk, LineKind as DiffLine};
use crate::gui::drag::{Hit, Role, Zone};
use crate::gui::forms::{self, Form, Input};
use crate::gui::hunks::HunkPick;
use crate::gui::repositories::{Listed, Repositories};
use crate::gui::state::State;
use crate::gui::ui::{
    self, ChangeRow, Chip, Choice, Dialog, DialogInput, DiffHead, DiffKind, DiffRow, DragRole,
    FileStatus, HunkFile, LocalChanges, MenuEntry, Picking, Piece, PieceKind as Kind, Remote,
    RepositoryRow, TextKind, TextRow, Tone,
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
/// it.
fn onto(state: &State, index: usize) -> &'static str {
    let landing = state.drag().and_then(|drag| drag.landing.as_ref());
    match landing {
        Some((row, effect)) if *row == index && effect.zone() == Zone::On => effect.label(),
        _ => "",
    }
}

/// What the window found under the pointer of a drag: the piece standing
/// for `row`, -1 for none.
pub(crate) fn hit(row: i32, zone: ui::Zone, inside: bool) -> Option<Hit> {
    let zone = match zone {
        ui::Zone::Over => Zone::Over,
        ui::Zone::On => Zone::On,
        ui::Zone::Under => Zone::Under,
    };
    let row = usize::try_from(row).ok()?;
    Some(Hit { row, zone, inside })
}

/// The piece that says what a drag let go where the pointer is does, where
/// on it, and what. A commit going under a card another follows is said
/// over that one: the room between them is the lower card's.
fn landing(state: &State) -> Option<(usize, Zone, &'static str)> {
    let (row, effect) = state.drag()?.landing.as_ref()?;
    let pieces = &state.board().pieces;
    let at = pieces.iter().position(|piece| piece.row == Some(*row))?;
    let (at, zone) = match effect.zone() {
        Zone::Under if pieces[at].bottom == Edge::Inside => (at + 1, Zone::Over),
        zone => (at, zone),
    };
    Some((at, zone, effect.label()))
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

/// The pieces of the board, each with what it reads and the files it lists.
pub(crate) fn pieces(state: &State) -> Vec<(Piece, Vec<Chip>)> {
    let landing = landing(state);
    let pieces = state.board().pieces.iter().enumerate();
    let shown = pieces.map(|(index, placed)| {
        let mut piece = piece(placed, state);
        if let Some((_, zone, label)) = landing.filter(|(at, ..)| *at == index) {
            piece.landing = label.into();
            piece.zone = match zone {
                Zone::Over => ui::Zone::Over,
                Zone::On => ui::Zone::On,
                Zone::Under => ui::Zone::Under,
            };
        }
        let files = placed.files.iter().map(|file| chip(*file, state));
        (piece, files.collect())
    });
    shown.collect()
}

fn piece(placed: &board::Piece, state: &State) -> Piece {
    let color = |color: Option<usize>| color.map_or(-1, |color| color as i32);
    let edge = |edge: Edge| match edge {
        Edge::Inside => ui::Edge::Inside,
        Edge::Joint => ui::Edge::Joint,
        Edge::End => ui::Edge::End,
    };
    let mut out = Piece {
        kind: match placed.kind {
            PieceKind::Tip => Kind::Tip,
            PieceKind::Tag => Kind::Tag,
            PieceKind::Card => Kind::Card,
            PieceKind::Base => Kind::Base,
            PieceKind::Slot => Kind::Slot,
        },
        row: placed.row.map_or(-1, |index| index as i32),
        color: color(placed.color),
        above: color(placed.above),
        below: placed.below,
        woven: placed.woven,
        top: edge(placed.top),
        bottom: edge(placed.bottom),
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

/// A file an open card lists, at `index` of the tree.
fn chip(index: usize, state: &State) -> Chip {
    let row = &state.rows()[index];
    let mut out = Chip {
        row: index as i32,
        selected: state.is_selected(row),
        role: role(state.drag_role(row)),
        ..Default::default()
    };
    if let RowKind::CommitFile {
        path,
        index: status,
        ..
    } = &row.kind
    {
        out.status = local_status(*status, ' ');
        let shown = repo::cwd_relative_path(path, state.cwd_prefix());
        let (name, dir) = name_first(&shown);
        out.text = name.into();
        out.dir = dir.into();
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

/// The rows of the diff viewer for `diff`, each one line high: what leads it
/// line by line, then each file under its header, the hunks of those at the
/// `closed` paths left out. Paths are relative to `cwd_prefix`, each tab is
/// `tab_width` spaces.
pub(crate) fn diff_rows(
    diff: &Diff,
    id: &str,
    closed: &HashSet<String>,
    cwd_prefix: &str,
    tab_width: usize,
) -> Vec<DiffRow> {
    let row = |kind, text: &str| DiffRow {
        kind,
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
            rows.push(row(DiffKind::Gap, ""));
            rows.push(DiffRow {
                dim: true,
                ..row(DiffKind::Prose, &said.join(" · "))
            });
            if !commit.body.is_empty() {
                rows.push(row(DiffKind::Gap, ""));
            }
            for line in &commit.body {
                rows.push(row(DiffKind::Prose, line));
            }
            if !commit.rest.is_empty() {
                rows.push(row(DiffKind::Gap, ""));
            }
            for line in &commit.rest {
                rows.push(row(DiffKind::Text, line));
            }
        }
        None => {
            for line in &diff.lead {
                rows.push(row(DiffKind::Text, line));
            }
        }
    }
    for (index, file) in diff.files.iter().enumerate() {
        if !rows.is_empty() {
            rows.push(row(DiffKind::Gap, ""));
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
            ..row(DiffKind::File, name_first(&shown(&file.path)).0)
        });
        if !open {
            continue;
        }
        let of_file = DiffRow {
            file: index as i32,
            ..Default::default()
        };
        for hunk in &file.hunks {
            hunk_rows(&mut rows, hunk, file.change, &of_file, tab_width);
        }
    }
    rows
}

/// The band heading `hunk` and its lines, numbered, each as `of` but for
/// what it reads.
fn hunk_rows(rows: &mut Vec<DiffRow>, hunk: &Hunk, change: Change, of: &DiffRow, tab_width: usize) {
    let number = |at: Option<usize>| at.map_or(String::new(), |at| at.to_string());
    rows.push(DiffRow {
        kind: DiffKind::Band,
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
            old: number(line.old).into(),
            new: number(line.new).into(),
            text: expand_tabs(&line.text, tab_width).into(),
            mark,
            marked,
            ..of.clone()
        });
    }
}

/// The rows of the hunk picker as its hunks read: every file under its
/// header, then each hunk under its band. What the hunks of an open picker
/// read never changes; which are kept and the cursor do, and are
/// [`mark_pick`]'s.
pub(crate) fn pick_lines(pick: &HunkPick, cwd_prefix: &str, tab_width: usize) -> Vec<DiffRow> {
    let mut rows = Vec::new();
    for (index, file) in pick.files.iter().enumerate() {
        let change = Change::of_letters(file.index_status, file.worktree_status);
        if !rows.is_empty() {
            rows.push(DiffRow {
                kind: DiffKind::Gap,
                ..Default::default()
            });
        }
        rows.push(DiffRow {
            kind: DiffKind::File,
            file: index as i32,
            text: name_first(&repo::cwd_relative_path(&file.path, cwd_prefix))
                .0
                .into(),
            dir: name_first(&repo::cwd_relative_path(&file.path, cwd_prefix))
                .1
                .into(),
            status: local_status(file.index_status, file.worktree_status),
            open: true,
            ..Default::default()
        });
        for (n, entry) in file.hunks.iter().enumerate() {
            let of_hunk = DiffRow {
                file: index as i32,
                hunk: n as i32,
                ..Default::default()
            };
            let text = raw_text::for_display(&entry.hunk.text);
            match diff::hunk_of(&text) {
                Some(hunk) => hunk_rows(&mut rows, &hunk, change, &of_hunk, tab_width),
                // What stands in for a whole file is a label, not a line
                // of it.
                None => rows.push(DiffRow {
                    kind: DiffKind::Band,
                    old: text.trim().trim_matches(['(', ')']).into(),
                    ..of_hunk
                }),
            }
        }
    }
    rows
}

/// Mark `rows`, the [`pick_lines`] of `pick`, as it stands: which hunks
/// are kept, how many of each file's, and the hunk the cursor is on.
pub(crate) fn mark_pick(rows: &mut [DiffRow], pick: &HunkPick) {
    for row in rows {
        let (file, hunk) = (row.file as usize, row.hunk as usize);
        let Some(of) = pick.files.get(file) else {
            continue;
        };
        match row.kind {
            DiffKind::Gap => {}
            DiffKind::File => {
                let kept = of.hunks.iter().filter(|hunk| hunk.selected).count();
                row.tally = format!("{kept} of {} kept", of.hunks.len()).into();
                row.kept = kept == of.hunks.len();
                row.mixed = kept > 0 && kept < of.hunks.len();
            }
            _ => {
                row.kept = of.hunks.get(hunk).is_some_and(|entry| entry.selected);
                row.cursor = (file, hunk) == (pick.current, pick.hunk);
            }
        }
    }
}

/// The row the hunk the cursor is on starts at in the picker, and how many
/// it takes, band and lines.
pub(crate) fn pick_spot(rows: &[DiffRow]) -> Option<(usize, usize)> {
    let band = |row: &DiffRow| row.cursor && row.kind == DiffKind::Band;
    let first = rows.iter().position(band)?;
    let of_it = rows[first..].iter().take_while(|row| row.cursor);
    Some((first, of_it.count()))
}

/// The rows each file of `rows` with lines under its header takes, from its
/// header on: its header stays in the pane while they scroll.
pub(crate) fn diff_heads(rows: &[DiffRow]) -> Vec<DiffHead> {
    let mut heads: Vec<DiffHead> = Vec::new();
    let mut within = false;
    for (at, row) in rows.iter().enumerate() {
        match row.kind {
            DiffKind::File => {
                within = true;
                heads.push(DiffHead {
                    data: row.clone(),
                    top: at as i32,
                    bottom: at as i32,
                });
            }
            DiffKind::Gap => within = false,
            _ => {}
        }
        if let Some(head) = heads.last_mut().filter(|_| within) {
            head.bottom = at as i32 + 1;
        }
    }
    heads.retain(|head| head.bottom - head.top > 1);
    heads
}

/// The row of the header of the file at `file` in the picker.
pub(crate) fn pick_file_row(rows: &[DiffRow], file: usize) -> usize {
    let header = |row: &DiffRow| row.kind == DiffKind::File && row.file == file as i32;
    rows.iter().position(header).unwrap_or(0)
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
        checked: false,
    }
}

/// The bar's menu: each worktree by its place in it, the one the window is
/// on checked.
pub(crate) fn worktrees(state: &State) -> Vec<MenuEntry> {
    let entry = |(index, (name, current)): (usize, (String, bool))| MenuEntry {
        id: index as i32,
        title: name.into(),
        enabled: true,
        checked: current,
    };
    state.worktrees().enumerate().map(entry).collect()
}

/// The list of repositories, as it reads at `now`.
pub(crate) fn repositories(list: &Repositories, now: DateTime<Local>) -> Vec<RepositoryRow> {
    let row = |listed: &Listed| {
        let (name, dir) = listed.names();
        RepositoryRow {
            name: name.into(),
            dir: dir.into(),
            when: match listed.here {
                true => "open here".into(),
                false => opened(listed.entry.opened, now).into(),
            },
            here: listed.here,
        }
    };
    list.entries.iter().map(row).collect()
}

/// How many days before `now` it was at `seconds` since the epoch.
fn opened(seconds: i64, now: DateTime<Local>) -> String {
    let Some(then) = DateTime::from_timestamp(seconds, 0) else {
        return String::new();
    };
    let then = then.with_timezone(&now.timezone());
    match (now.date_naive() - then.date_naive()).num_days() {
        ..=0 => "today".to_string(),
        1 => "yesterday".to_string(),
        days => format!("{days} days ago"),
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
            ("Ctrl-L", "Stack the panes, or put them side by side"),
            (
                "Ctrl-O",
                "Open another repository, as the button starting the bar",
            ),
            ("Worktree", "Go to another one, from its name in the bar"),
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
                "Drag the title bar",
                "Move the window; a double click maximizes or restores it",
            ),
            ("Drag an edge", "Resize the window"),
            (
                "Click a file of a diff",
                "Close it onto its header, or open it again",
            ),
            (
                "Full, Remote",
                "A branch, its commits and their files in full, or what changed since the push",
            ),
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

/// [`update_model`] for the pieces of the board, the files of each in a
/// model of their own: one of as many files is kept, so a file pressed
/// keeps the pointer.
pub(crate) fn update_pieces(
    model: &ModelRc<Piece>,
    pieces: Vec<(Piece, Vec<Chip>)>,
    replace: impl FnOnce(ModelRc<Piece>),
) {
    if model.row_count() != pieces.len() {
        let pieces = pieces.into_iter().map(|(piece, files)| Piece {
            files: model_of(files),
            ..piece
        });
        return replace(model_of(pieces.collect()));
    }
    for (i, (mut piece, files)) in pieces.into_iter().enumerate() {
        let Some(shown) = model.row_data(i) else {
            continue;
        };
        piece.files = shown.files.clone();
        update_model(&shown.files, files, |files| piece.files = files);
        if piece != shown {
            model.set_row_data(i, piece);
        }
    }
}

#[cfg(test)]
#[path = "model_test.rs"]
mod tests;
