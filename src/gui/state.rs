//! What the window shows of the repository, apart from the window: the tests
//! drive this, and none opens a window.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Instant;

use anyhow::Result;

use crate::core::graph;
use crate::core::layout::PaneLayout;
use crate::core::repo::{self, RemoteStatus};
use crate::core::trace_log;
use crate::core::ui::{Hint, Level};
use crate::gui::board::Board;
use crate::gui::drag::Drag;
use crate::gui::forms::{Draft, Form};
use crate::gui::hunks::Pick;
use crate::gui::recent::{self, Recent};
use crate::gui::repositories::{Refused, Repositories};
use crate::session;
use crate::session::action::{self, Action, LogEntry, Summary};
use crate::session::compare::{Comparisons, DiffView, Target};
use crate::session::diff_text::{self, diff_text};
use crate::session::paused::PausedOp;
use crate::session::snapshot::{Snapshot, load_snapshot};
use crate::session::tree::{self, Row, RowKind, SelectionClass};
use crate::session::watch::{AutoReload, Due, RepoStamp};
use crate::session::worker::{Ended, Event, Worker};
use crate::worktree;

/// What the inspector shows of one row.
pub(crate) struct Inspected<'a> {
    /// The key of the row and which diff of it this is, which tell the window
    /// when to build the lines of another diff.
    pub key: &'a str,
    pub title: String,
    /// The short ID of a card's commit, which its header shows beside the
    /// hash; empty for any other piece.
    pub id: String,
    pub diff: &'a str,
    /// Which diff of the row this is, for a row with a pushed version: the
    /// window offers the other.
    pub view: Option<DiffView>,
}

/// What a read of the repository follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Read {
    /// A command the window ran: a selection goes to the piece of the
    /// cursor, a pause shows from its first file.
    Command,
    /// `F5`: what is selected and still shown stays so, the paused file too.
    Asked,
    /// Auto-reload: as `F5`, but a new pause waits for the repository to hold
    /// still at it, and a failure is said once, in the status bar.
    Watched,
}

/// What is read over the window, apart from the panes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Reader {
    Log,
    /// The latest trace, as read when it opened, and where it is.
    Trace {
        path: String,
        content: String,
    },
    Help,
    /// What the window is and is made with (Spec 024).
    About,
}

/// A line of the status bar.
struct Notice {
    level: Level,
    text: String,
}

pub(crate) struct State {
    pub(super) snapshot: Snapshot,
    /// Set while an operation is paused.
    pub(super) paused: Option<PausedOp>,
    /// Context depth the tree is read with, as `loom status -n <N>` takes it.
    context: usize,
    /// The tree of the session: the local changes pane lists its local
    /// changes, the board places its branches and commits. The commits of a
    /// closed branch are not in it.
    pub(super) rows: Vec<Row>,
    /// Keys of the commit rows open onto their files, and the local changes',
    /// which the pane lists whole.
    expanded: HashSet<String>,
    /// Keys of the branch rows closed onto their name.
    collapsed: HashSet<String>,
    /// How many commits each branch row owns, in the tree or not.
    owned: HashMap<String, usize>,
    /// How many commits each branch whose remote is at another tip has that
    /// its remote does not, by name; none where it cannot be told.
    pub(super) unpushed: HashMap<String, usize>,
    /// The lines each local change adds and removes.
    pub(super) changed: LineCounts,
    /// Keys of the selected rows, all of one class (Spec 020): no command
    /// takes a mix.
    selected: HashSet<String>,
    /// Key of the row the selection was last put on, by a click, a `Ctrl`
    /// click that adds or an arrow key: `Shift` selects from it, and the
    /// arrow keys move from it.
    pub(super) cursor: Option<String>,
    /// The rows as the pieces of the board.
    board: Board,
    /// Each diff the inspector has shown, by [`Inspected::key`]: git is
    /// asked once.
    pub(super) diffs: HashMap<String, String>,
    /// Which diff the rows with a pushed version show.
    diff_view: DiffView,
    compare: Comparisons,
    /// How many times the repository was read: the diff of a row the
    /// inspector still shows may have changed with it.
    pub(super) reads: u64,
    /// The files closed in one diff, by its [`Inspected::key`] then their
    /// paths as the diff has them, and how many times one closed or opened.
    closed: (String, HashSet<String>),
    closes: u64,
    /// Spaces each tab of a diff shows as.
    tab_width: usize,
    /// The command running, and the log of those that ran.
    pub(super) worker: Worker,
    /// How the last command went, or what was refused since one started.
    notice: Option<Notice>,
    /// The question asked over the panes.
    pub(super) form: Option<Form>,
    pub(super) forms_opened: u64,
    /// What is read over the panes, if anything.
    reader: Option<Reader>,
    readers_opened: u64,
    /// Says when the repository or its working tree changed since the
    /// window last read it.
    pub(super) auto: AutoReload,
    /// Which read of the repository the open menu was made at.
    pub(super) menu_reads: Option<u64>,
    /// What the next commit's dialog starts from.
    pub(super) draft: Draft,
    /// That of each worktree the window left, by its canonical working tree:
    /// the start directory may spell it otherwise than git lists it.
    drafts: HashMap<PathBuf, Draft>,
    /// The hunks being read for a command, then picked over the window.
    pub(super) pick: Option<Pick>,
    pub(super) picks_opened: u64,
    /// The row the reload after a command selects: the branch it creates or
    /// renames.
    pub(super) next_cursor: Option<String>,
    /// Key of the row pressed in a selection of several, which it selects
    /// alone once let go undragged.
    pub(super) pressed: Option<String>,
    /// Which read of the repository the last press was at: a drag lifted
    /// after another may hold another piece.
    pub(super) pressed_reads: u64,
    pub(super) drag: Option<Drag>,
    /// The file of the paused operation selected, by path.
    pub(super) paused_path: Option<String>,
    /// The paused files the last two presses landed on, none for a press
    /// out of a pause: a double click stages a file only if both its clicks
    /// did, as a read between them may have put another under the second.
    pub(super) paused_presses: [Option<String>; 2],
    /// How the panes are arranged (Spec 024).
    layout: PaneLayout,
    /// The `--layout` flag, which wins over the config of every repository
    /// the window goes to.
    pub(super) flag: Option<PaneLayout>,
    /// The worktrees of the repository as last listed, in the order of
    /// `loom worktree list` (Spec 022).
    pub(super) worktrees: Vec<worktree::Entry>,
    /// The window is on no repository: its snapshot is a placeholder, and
    /// the list of repositories, never closed, holds the panes.
    pub(super) on_none: bool,
    /// The git directory the worktrees of the repository share, as
    /// [`recent::resolved`] spells it.
    pub(super) shared_dir: PathBuf,
    /// The repositories the window was on, of this run or another.
    pub(super) recent: Recent,
    /// The list of them, while it is shown.
    pub(super) repositories: Option<Repositories>,
}

