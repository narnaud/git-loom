//! The window: its callbacks change the [`State`], and what the state then
//! shows is copied onto its properties.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use anyhow::Result;
use slint::platform::Key;
use slint::{CloseRequestResponse, ComponentHandle, LogicalSize, SharedString, Timer, TimerMode};

use crate::core::layout::PaneLayout;
use crate::gui::commands::Cmd;
use crate::gui::diff::{self, Diff};
use crate::gui::hunks::HunkPick;
use crate::gui::model::{self, model_of, update_model, update_pieces};
use crate::gui::state::{Reader, State};
use crate::gui::ui::{AppWindow, DiffRow, Theme};
use crate::session::compare::DiffView;

/// How often what the running command sent is taken in.
const TICK: Duration = Duration::from_millis(100);

/// The monospace family of short IDs.
fn mono_family() -> &'static str {
    if cfg!(windows) {
        "Consolas"
    } else if cfg!(target_os = "macos") {
        "Menlo"
    } else {
        "DejaVu Sans Mono"
    }
}

/// Show the window on `state`, until it is closed.
pub(super) fn run(state: State) -> Result<()> {
    let window = AppWindow::new()?;
    window
        .global::<Theme>()
        .set_mono_family(mono_family().into());
    window.set_start_stacked(state.layout() == PaneLayout::Stacked);
    let gui = Gui::new(&window, state);
    gui.connect(&window);
    gui.sync();
    let timer = Timer::default();
    let ticking = gui.clone();
    timer.start(TimerMode::Repeated, TICK, move || {
        let changed = ticking.state.borrow_mut().tick();
        if changed {
            ticking.sync();
        }
    });
    #[cfg(windows)]
    round_corners(&window);
    window.run()?;
    Ok(())
}

/// Have Windows 11 round the corners of the window, which then has the
/// system's edge and shadow (Spec 024); Windows 10 cannot, and the window
/// draws its own edge.
#[cfg(windows)]
fn round_corners(window: &AppWindow) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWCP_ROUND: u32 = 2;
    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(hwnd: isize, attribute: u32, value: *const u32, size: u32) -> i32;
    }
    // Its HWND exists once the event loop runs.
    let shown = window.as_weak();
    let _ = slint::invoke_from_event_loop(move || {
        let Some(window) = shown.upgrade() else {
            return;
        };
        let handle = window.window().window_handle();
        let Ok(RawWindowHandle::Win32(win32)) = handle.window_handle().map(|h| h.as_raw()) else {
            return;
        };
        // SAFETY: the window is this process's own and alive, and the
        // attribute reads the one u32 it is given.
        let status = unsafe {
            DwmSetWindowAttribute(
                win32.hwnd.get(),
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &DWMWCP_ROUND,
                size_of::<u32>() as u32,
            )
        };
        window.set_system_edge(status == 0);
    });
}

struct Gui {
    window: slint::Weak<AppWindow>,
    state: RefCell<State>,
    /// The diff the window holds the rows of: they are built when the
    /// inspector turns to another diff, the repository is read again or a
    /// file of the diff closes, not at each sync.
    shown_diff: RefCell<Option<Shown>>,
    /// How many forms the window was given: each is filled in once.
    shown_form: Cell<u64>,
    /// Which picker the window shows the hunks of, and the rows they read,
    /// built as it opens: another starts at its top.
    shown_hunks: RefCell<(u64, Vec<DiffRow>)>,
    /// Which reader the window holds the rows of, and how many entries the
    /// log had then and lines its last: they are built as it opens, and as
    /// the log grows under it.
    shown_reader: Cell<(u64, usize, usize)>,
    /// The system's dialog picking a folder is open: no second one opens.
    asking: Cell<bool>,
    /// What had the keyboard at the last sync: it goes to whatever is on top
    /// once that is something else.
    top: Cell<Top>,
}

/// The diff `key`, an [`Inspected::key`](crate::gui::state::Inspected), as
/// read when the repository had been read `reads` times.
struct Shown {
    reads: u64,
    key: String,
    /// The short ID its header shows, a card's.
    id: String,
    diff: Diff,
    /// How many times a file had closed or opened when its rows were built;
    /// none yet for a diff just read.
    drawn: Option<u64>,
}