impl State {
    /// The repository the process runs in, as it stands.
    #[cfg(test)]
    pub(crate) fn load() -> Result<State> {
        State::load_with(None, Recent::default())
    }

    /// [`State::load`] with the `--layout` flag, which wins over
    /// `loom.guiLayout`, and the list the repository goes in.
    pub(super) fn load_with(flag: Option<PaneLayout>, recent: Recent) -> Result<State> {
        let opened = session::open()?;
        let layout = flag.unwrap_or_else(|| repo::gui_layout(&opened.repo));
        let mut state = State::opened(opened, layout);
        state.flag = flag;
        state.recent = recent;
        state.remember();
        Ok(state)
    }

    /// The window on no repository, for the reason `refused` if any.
    pub(super) fn with_none(
        flag: Option<PaneLayout>,
        recent: Recent,
        refused: Option<Refused>,
    ) -> State {
        let nowhere = Snapshot::placeholder(PathBuf::new(), PathBuf::new());
        let stamp = (Vec::new(), None);
        let tab_width = diff_text::DEFAULT_TAB_WIDTH;
        let mut state = State::new(nowhere, None, 0, tab_width, stamp, flag.unwrap_or_default());
        // Those of a placeholder.
        state.rows.clear();
        state.board = Board::default();
        state.on_none = true;
        state.flag = flag;
        state.recent = recent;
        state.list_repositories();
        if let Some(list) = &mut state.repositories {
            list.refused = refused;
        }
        state
    }

    /// The session `opened`, as a window starts on it: its working tree
    /// watched, the worktrees of its repository listed.
    fn opened(opened: session::Opened, layout: PaneLayout) -> State {
        let tab_width = diff_text::tab_width(&opened.repo);
        let shared_dir = recent::resolved(opened.repo.commondir());
        let mut state = State::new(
            opened.snapshot,
            opened.paused,
            opened.context,
            tab_width,
            opened.stamp,
            layout,
        );
        if !state.auto.watch_tree(&state.snapshot.workdir) {
            state.say(
                Level::Warn,
                "The working tree is not watched: F5 reads it again",
            );
        }
        state.list_worktrees();
        state.shared_dir = shared_dir;
        state
    }

    /// Show the session `opened` in place of this one, as a window started
    /// on it would: only the window's own stays, its log, its list of
    /// repositories and the draft of each worktree it was on.
    pub(super) fn reopen(&mut self, opened: session::Opened, layout: PaneLayout) {
        let mut next = State::opened(opened, layout);
        next.flag = self.flag;
        next.recent = std::mem::take(&mut self.recent);
        std::mem::swap(&mut next.worker, &mut self.worker);
        next.drafts = std::mem::take(&mut self.drafts);
        let left = std::mem::replace(&mut self.draft, Draft::new());
        next.drafts
            .insert(worktree::canonical(&self.snapshot.workdir), left);
        let entered = worktree::canonical(&next.snapshot.workdir);
        if let Some(draft) = next.drafts.remove(&entered) {
            next.draft = draft;
        }
        // What the window tells one diff, dialog, reader or picker from the
        // next by.
        next.reads = self.reads + 1;
        next.closes = self.closes;
        next.forms_opened = self.forms_opened;
        next.readers_opened = self.readers_opened;
        next.picks_opened = self.picks_opened;
        *self = next;
        self.remember();
    }

    fn new(
        snapshot: Snapshot,
        paused: Option<PausedOp>,
        context: usize,
        tab_width: usize,
        stamp: RepoStamp,
        layout: PaneLayout,
    ) -> State {
        let auto = AutoReload::new(stamp, &snapshot.git_dir, Instant::now());
        let mut state = State {
            snapshot,
            paused,
            context,
            rows: Vec::new(),
            expanded: HashSet::from([tree::LOCAL_CHANGES_KEY.to_string()]),
            collapsed: HashSet::new(),
            owned: HashMap::new(),
            unpushed: HashMap::new(),
            changed: LineCounts::default(),
            selected: HashSet::new(),
            cursor: None,
            board: Board::default(),
            diffs: HashMap::new(),
            diff_view: DiffView::default(),
            compare: Comparisons::default(),
            reads: 0,
            closed: (String::new(), HashSet::new()),
            closes: 0,
            tab_width,
            worker: Worker::new("gui", hint_words),
            notice: None,
            form: None,
            forms_opened: 0,
            reader: None,
            readers_opened: 0,
            auto,
            menu_reads: None,
            draft: Draft::new(),
            drafts: HashMap::new(),
            pick: None,
            picks_opened: 0,
            next_cursor: None,
            pressed: None,
            pressed_reads: 0,
            drag: None,
            paused_path: None,
            paused_presses: Default::default(),
            layout,
            worktrees: Vec::new(),
            flag: None,
            on_none: false,
            shared_dir: PathBuf::new(),
            recent: Recent::default(),
            repositories: None,
        };
        state.select_first_paused();
        state.unpushed = unpushed(&state.snapshot);
        state.changed.follow(&state.snapshot);
        state.rebuild_rows();
        state
    }

    pub(crate) fn layout(&self) -> PaneLayout {
        self.layout
    }

    /// `Ctrl-L`: stack the panes or put them side by side, and save the
    /// choice; whether the layout changed. A failed save keeps the change and
    /// says so. Nothing happens under a dialog, a reader, the list of
    /// repositories or a drag; a running command and the hunk picker do not
    /// hold it.
    pub(crate) fn toggle_layout(&mut self) -> bool {
        let over = self.form.is_some() || self.reader.is_some() || self.repositories.is_some();
        if over || self.drag.is_some() {
            return false;
        }
        self.layout = self.layout.flipped();
        let saved = git2::Repository::open(&self.snapshot.workdir)
            .map_err(anyhow::Error::from)
            .and_then(|repo| repo::set_gui_layout(&repo, self.layout));
        if saved.is_err() {
            self.say(Level::Warn, "could not save loom.guiLayout");
        }
        true
    }

    /// The repository as the window's title names it: the directory of its
    /// working tree; empty while it is on none.
    pub(crate) fn repository(&self) -> String {
        let workdir = &self.snapshot.workdir;
        match workdir.file_name() {
            Some(name) => name.to_string_lossy().into_owned(),
            None => workdir.display().to_string(),
        }
    }

    /// What the window is open on: the integration branch, or the operation
    /// paused on it.
    pub(crate) fn heading(&self) -> String {
        match &self.paused {
            Some(paused) => paused.title(),
            None => self.integration_branch().to_string(),
        }
    }

    pub(crate) fn integration_branch(&self) -> &str {
        &self.snapshot.info.branch_name
    }

    /// How many commits the upstream has that the integration branch does
    /// not, as of the last fetch.
    pub(crate) fn upstream_ahead(&self) -> usize {
        let ahead = self.rows.iter().find_map(|row| match row.kind {
            RowKind::Upstream { commits_ahead, .. } => Some(commits_ahead),
            _ => None,
        });
        ahead.unwrap_or(0)
    }

    /// The directory the paths the window shows are relative to.
    pub(crate) fn cwd_prefix(&self) -> &str {
        &self.snapshot.cwd_prefix
    }

    pub(crate) fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// How many commits the branch `row` names owns.
    pub(crate) fn owned(&self, row: &Row) -> usize {
        self.owned.get(&row.key).copied().unwrap_or(0)
    }

    /// How many commits the branch `name` has that its remote does not,
    /// where that is told.
    pub(crate) fn unpushed(&self, name: &str) -> Option<usize> {
        self.unpushed.get(name).copied()
    }

    /// The lines the local change at `path` adds and removes: none of
    /// either where they are not counted.
    pub(crate) fn lines_changed(&self, path: &str) -> (usize, usize) {
        self.changed.lines.get(path).copied().unwrap_or_default()
    }

    pub(crate) fn board(&self) -> &Board {
        &self.board
    }

    pub(crate) fn is_selected(&self, row: &Row) -> bool {
        self.selected.contains(&row.key)
    }

    /// The selected rows, in tree order.
    pub(super) fn selection(&self) -> Vec<&Row> {
        self.rows
            .iter()
            .filter(|row| self.is_selected(row))
            .collect()
    }

    /// What the selected rows are: `None` with none selected, `Some(None)`
    /// for the upstream, which is of no class.
    fn selected_class(&self) -> Option<Option<SelectionClass>> {
        let selected = self.rows.iter().find(|row| self.is_selected(row));
        selected.map(Row::selection_class)
    }

    fn cursor_index(&self) -> Option<usize> {
        let key = self.cursor.as_ref()?;
        self.rows.iter().position(|row| row.key == *key)
    }

    /// The row the selection was last put on while it is selected and on
    /// the board, for the window to keep it in view.
    pub(crate) fn cursor_on_board(&self) -> Option<usize> {
        let cursor = self.cursor_index()?;
        let shown =
            self.is_selected(&self.rows[cursor]) && self.on_board().any(|row| row == cursor);
        shown.then_some(cursor)
    }

    /// Where the row the selection was last put on is among the files of the
    /// local changes pane while it is selected, or the paused file selected,
    /// for the window to keep it in view.
    pub(crate) fn cursor_change(&self) -> Option<usize> {
        if self.paused.is_some() {
            return self.paused_file();
        }
        let cursor = self.cursor_index()?;
        if !self.is_selected(&self.rows[cursor]) {
            return None;
        }
        self.local_files().position(|row| row == cursor)
    }

    /// The row heading the local changes pane, which stands for them all.
    /// None while an operation is paused, whose snapshot is a placeholder.
    pub(crate) fn local_changes(&self) -> Option<usize> {
        let header = self
            .rows
            .iter()
            .position(|row| matches!(row.kind, RowKind::LocalChanges { .. }));
        header.filter(|_| self.paused.is_none())
    }