/// What has the keyboard: the panes, or the topmost of what is over them.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Top {
    Panes,
    Repositories,
    Reader,
    Picker,
    Dialog,
}

impl Gui {
    /// The glue between `window` and `state`, before [`Gui::connect`] and a
    /// first [`Gui::sync`].
    fn new(window: &AppWindow, state: State) -> Rc<Self> {
        Rc::new(Gui {
            window: window.as_weak(),
            state: RefCell::new(state),
            shown_diff: RefCell::new(None),
            shown_form: Cell::new(0),
            shown_hunks: RefCell::new((0, Vec::new())),
            shown_reader: Cell::new((0, 0, 0)),
            asking: Cell::new(false),
            top: Cell::new(Top::Panes),
        })
    }

    /// Route the window's callbacks to the state, each followed by a sync.
    fn connect(self: &Rc<Self>, window: &AppWindow) {
        let gui = self.clone();
        window.on_board_toggled(move |row| {
            if let Ok(row) = usize::try_from(row) {
                gui.update(|state| state.row_toggled(row));
            }
        });
        let gui = self.clone();
        window.on_row_pressed(move |row, control, shift| {
            if let Ok(row) = usize::try_from(row) {
                gui.update(|state| state.row_pressed(row, control, shift));
            }
        });
        let shown = window.as_weak();
        window.on_menu_step(move |from, down| {
            let menu = shown.upgrade().map(|window| window.get_menu());
            let entries: Vec<_> = menu.iter().flat_map(slint::Model::iter).collect();
            model::menu_step(&entries, from, down)
        });
        let gui = self.clone();
        window.on_row_menu(move |row, x, y| {
            if let Ok(row) = usize::try_from(row) {
                gui.menu(row, x, y);
            }
        });
        let gui = self.clone();
        window.on_selection_menu(move |x, y| {
            let opens = gui.state.borrow_mut().selection_menu();
            gui.show_menu(opens, x, y);
        });
        let gui = self.clone();
        window.on_worktree_menu(move |x, y| gui.worktree_menu(x, y));
        let gui = self.clone();
        window.on_worktree_picked(move |index| {
            if let Ok(index) = usize::try_from(index) {
                gui.go(|state| state.worktree_picked(index));
            }
        });
        let gui = self.clone();
        window.on_repositories_asked(move || gui.update(State::open_repositories));
        let gui = self.clone();
        window.on_repositories_closed(move || gui.update(State::close_repositories));
        let gui = self.clone();
        window.on_repository_picked(move |index| {
            if let Ok(index) = usize::try_from(index) {
                gui.go(|state| state.repository_picked(index));
            }
        });
        let gui = self.clone();
        window.on_repository_removed(move |index| {
            if let Ok(index) = usize::try_from(index) {
                gui.update(|state| state.repository_removed(index));
            }
        });
        let gui = self.clone();
        window.on_repository_moved(move |down| gui.update(|state| state.repository_moved(down)));
        let gui = self.clone();
        window.on_folder_asked(move || gui.ask_folder());
        let gui = self.clone();
        window.on_row_double_clicked(move |row| {
            if let Ok(row) = usize::try_from(row) {
                gui.update(|state| state.paused_file_activated(row));
            }
        });
        let gui = self.clone();
        window.on_row_released(move |row| {
            if let Ok(row) = usize::try_from(row) {
                gui.update(|state| state.row_released(row));
            }
        });
        let gui = self.clone();
        window.on_drag_lifted(move |row| {
            if let Ok(row) = usize::try_from(row) {
                gui.update(|state| {
                    state.drag_started(row);
                });
            }
        });
        let gui = self.clone();
        window.on_drag_over(move |row, zone, inside| {
            let hit = model::hit(row, zone, inside);
            gui.update_drag(|state| state.dragged_over(hit));
        });
        let gui = self.clone();
        window.on_drag_dropped(move || gui.update(State::drag_dropped));
        let gui = self.clone();
        window.on_drag_cancelled(move || gui.update(State::drag_cancelled));
        let gui = self.clone();
        window.on_target_clicked(move || gui.update(State::target_clicked));
        let gui = self.clone();
        window.on_key_pressed(move |text, control| gui.key(&text, control));
        let gui = self.clone();
        window.on_command(move |id| {
            if let Some(cmd) = Cmd::from_id(id) {
                gui.update(|state| state.command(cmd));
            }
        });
        let gui = self.clone();
        window.on_trunk_command(move |id| {
            if let Some(cmd) = Cmd::from_id(id) {
                gui.update(|state| state.trunk_command(cmd));
            }
        });
        let gui = self.clone();
        window.on_pane_command(move |id| {
            if let Some(cmd) = Cmd::from_id(id) {
                gui.update(|state| state.pane_command(cmd));
            }
        });
        let gui = self.clone();
        window.on_menu_picked(move |id| {
            if let Some(cmd) = Cmd::from_id(id) {
                gui.update(|state| state.menu_picked(cmd));
            }
        });
        let gui = self.clone();
        window.on_diff_file_toggled(move |file| {
            let named = {
                let shown = gui.shown_diff.borrow();
                let file = usize::try_from(file).ok();
                let of = |shown: &Shown| {
                    let file = shown.diff.files.get(file?)?;
                    Some((shown.key.clone(), file.path.clone()))
                };
                shown.as_ref().and_then(of)
            };
            if let Some((key, path)) = named {
                gui.update(|state| state.diff_file_toggled(&key, &path));
            }
        });
        let gui = self.clone();
        window.on_diff_view_picked(move |remote| {
            let view = match remote {
                true => DiffView::Remote,
                false => DiffView::Full,
            };
            gui.update(|state| state.show_diff(view));
        });
        let gui = self.clone();
        window.on_dialog_accepted(move |text, choice, dest| {
            let choice = usize::try_from(choice).ok();
            // None picked is refused, as one out of the list.
            let dest = usize::try_from(dest).unwrap_or(usize::MAX);
            gui.update(|state| state.form_accepted(&text, choice, dest));
        });
        let gui = self.clone();
        window.on_dialog_cancelled(move || gui.update(State::form_cancelled));
        let gui = self.clone();
        window.on_dialog_toggled(move |index| {
            if let Ok(index) = usize::try_from(index) {
                gui.update(|state| state.form_toggled(index));
            }
        });
        let gui = self.clone();
        window.on_log_opened(move || gui.update(State::open_log));
        let gui = self.clone();
        window.on_reader_closed(move || gui.update(State::close_reader));
        let gui = self.clone();
        window.on_trace_opened(move || gui.update(State::open_trace));
        let gui = self.clone();
        window.on_about_opened(move || gui.update(State::open_about));
        let gui = self.clone();
        window.on_hunk_file_picked(move |index| {
            if let Ok(index) = usize::try_from(index) {
                gui.update(|state| state.hunk_file_picked(index));
                gui.show_cursor_hunk(true);
            }
        });
        let gui = self.clone();
        window.on_hunk_file_toggled(move |index| {
            if let Ok(index) = usize::try_from(index) {
                gui.update(|state| state.hunk_file_toggled(index));
            }
        });
        let gui = self.clone();
        window.on_hunk_clicked(move |file, hunk| {
            if let (Ok(file), Ok(hunk)) = (usize::try_from(file), usize::try_from(hunk)) {
                gui.update(|state| state.hunk_clicked(file, hunk));
            }
        });
        let gui = self.clone();
        window.on_hunk_cursor_moved(move |down| {
            gui.update(|state| state.hunk_cursor_moved(down));
            gui.show_cursor_hunk(false);
        });
        let gui = self.clone();
        window.on_hunk_cursor_toggled(move || gui.update(State::hunk_cursor_toggled));
        let gui = self.clone();
        window.on_hunk_cursor_file_toggled(move || gui.update(State::hunk_cursor_file_toggled));
        let gui = self.clone();
        window.on_hunks_kept(move |keep| gui.update(|state| state.hunks_kept(keep)));
        let gui = self.clone();
        window.on_hunks_confirmed(move || gui.update(State::hunks_confirmed));
        let gui = self.clone();
        window.on_hunks_cancelled(move || gui.update(State::hunks_cancelled));
        let gui = self.clone();
        window.on_layout_toggled(move || gui.toggle_layout());
        let gui = self.clone();
        window.window().on_close_requested(move || {
            let closes = gui.state.borrow_mut().may_close();
            gui.sync();
            match closes {
                true => CloseRequestResponse::HideWindow,
                false => CloseRequestResponse::KeepWindowShown,
            }
        });
    }

    /// The right button on what stands for the row at `index`, at `x`, `y`
    /// of the window: its menu opens there.
    fn menu(&self, index: usize, x: f32, y: f32) {
        let opens = self.state.borrow_mut().row_menu(index);
        self.show_menu(opens, x, y);
    }

    /// The menu of the selection at `x`, `y` of the window, if it `opens`.
    fn show_menu(&self, opens: bool, x: f32, y: f32) {
        self.sync();
        if let (true, Some(window)) = (opens, self.window.upgrade()) {
            let menu = model::menu(&self.state.borrow().menu());
            window.set_menu(model_of(menu));
            window.invoke_show_menu(x, y, false);
        }
    }

    /// The bar's menu of the worktrees at `x`, `y` of the window.
    fn worktree_menu(&self, x: f32, y: f32) {
        let opens = self.state.borrow_mut().worktree_menu();
        self.sync();
        if let (true, Some(window)) = (opens, self.window.upgrade()) {
            let menu = model::worktrees(&self.state.borrow());
            window.set_menu(model_of(menu));
            window.invoke_show_menu(x, y, true);
        }
    }

    /// Go to another worktree or repository, if `to` does: it shows from the
    /// top of its panes.
    fn go(&self, to: impl FnOnce(&mut State) -> bool) {
        let layout = self.state.borrow().layout();
        let went = to(&mut self.state.borrow_mut());
        self.sync();
        if let (true, Some(window)) = (went, self.window.upgrade()) {
            window.invoke_panes_to_top();
            if self.state.borrow().layout() != layout {
                grow(&window);
            }
        }
    }