    /// The rows of the files the local changes pane lists; none while an
    /// operation is paused.
    pub(crate) fn local_files(&self) -> impl Iterator<Item = usize> + '_ {
        let paused = self.paused.is_some();
        let rows = self.rows.iter().enumerate();
        let files =
            rows.filter(move |(_, row)| !paused && matches!(row.kind, RowKind::WorkingFile { .. }));
        files.map(|(index, _)| index)
    }

    /// The rows the local changes pane lists: its header, then each file.
    fn listed(&self) -> impl Iterator<Item = usize> + '_ {
        self.local_changes().into_iter().chain(self.local_files())
    }

    fn on_board(&self) -> impl Iterator<Item = usize> + '_ {
        self.board.rows()
    }

    /// The rows a click or a key can select: those the local changes pane
    /// lists, and those the board has a piece for.
    pub(super) fn selectable(&self) -> impl Iterator<Item = usize> + '_ {
        self.listed().chain(self.on_board())
    }

    pub(super) fn select_only(&mut self, index: usize) {
        let key = self.rows[index].key.clone();
        self.selected = HashSet::from([key.clone()]);
        self.cursor = Some(key);
    }

    /// `Ctrl` click: add the row to the selection or take it out. A row of
    /// another class than the selection's is left out.
    fn toggle_selected(&mut self, index: usize) {
        let row = &self.rows[index];
        let key = row.key.clone();
        if self.selected.remove(&key) {
            return;
        }
        if self
            .selected_class()
            .is_some_and(|class| class != row.selection_class())
        {
            return;
        }
        self.selected.insert(key.clone());
        self.cursor = Some(key);
    }

    /// `Shift` click: select from the row the selection was last put on to
    /// the one at `index`, keeping to the class of the first.
    fn extend_selection(&mut self, index: usize) {
        let class = |row: usize| self.rows[row].selection_class();
        let Some(from) = self.cursor_index().filter(|from| class(*from).is_some()) else {
            return self.select_only(index);
        };
        let (low, high) = (from.min(index), from.max(index));
        let between = self.rows[low..=high].iter();
        let of_its_class = between.filter(|row| row.selection_class() == class(from));
        self.selected = of_its_class.map(|row| row.key.clone()).collect();
    }

    /// A press on what stands for the row at `index`: a line of the local
    /// changes pane or a piece of the board. One of a selection of several
    /// waits to be let go: a drag takes them all. A drag still going on lost
    /// its release, which another button's took: it ends, running nothing.
    pub(crate) fn row_pressed(&mut self, index: usize, control: bool, shift: bool) {
        self.pressed = None;
        self.pressed_reads = self.reads;
        self.drag = None;
        let landed = self.paused_files().get(index).map(|file| file.path.clone());
        let [_, last] = std::mem::take(&mut self.paused_presses);
        self.paused_presses = [last, landed];
        // A line of the local changes pane stands for a paused file then.
        if self.paused.is_some() {
            return self.select_paused(index);
        }
        if !self.selectable().any(|row| row == index) {
            return;
        }
        let row = &self.rows[index];
        if control {
            self.toggle_selected(index);
        } else if shift {
            self.extend_selection(index);
        } else if self.is_selected(row) && self.selected.len() > 1 {
            self.pressed = Some(row.key.clone());
        } else {
            self.select_only(index);
        }
    }

    /// The press on the row at `index` was let go, with no drag.
    pub(crate) fn row_released(&mut self, index: usize) {
        let pressed = self.pressed.take();
        let row = self.rows.get(index);
        if row.is_some_and(|row| pressed.as_ref() == Some(&row.key)) {
            self.select_only(index);
        }
    }

    /// `↓` and `↑`: select the next row the panes show, or the previous one,
    /// alone; at either end, the one the selection was last put on.
    pub(crate) fn move_cursor(&mut self, down: bool) {
        if self.paused.is_some() {
            return self.move_paused(down);
        }
        let next = match (self.cursor_index(), down) {
            (Some(from), true) => self.selectable().filter(|row| *row > from).min(),
            (Some(from), false) => self.selectable().filter(|row| *row < from).max(),
            (None, true) => self.selectable().min(),
            (None, false) => self.selectable().max(),
        };
        if let Some(next) = next.or(self.cursor_index()) {
            self.select_only(next);
        }
    }

    /// `→`: open the row the selection was last put on.
    pub(crate) fn expand_cursor(&mut self) {
        if let Some(cursor) = self.cursor_index().filter(|i| !self.rows[*i].expanded) {
            self.row_toggled(cursor);
        }
    }

    /// `←`: close the row the selection was last put on, or go from a file
    /// up to its commit or to the local changes.
    pub(crate) fn collapse_cursor(&mut self) {
        let Some(cursor) = self.cursor_index() else {
            return;
        };
        let row = &self.rows[cursor];
        if row.expandable && row.expanded {
            return self.row_toggled(cursor);
        }
        if matches!(
            row.kind,
            RowKind::CommitFile { .. } | RowKind::WorkingFile { .. }
        ) && let Some(holder) = self.rows[..cursor].iter().rposition(|r| r.expandable)
        {
            self.select_only(holder);
        }
    }

    /// `Esc`: select nothing.
    pub(crate) fn clear_selection(&mut self) {
        self.selected.clear();
    }

    pub(crate) fn tab_width(&self) -> usize {
        self.tab_width
    }

    /// The row the inspector shows, its diff read from git the first time:
    /// the one the selection was last put on while it is selected, else the
    /// first selected one. A row with a pushed version shows the diff
    /// [`State::show_diff`] chose.
    pub(crate) fn inspected(&mut self) -> Option<Inspected<'_>> {
        if self.paused.is_some() {
            return self.inspected_paused();
        }
        let selected = |index: &usize| self.is_selected(&self.rows[*index]);
        let last_put_on = self.cursor_index().filter(selected);
        let index = last_put_on.or_else(|| (0..self.rows.len()).find(selected))?;
        let target = Target::of(&self.snapshot, &self.rows[index]);
        let view = target.as_ref().map(|_| self.diff_view);
        let remote = target.filter(|_| self.diff_view == DiffView::Remote);
        let row = &self.rows[index];
        let key = match remote {
            Some(_) => format!("remote:{}", row.key),
            None => row.key.clone(),
        };
        if !self.diffs.contains_key(&key) {
            let diff = match &remote {
                Some(target) => self.compare.text(&self.snapshot, row, target),
                None => diff_text(&self.snapshot, row),
            };
            self.diffs.insert(key.clone(), diff);
        }
        let id = match row.kind {
            RowKind::Commit { .. } => row.sid.clone(),
            _ => String::new(),
        };
        let (key, diff) = self.diffs.get_key_value(&key)?;
        Some(Inspected {
            key,
            title: self.title(row),
            id,
            diff,
            view,
        })
    }

    /// Show the rows with a pushed version against it, or in full again;
    /// not under what is over the panes, where `Tab` still reaches the switch.
    pub(crate) fn show_diff(&mut self, view: DiffView) {
        if !self.covered() {
            self.diff_view = view;
        }
    }

    /// Close the file at `path` in the diff `key`, an [`Inspected::key`], or
    /// open it again. Another diff starts with every file open.
    pub(crate) fn diff_file_toggled(&mut self, key: &str, path: &str) {
        if self.closed.0 != key {
            self.closed = (key.to_string(), HashSet::new());
        }
        if !self.closed.1.remove(path) {
            self.closed.1.insert(path.to_string());
        }
        self.closes += 1;
    }

    /// The paths of the files closed in the diff `key`.
    pub(crate) fn closed_files(&self, key: &str) -> HashSet<String> {
        match self.closed.0 == key {
            true => self.closed.1.clone(),
            false => HashSet::new(),
        }
    }

    /// How many times a file of a diff closed or opened: the window draws
    /// the diff again then.
    pub(crate) fn diff_closes(&self) -> u64 {
        self.closes
    }

    /// How the inspector names `row`.
    pub(super) fn title(&self, row: &Row) -> String {
        match &row.kind {
            RowKind::LocalChanges { .. } => "Local changes".to_string(),
            RowKind::WorkingFile { path, .. } => {
                repo::cwd_relative_path(path, &self.snapshot.cwd_prefix)
            }
            RowKind::BranchName { name, .. } => format!("Branch {name}"),
            RowKind::Commit { message, .. } => message.clone(),
            RowKind::CommitFile { path, oid, .. } => {
                let path = repo::cwd_relative_path(path, &self.snapshot.cwd_prefix);
                format!("{}  in {}", path, self.snapshot.ids.get_commit(*oid))
            }
            RowKind::Upstream { label, .. } => format!("Upstream {label}"),
            // No other row is shown to select.
            _ => String::new(),
        }
    }

    /// Open or close the row at `index`: a commit onto its files, a branch
    /// onto its name.
    pub(crate) fn row_toggled(&mut self, index: usize) {
        let Some(row) = self.rows.get(index).filter(|r| r.expandable) else {
            return;
        };
        let key = row.key.clone();
        match row.kind {
            RowKind::Commit { .. } => {
                if !self.expanded.remove(&key) {
                    self.expanded.insert(key);
                }
            }
            RowKind::BranchName { .. } if row.expanded => {
                self.collapsed.insert(key);
            }
            RowKind::BranchName { .. } => {
                // Any of the names over these commits may be what hides them.
                let is_name = |r: &&Row| matches!(r.kind, RowKind::BranchName { .. });
                let over = self.rows[..index].iter().rev().take_while(is_name);
                let under = self.rows[index..].iter().take_while(is_name);
                for name in over.chain(under) {
                    self.collapsed.remove(&name.key);
                }
            }
            _ => return,
        }
        self.rebuild_rows();
    }

    fn rebuild_rows(&mut self) {
        // The cursor's row and those above it, nearest first: where the
        // arrow keys go on from if that row goes.
        let above: Vec<String> = match self.cursor_index() {
            Some(cursor) => self.rows[..=cursor]
                .iter()
                .rev()
                .map(|row| row.key.clone())
                .collect(),
            None => Vec::new(),
        };
        let sections = self.snapshot.sections(None);
        let (ids, prefix) = (&self.snapshot.ids, &self.snapshot.cwd_prefix);
        self.rows = tree::build_rows(&sections, ids, prefix, &self.expanded);
        self.owned = close_branches(&mut self.rows, &self.collapsed);
        // A row that went away takes its selection with it.
        let present: HashSet<&str> = self.rows.iter().map(|row| row.key.as_str()).collect();
        self.selected.retain(|key| present.contains(key.as_str()));
        self.lay_out();
        let shown: HashSet<&str> = self
            .selectable()
            .map(|row| self.rows[row].key.as_str())
            .collect();
        let cursor = above.into_iter().find(|key| shown.contains(key.as_str()));
        self.cursor = cursor;
    }

    /// Put the rows on the board. A paused operation leaves it bare: its
    /// snapshot is a placeholder.
    fn lay_out(&mut self) {
        self.board = match self.paused {
            Some(_) => Board::default(),
            None => Board::layout(&self.rows),
        };
    }

    // ── Commands ──

    /// Whether a command runs, or the hunks of one are read: no other starts
    /// until it ends.
    pub(crate) fn busy(&self) -> bool {
        self.worker.running().is_some() || self.reading().is_some()
    }

    /// Whether the panes start nothing: while busy, while a dialog, a reader,
    /// the hunk picker or the list of repositories is over them, whose
    /// widgets `Tab` still reaches, and while pieces are dragged.
    pub(super) fn held(&self) -> bool {
        self.busy() || self.covered() || self.drag.as_ref().is_some_and(Drag::held)
    }

    /// Whether a dialog, a reader, the hunk picker, the list of repositories
    /// or a pick by click lies over the panes, leaving the bar bare.
    pub(super) fn covered(&self) -> bool {
        let over = self.form.is_some()
            || self.reader.is_some()
            || self.pick.is_some()
            || self.repositories.is_some();
        over || self.drag.as_ref().is_some_and(|drag| !drag.held())
    }

    /// What the status bar says: what was refused since the last command
    /// started, else the command running, else how the last one went.
    pub(crate) fn status(&self) -> (Level, String) {
        if let Some(notice) = &self.notice {
            return (notice.level, notice.text.clone());
        }
        if let Some(command) = self.reading() {
            return (Level::Plain, format!("{command} — reading the hunks"));
        }
        let Some(running) = self.worker.running() else {
            return (Level::Plain, String::new());
        };
        let text = match &running.spinner {
            Some(step) => format!("{} — {}", running.command, step),
            None => running.command.clone(),
        };
        (Level::Plain, text)
    }

    pub(super) fn say(&mut self, level: Level, text: impl Into<String>) {
        let text = text.into();
        self.notice = Some(Notice { level, text });
    }

    /// Forget what the status bar says: a command starts.
    pub(super) fn clear_notice(&mut self) {
        self.notice = None;
    }

    /// Run `action` on the worker: the window goes on, and asks what the
    /// command asks.
    pub(super) fn start(&mut self, action: Action) {
        if self.busy() {
            return;
        }
        let command = action::command_line(&action, |target| tree::short_id(&self.rows, target));
        self.clear_notice();
        // What the theme is for, a picker drawn in a terminal, no command
        // the window runs draws.
        let theme = graph::Theme::dark();
        let git_dir = &self.snapshot.git_dir;
        self.worker.start(action, command, git_dir, &theme);
    }

    /// Take in what the worker's threads sent; whether they sent anything.
    pub(super) fn take_requests(&mut self) -> bool {
        let mut changed = false;
        while let Some(event) = self.worker.poll() {
            match event {
                Event::Ask(ask) => self.open_form(Form::prompt(ask)),
                // Every message is typed in the window: no command it runs
                // opens an editor, which would find no terminal to take.
                Event::Suspend(ack) => {
                    let _ = ack.send(());
                }
                Event::Filed => {}
            }
            changed = true;
        }
        changed
    }

    /// Take in what the running command sent, and how it ended; whether
    /// anything shown changed.
    pub(crate) fn tick(&mut self) -> bool {
        let mut changed = self.take_requests();
        changed |= self.advance_pick();
        if let Some(ended) = self.worker.reap() {
            if ended != Ended::Done {
                self.next_cursor = None;
            }
            let committed = std::mem::take(&mut self.draft.running) && ended == Ended::Done;
            // What a command that failed did on the way is shown too. A
            // repository that cannot be read is said in place of how the
            // command went, which the log has.
            if ended == Ended::Cancelled || self.reload() {
                self.report(ended);
            }
            // A commit that paused goes through once its operation is
            // continued to the end; aborted, it keeps its message.
            match (committed, &self.paused) {
                (true, Some(_)) => self.draft.paused = true,
                (true, None) => {
                    self.draft.message.clear();
                    self.draft.paused = false;
                }
                (false, None) => self.draft.paused = false,
                (false, Some(_)) => {}
            }
            changed = true;
        }
        changed | self.watch_repo(Instant::now())
    }

    /// Read the repository again once it or its working tree changed since
    /// the window last read it; not while anything is over the panes or a
    /// command runs, the first check after them taking the change up.
    pub(super) fn watch_repo(&mut self, now: Instant) -> bool {
        if self.held() {
            return false;
        }
        let Some(due) = self.auto.due(now) else {
            return false;
        };
        // A file saved shows in the pane it changes, the last command's
        // outcome staying in the status bar.
        if self.reload_as(Read::Watched) && due == Due::Repo {
            self.list_worktrees();
            self.say(Level::Plain, "Reloaded: the repository changed");
        }
        true
    }

    /// `F5`: read the repository again, whatever changed.
    pub(crate) fn reload_asked(&mut self) {
        if !self.held() && self.reload_as(Read::Asked) {
            self.list_worktrees();
            self.say(Level::Plain, "Reloaded");
        }
    }

    /// Say how the command ended: in the status bar, and over everything
    /// when it failed.
    pub(super) fn report(&mut self, ended: Ended) {
        match ended {
            Ended::Done => {
                let (level, text) = match self.worker.summary() {
                    Summary::Done => (Level::Success, "Done".to_string()),
                    Summary::Warned(warning) => (Level::Warn, warning.to_string()),
                    Summary::Succeeded { last, more: 0 } => (Level::Success, last.to_string()),
                    Summary::Succeeded { last, more } => (
                        Level::Success,
                        format!("{last} (and {more} more in the log)"),
                    ),
                };
                self.say(level, text);
            }
            Ended::Cancelled => self.say(Level::Plain, "Cancelled"),
            Ended::Failed(text) => {
                self.say(Level::Error, text.lines().next().unwrap_or_default());
                // An open log already shows it, under what is being read.
                if self.reader != Some(Reader::Log) {
                    let entry = self.worker.log.last();
                    let command = entry.map_or("", |entry| entry.command.as_str());
                    self.open_form(Form::notice(command, &text));
                }
            }
        }
    }

    /// Read the repository again, as a command left it.
    pub(super) fn reload(&mut self) -> bool {
        self.reload_as(Read::Command)
    }

    /// Read the repository again after `read`. What is open stays open; the
    /// selection is as [`State::apply`] keeps it. False when the read was
    /// not shown, the window showing the repository as it was.
    pub(super) fn reload_as(&mut self, read: Read) -> bool {
        let workdir = self.snapshot.workdir.clone();
        let git_dir = self.snapshot.git_dir.clone();
        // Taken first: what changes during the read is seen at the next check.
        let stamp = self.auto.reading();
        if let Some(paused) = PausedOp::load(&workdir, &git_dir) {
            let anew = self.paused.as_ref().map(|op| &op.id) != Some(&paused.id);
            let now = Instant::now();
            if read == Read::Watched && anew && !self.auto.steady_pause(&stamp, now) {
                return false;
            }
            self.paused = Some(paused);
            match read {
                Read::Command => self.select_first_paused(),
                Read::Asked | Read::Watched => self.keep_paused_selection(anew),
            }
            self.apply(Snapshot::placeholder(workdir, git_dir), read);
            self.auto.loaded(stamp, Instant::now());
            return true;
        }
        match load_snapshot(self.context) {
            Ok(snapshot) => {
                self.paused = None;
                self.paused_path = None;
                self.apply(snapshot, read);
                self.auto.loaded(stamp, Instant::now());
                true
            }
            Err(e) => {
                self.next_cursor = None;
                let text = e.to_string();
                let told = self.auto.failed(&text);
                match read {
                    // Said once, and not over everything: the next check
                    // meets it again until the repository is readable.
                    Read::Watched if told => {
                        self.say(Level::Error, text.lines().next().unwrap_or_default());
                    }
                    Read::Watched => {}
                    Read::Command | Read::Asked => self.cannot_read(&text),
                }
                false
            }
        }
    }

    /// Say over everything that the repository could not be read: `text`.
    fn cannot_read(&mut self, text: &str) {
        self.say(Level::Error, text.lines().next().unwrap_or_default());
        self.open_form(Form::notice("", text));
    }

    /// Show `snapshot`, read after `read`. After a command, a selection goes
    /// to the row of the cursor, else to the one now in its place or the
    /// nearest above it, and a branch the command created or renamed is
    /// selected. After a read of the window's own, what is selected and
    /// still shown stays so, and nothing else is, the cursor moving only
    /// once its row is gone: a click on its way acts on nothing it was not
    /// aimed at.
    fn apply(&mut self, snapshot: Snapshot, read: Read) {
        let followed = self.next_cursor.take();
        let selecting = followed.is_some() || !self.selected.is_empty();
        let key = followed.or_else(|| self.cursor.clone());
        let place = self.cursor_index();
        let cursor = self.cursor.clone();
        let kept = std::mem::take(&mut self.selected);
        self.snapshot = snapshot;
        self.unpushed = unpushed(&self.snapshot);
        self.changed.follow(&self.snapshot);
        self.diffs.clear();
        self.reads += 1;
        self.rebuild_rows();
        if read != Read::Command {
            let shown: Vec<&String> = self.selectable().map(|i| &self.rows[i].key).collect();
            // The rows rebuilt put the cursor above a row gone: the
            // selection's first takes it then.
            let gone = !cursor.as_ref().is_some_and(|key| shown.contains(&key));
            let still: Vec<String> = shown
                .into_iter()
                .filter(|key| kept.contains(*key))
                .cloned()
                .collect();
            if gone && let Some(first) = still.first() {
                self.cursor = Some(first.clone());
            }
            self.selected = still.into_iter().collect();
            return;
        }
        if !selecting {
            return;
        }
        let shown: Vec<usize> = self.selectable().collect();
        let same = key.and_then(|key| shown.iter().copied().find(|i| self.rows[*i].key == key));
        let above = place.and_then(|place| shown.iter().copied().filter(|i| *i <= place).max());
        let first = shown.iter().copied().min();
        if let Some(index) = same.or(above).or(first) {
            self.select_only(index);
        }
    }

    /// How many times the repository was read since the window opened.
    pub(crate) fn reads(&self) -> u64 {
        self.reads
    }

    pub(crate) fn log(&self) -> &[LogEntry] {
        &self.worker.log
    }

    pub(crate) fn reader(&self) -> Option<&Reader> {
        self.reader.as_ref()
    }

    /// How many times a reader opened: the window builds its rows once each.
    pub(crate) fn readers_opened(&self) -> u64 {
        self.readers_opened
    }

    fn open_reader(&mut self, reader: Reader) {
        self.reader = Some(reader);
        self.readers_opened += 1;
    }

    pub(crate) fn open_log(&mut self) {
        self.open_reader(Reader::Log);
    }

    /// The latest trace, as `loom trace` prints it; a notice when there is
    /// none yet.
    pub(crate) fn open_trace(&mut self) {
        let Some(path) = trace_log::latest_log_path(&self.snapshot.git_dir) else {
            return self.say(Level::Plain, "No trace yet: run a command first");
        };
        match std::fs::read_to_string(&path) {
            Ok(content) => self.open_reader(Reader::Trace {
                // As `loom trace` prints it.
                path: path.display().to_string().replace('\\', "/"),
                content,
            }),
            Err(e) => self.say(Level::Error, format!("The trace cannot be read: {e}")),
        }
    }

    pub(crate) fn open_help(&mut self) {
        self.open_reader(Reader::Help);
    }

    pub(crate) fn open_about(&mut self) {
        self.open_reader(Reader::About);
    }

    pub(crate) fn close_reader(&mut self) {
        self.reader = None;
    }

    /// The window is asked to close: not while a command runs, whose git
    /// would be killed mid-way.
    pub(crate) fn may_close(&mut self) -> bool {
        if self.busy() {
            self.say(Level::Warn, "A command is running: wait for it to end");
        }
        !self.busy()
    }
}