    /// Have the system ask for the folder of a repository, then go to it.
    fn ask_folder(self: &Rc<Self>) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        if self.asking.replace(true) {
            return;
        }
        let dialog = rfd::AsyncFileDialog::new()
            .set_title("Open the folder of a git repository")
            .set_parent(&window.window().window_handle());
        let gui = self.clone();
        // Awaited, not blocked on: the window draws under the dialog.
        let asked = slint::spawn_local(async move {
            let folder = dialog.pick_folder().await;
            gui.asking.set(false);
            if let Some(folder) = folder {
                gui.go(|state| state.folder_picked(folder.path()));
            }
        });
        if asked.is_err() {
            self.asking.set(false);
        }
    }

    /// A key pressed over the panes; false when it is not one of theirs, or
    /// something is over them.
    fn key(&self, text: &str, control: bool) -> bool {
        let dragging = self.state.borrow().drag().is_some();
        let layout = self.state.borrow().layout();
        let over = {
            let state = self.state.borrow();
            state.form().is_some()
                || state.reader().is_some()
                || state.hunk_pick().is_some()
                || state.repositories().is_some()
        };
        let handled = !over && key_pressed(&mut self.state.borrow_mut(), text, control);
        if handled && let Some(window) = self.window.upgrade() {
            self.sync();
            if self.state.borrow().layout() != layout {
                grow(&window);
            }
            // A drag takes every key, none moving the selection.
            if dragging {
                return true;
            }
            // Where a key put the selection may be out of view.
            let state = self.state.borrow();
            if let Some(index) = state.cursor_change() {
                window.invoke_reveal_in_changes(index as i32);
            }
            if let Some(row) = state.cursor_on_board() {
                window.invoke_reveal_on_board(row as i32);
            }
        }
        handled
    }

    /// `Ctrl-L` from the hunk picker, whose own keys the panes never see.
    fn toggle_layout(&self) {
        let changed = self.state.borrow_mut().toggle_layout();
        self.sync();
        if changed && let Some(window) = self.window.upgrade() {
            grow(&window);
        }
    }

    fn update(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.state.borrow_mut());
        self.sync();
    }

    /// [`Gui::update`] for a pointer moving in a drag, which changes only
    /// what [`sync_drag`] copies: the menus, each made of the selection
    /// anew, are left as they are.
    fn update_drag(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.state.borrow_mut());
        if let Some(window) = self.window.upgrade() {
            sync_drag(&window, &self.state.borrow());
        }
    }

    /// Copy what the state shows onto the window.
    fn sync(&self) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let mut state = self.state.borrow_mut();
        window.set_start(state.on_none());
        window.set_repository(state.repository().into());
        window.set_heading(state.heading().into());
        window.set_worktrees(state.has_worktrees());
        window.set_worktrees_offered(state.offers_worktrees());
        window.set_upstream_ahead(i32::try_from(state.upstream_ahead()).unwrap_or(i32::MAX));
        window.set_update(model::button(&state.update_button()));
        let trunk = model::buttons(&state.trunk());
        update_model(&window.get_trunk_buttons(), trunk, |trunk| {
            window.set_trunk_buttons(trunk)
        });
        let buttons = model::buttons(&state.pane_buttons());
        update_model(&window.get_pane_buttons(), buttons, |buttons| {
            window.set_pane_buttons(buttons)
        });
        window.set_paused(state.paused().is_some());
        window.set_stacked(state.layout() == PaneLayout::Stacked);
        sync_drag(&window, &state);

        window.set_busy(state.busy());
        let (level, status) = state.status();
        window.set_status(model::plain(&status).into());
        window.set_status_tone(model::tone(level));
        update_model(
            &window.get_actions(),
            model::buttons(&state.actions()),
            |actions| window.set_actions(actions),
        );
        self.sync_over(&window, &state);

        let tab_width = state.tab_width();
        let reads = state.reads();
        let closes = state.diff_closes();
        let cwd_prefix = state.cwd_prefix().to_string();
        let inspected = state.inspected();
        let title = inspected.as_ref().map_or("", |shown| shown.title.as_str());
        window.set_inspector_title(title.into());
        let view = inspected.as_ref().and_then(|shown| shown.view);
        window.set_diff_compares(view.is_some());
        window.set_diff_remote(view == Some(DiffView::Remote));
        let at = inspected
            .as_ref()
            .map(|shown| (reads, shown.key.to_string()));
        let mut held = self.shown_diff.borrow_mut();
        let was = held.as_ref().map(|shown| (shown.reads, shown.key.clone()));
        if was != at {
            *held = inspected.as_ref().map(|shown| Shown {
                reads,
                key: shown.key.to_string(),
                id: shown.id.clone(),
                diff: diff::parse(shown.diff),
                drawn: None,
            });
        }
        drop(inspected);
        let Some(shown) = held.as_mut() else {
            if was.is_some() {
                window.set_diff(model_of(Vec::new()));
                window.set_diff_heads(model_of(Vec::new()));
            }
            return;
        };
        if shown.drawn == Some(closes) {
            return;
        }
        shown.drawn = Some(closes);
        let closed = state.closed_files(&shown.key);
        let rows = model::diff_rows(&shown.diff, &shown.id, &closed, &cwd_prefix, tab_width);
        window.set_diff_columns(model::diff_columns(&rows));
        window.set_diff_digits(model::diff_digits(&rows));
        window.set_diff_heads(model_of(model::diff_heads(&rows)));
        if was.is_some_and(|(_, key)| key == shown.key) {
            // The repository read again, or a file closed: where it was
            // scrolled stays.
            update_model(&window.get_diff(), rows, |diff| window.set_diff(diff));
        } else {
            window.set_diff(model_of(rows));
            // A list keeps where it was scrolled to across its models.
            window.invoke_diff_to_top();
        }
    }

    /// What is over the panes: the list of repositories, a reader, the hunk
    /// picker, then the dialog over them. Whichever opens takes the keyboard,
    /// and gives it back as it closes.
    fn sync_over(&self, window: &AppWindow, state: &State) {
        let list = state.repositories();
        window.set_repositories_open(list.is_some());
        if let Some(list) = list {
            let rows = model::repositories(list, chrono::Local::now());
            update_model(&window.get_repositories(), rows, |rows| {
                window.set_repositories(rows)
            });
            window.set_repository_current(list.cursor as i32);
            let refused = list.refused.as_ref();
            let title = refused.map_or("", |refused| refused.title.as_str());
            let why = refused.map_or(String::new(), |refused| model::plain(&refused.why));
            window.set_repository_refused(title.into());
            window.set_repository_refused_why(why.into());
        }
        let reader = state.reader();
        // The about has a panel of its own, which draws its lines.
        let about = reader == Some(&Reader::About);
        window.set_about_open(about);
        window.set_reader_open(reader.is_some() && !about);
        let log = state.log();
        let grown = (log.len(), log.last().map_or(0, |entry| entry.lines.len()));
        let built = match reader {
            Some(Reader::Log) => (state.readers_opened(), grown.0, grown.1),
            _ => (state.readers_opened(), 0, 0),
        };
        if let Some(reader) = reader.filter(|_| self.shown_reader.replace(built) != built) {
            let (title, rows) = match reader {
                Reader::Log => ("Log", model::log_rows(log)),
                Reader::Trace { path, content } => ("Trace", model::trace_rows(path, content)),
                Reader::Help => ("Help", model::help_rows()),
                Reader::About => ("About", model::about_rows()),
            };
            window.set_reader_title(title.into());
            window.set_reader_columns(model::columns(&rows));
            update_model(&window.get_reader_lines(), rows, |lines| {
                window.set_reader_lines(lines)
            });
        }
        let pick = state.hunk_pick();
        window.set_picker_open(pick.is_some());
        if let Some(pick) = pick {
            self.sync_picker(window, state, pick);
        }
        let form = state.form();
        window.set_dialog_open(form.is_some());
        if let Some(form) = form {
            let opened = state.forms_opened();
            if self.shown_form.replace(opened) != opened {
                window.set_dialog(model::dialog(form, state.integration_branch()));
                let choice = form.choice.map_or(-1, |choice| choice as i32);
                let initial: SharedString = form.initial.as_str().into();
                let dest = form.dest as i32;
                // Once the event that opened it is done with: a menu closing
                // under it would take the keyboard back to the panes.
                let shown = window.as_weak();
                Timer::single_shot(Duration::ZERO, move || {
                    if let Some(window) = shown.upgrade() {
                        window.invoke_open_dialog(initial, choice, dest);
                    }
                });
            } else {
                // Only its ticks change while it is open.
                let choices = window.get_dialog().choices;
                update_model(&choices, model::choices(form), |_| {});
            }
        }
        let top = match (form, pick, reader, list) {
            (Some(_), _, _, _) => Top::Dialog,
            (None, Some(_), _, _) => Top::Picker,
            (None, None, Some(_), _) => Top::Reader,
            (None, None, None, Some(_)) => Top::Repositories,
            (None, None, None, None) => Top::Panes,
        };
        if self.top.replace(top) == top {
            return;
        }
        match top {
            // It took the keyboard as it opened.
            Top::Dialog => {}
            Top::Picker => window.invoke_open_picker(),
            Top::Reader if about => window.invoke_open_about(),
            // The help reads from its top, what was logged from its end.
            Top::Reader => window.invoke_open_reader(reader != Some(&Reader::Help)),
            Top::Repositories => window.invoke_open_repositories(),
            Top::Panes => window.invoke_focus_panes(),
        }
    }

    /// The hunk picker: another one from its top.
    fn sync_picker(&self, window: &AppWindow, state: &State, pick: &HunkPick) {
        window.set_picking(model::picking(pick));
        let files = model::hunk_files(pick, state.cwd_prefix());
        update_model(&window.get_hunk_files(), files, |files| {
            window.set_hunk_files(files)
        });
        window.set_hunk_file(pick.current as i32);
        let opened = state.picks_opened();
        let another = self.shown_hunks.borrow().0 != opened;
        if another {
            let read = model::pick_lines(pick, state.cwd_prefix(), state.tab_width());
            *self.shown_hunks.borrow_mut() = (opened, read);
        }
        let mut rows = self.shown_hunks.borrow().1.clone();
        model::mark_pick(&mut rows, pick);
        let heads = model::diff_heads(&rows);
        if another {
            window.set_pick_columns(model::diff_columns(&rows));
            window.set_pick_digits(model::diff_digits(&rows));
            window.set_pick_heads(model_of(heads));
            window.set_pick_rows(model_of(rows));
            window.invoke_hunks_to_top();
        } else {
            update_model(&window.get_pick_heads(), heads, |heads| {
                window.set_pick_heads(heads)
            });
            update_model(&window.get_pick_rows(), rows, |rows| {
                window.set_pick_rows(rows)
            });
        }
    }

    /// Scroll the picker to the hunk its cursor is on: no further than it
    /// takes to show it, or the header of its file to the top, for a file
    /// picked in the list. Called after a sync, whose rows it reads off the
    /// window rather than reading every hunk again.
    fn show_cursor_hunk(&self, file: bool) {
        let (Some(window), state) = (self.window.upgrade(), self.state.borrow()) else {
            return;
        };
        let Some(pick) = state.hunk_pick() else {
            return;
        };
        let rows: Vec<_> = slint::Model::iter(&window.get_pick_rows()).collect();
        let index = |row: usize| i32::try_from(row).unwrap_or(i32::MAX);
        if file {
            window.invoke_hunks_to_row(index(model::pick_file_row(&rows, pick.current)));
        } else if let Some((first, count)) = model::pick_spot(&rows) {
            window.invoke_hunks_reveal(index(first), index(count));
        }
    }
}

/// The local changes and the pieces, with what a drag does to each, and the
/// drag itself.
fn sync_drag(window: &AppWindow, state: &State) {
    window.set_local_changes(model::local_changes(state));
    update_model(&window.get_changes(), model::changes(state), |changes| {
        window.set_changes(changes)
    });
    update_pieces(&window.get_pieces(), model::pieces(state), |pieces| {
        window.set_pieces(pieces)
    });
    let drag = state.drag();
    window.set_dragging(drag.is_some());
    window.set_aiming(drag.is_some_and(|drag| !drag.held()));
    window.set_between(drag.is_some_and(|drag| drag.beside_only()));
    window.set_carried(model::carried(state).into());
}

/// The size of a window `current` that holds `least`: no side is smaller
/// than it was.
fn grown(current: (f32, f32), least: (f32, f32)) -> (f32, f32) {
    (current.0.max(least.0), current.1.max(least.1))
}

/// Grow the window to what its panes now need; the OS keeps it on the screen.
fn grow(window: &AppWindow) {
    let size = window.window().size();
    let scale = window.window().scale_factor();
    let current = (size.width as f32 / scale, size.height as f32 / scale);
    let least = (window.get_least_width(), window.get_least_height());
    let to = grown(current, least);
    if to != current {
        window.window().set_size(LogicalSize::new(to.0, to.1));
    }
}