/// What each branch of `snapshot` whose remote is at another tip has that
/// its remote does not, by name.
fn unpushed(snapshot: &Snapshot) -> HashMap<String, usize> {
    let Ok(repo) = git2::Repository::open(&snapshot.workdir) else {
        return HashMap::new();
    };
    let base = snapshot.info.upstream.merge_base_oid;
    let branches = snapshot.info.branches.iter();
    let apart = branches.filter(|branch| matches!(branch.remote, Some(RemoteStatus::Different)));
    let counted = apart.filter_map(|branch| {
        let count = repo::unpushed_commits(&repo, &branch.name, branch.tip_oid, base)?;
        Some((branch.name.clone(), count))
    });
    counted.collect()
}

/// The lines each local change adds and removes, by path: a tracked file's
/// against HEAD, an untracked one's own. A binary file, a folder, an untracked
/// symlink and an untracked file over 256 KB have none. They are kept from one
/// read of the repository to the next, which counts again only what differs or
/// could not be read: every read runs where the window draws.
#[derive(Default)]
pub(super) struct LineCounts {
    pub(super) lines: HashMap<String, (usize, usize)>,
    stamps: HashMap<String, Stamp>,
}

/// What a local change was when its lines were counted.
#[derive(PartialEq)]
struct Stamp {
    head: Option<git2::Oid>,
    status: (char, char),
    len: Option<u64>,
    modified: Option<std::time::SystemTime>,
}