/// Whether `text` with `control` held is `Ctrl` and `letter`: platforms send
/// the letter, its capital or its control character.
fn is_ctrl(letter: char, text: &str, control: bool) -> bool {
    let mut sent = text.chars();
    let (first, rest) = (sent.next(), sent.next());
    let code = char::from(letter as u8 & 0x1f);
    let is = |c: char| c.eq_ignore_ascii_case(&letter) || c == code;
    control && rest.is_none() && first.is_some_and(is)
}

/// Do what the key `text` asks of the selection, or of the window with
/// `control`; false when it is not one of the window's keys. A drag takes
/// every key, `Esc` ending it.
fn key_pressed(state: &mut State, text: &str, control: bool) -> bool {
    let is = |key: Key| text == SharedString::from(key).as_str();
    if state.drag().is_some() {
        if is(Key::Escape) {
            state.drag_cancelled();
        }
    } else if is_ctrl('l', text, control) {
        state.toggle_layout();
    } else if is_ctrl('o', text, control) {
        state.open_repositories();
    } else if is(Key::DownArrow) {
        state.move_cursor(true);
    } else if is(Key::UpArrow) {
        state.move_cursor(false);
    } else if is(Key::RightArrow) {
        state.expand_cursor();
    } else if is(Key::LeftArrow) {
        state.collapse_cursor();
    } else if is(Key::Escape) {
        state.clear_selection();
    } else if is(Key::F5) {
        state.reload_asked();
    } else if is(Key::F1) || text == "?" {
        state.open_help();
    } else {
        return false;
    }
    true
}

#[cfg(test)]
#[path = "window_test.rs"]
mod tests;