impl LineCounts {
    /// Count the local changes of `snapshot` whose file, status or HEAD
    /// differs from when they were counted, and forget those that are gone.
    /// How many were counted.
    pub(super) fn follow(&mut self, snapshot: &Snapshot) -> usize {
        let repo = git2::Repository::open(&snapshot.workdir).ok();
        let head = repo.as_ref().and_then(|repo| repo.head().ok()?.target());
        let mut stamps = HashMap::new();
        let mut stale = Vec::new();
        for change in &snapshot.info.working_changes {
            let file = std::fs::metadata(snapshot.workdir.join(&change.path)).ok();
            let stamp = Stamp {
                head,
                status: (change.index, change.worktree),
                len: file.as_ref().map(|file| file.len()),
                modified: file.and_then(|file| file.modified().ok()),
            };
            if self.stamps.get(&change.path) != Some(&stamp) {
                self.lines.remove(&change.path);
                stale.push(change);
            }
            stamps.insert(change.path.clone(), stamp);
        }
        self.lines.retain(|path, _| stamps.contains_key(path));
        self.stamps = stamps;

        let untracked = |change: &&repo::FileChange| (change.index, change.worktree) == ('?', '?');
        let (untracked, tracked): (Vec<_>, Vec<_>) = stale.iter().copied().partition(untracked);
        for change in untracked {
            match untracked_lines(&snapshot.workdir.join(&change.path)) {
                Ok(Some(lines)) => {
                    self.lines.insert(change.path.clone(), (lines, 0));
                }
                Ok(None) => {}
                // Unstamped, it is counted again at the next read.
                Err(_) => {
                    self.stamps.remove(&change.path);
                }
            }
        }
        // Only these paths are read: the whole tree is not walked again.
        let mut only = git2::DiffOptions::new();
        // The index is left alone, as by `repo::status_options`.
        only.disable_pathspec_match(true).update_index(false);
        for change in &tracked {
            // Refused for a NUL alone, which no path of a status has.
            let _ = only.pathspec(&change.path);
        }
        let head = repo.as_ref().filter(|_| !tracked.is_empty());
        let head = head.and_then(|repo| Some((repo, repo.head().ok()?.peel_to_tree().ok()?)));
        let diff = head.and_then(|(repo, head)| {
            repo.diff_tree_to_workdir_with_index(Some(&head), Some(&mut only))
                .ok()
        });
        for index in 0..diff.as_ref().map_or(0, |diff| diff.deltas().len()) {
            // No patch for a binary file.
            let patch = diff
                .as_ref()
                .map(|diff| git2::Patch::from_diff(diff, index));
            let Some(Ok(Some(patch))) = patch else {
                continue;
            };
            let path = patch.delta().new_file().path();
            let path = path.and_then(|path| path.to_str());
            if let (Some(path), Ok((_, added, removed))) = (path, patch.line_stats()) {
                self.lines.insert(path.to_string(), (added, removed));
            }
        }
        stale.len()
    }
}

/// How many lines the untracked file at `path` has; none for a binary one,
/// one over 256 KB, or anything but a regular file: a folder, a symlink, a
/// FIFO, whose read would block. An error when it could not be read.
fn untracked_lines(path: &std::path::Path) -> std::io::Result<Option<usize>> {
    use std::io::Read as _;
    const MOST: u64 = 256 * 1024;
    if !std::fs::symlink_metadata(path)?.is_file() {
        return Ok(None);
    }
    let mut bytes = Vec::new();
    let file = std::fs::File::open(path)?;
    file.take(MOST + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MOST || bytes.contains(&0) {
        return Ok(None);
    }
    Ok(Some(String::from_utf8_lossy(&bytes).lines().count()))
}

/// How the window words what a command hints at.
fn hint_words(hint: Hint) -> &'static str {
    match hint {
        Hint::ForcePush => "pick Force push in its menu",
        Hint::Reload => "The window shows it as it is now",
        Hint::Repick => "Pick them again",
    }
}

/// Take the commits of the branches named in `collapsed` out of `rows`, and
/// mark each branch row open or closed, which only one owning commits can
/// be; returns how many each owns, by row key. Names at the same commit close
/// together.
fn close_branches(rows: &mut Vec<Row>, collapsed: &HashSet<String>) -> HashMap<String, usize> {
    let mut owned = HashMap::new();
    let mut kept: Vec<Row> = Vec::with_capacity(rows.len());
    // The names over the commits being read, as indices into `kept`.
    let mut names: Vec<usize> = Vec::new();
    let mut count = 0;
    let mut hidden = false;
    // The `None` after the last row settles the names still open.
    for row in rows.drain(..).map(Some).chain([None]) {
        let kind = row.as_ref().map(|r| &r.kind);
        if !names.is_empty()
            && matches!(
                kind,
                Some(RowKind::Commit { .. } | RowKind::CommitFile { .. })
            )
        {
            if matches!(kind, Some(RowKind::Commit { .. })) {
                count += 1;
            }
            if let Some(row) = row.filter(|_| !hidden) {
                kept.push(row);
            }
            continue;
        }
        let name = matches!(kind, Some(RowKind::BranchName { .. }));
        if !name || count > 0 {
            for i in names.drain(..) {
                kept[i].expandable = count > 0;
                kept[i].expanded = !hidden;
                owned.insert(kept[i].key.clone(), count);
            }
            count = 0;
            hidden = false;
        }
        let Some(row) = row else {
            break;
        };
        if name {
            hidden |= collapsed.contains(&row.key);
            names.push(kept.len());
        }
        kept.push(row);
    }
    *rows = kept;
    owned
}

#[cfg(test)]
#[path = "state_test.rs"]
pub(crate) mod tests;
