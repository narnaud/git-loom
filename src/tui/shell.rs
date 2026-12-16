//! The app shell shared by every loom TUI: terminal lifecycle, event loop,
//! two-pane layout (side by side or stacked), focus, global keys, and the
//! status bar.
//!
//! An app implements [`ShellApp`] and provides pane content, key/mouse
//! handling for what the shell doesn't consume, and status-bar hints; the
//! shell owns everything the TUIs would otherwise duplicate. The shell
//! consumes `q`/Ctrl-C (via [`ShellApp::quit_exit`]), Tab/BackTab (focus),
//! Ctrl-Left/Ctrl-Right (split width, side by side) and Ctrl-Up/Ctrl-Down
//! (split height, stacked), a left-button drag of the border between the
//! panes (split, either layout; a grip marks it, lit while hovered or
//! dragged), Ctrl-L (flips the layout when [`ShellConfig::layout`] offers
//! it), Ctrl-D (hides or shows the right pane when
//! [`ShellConfig::diff_pane`] offers it), and moves focus to a pane on
//! mouse-down inside it — unless the app reports a modal, which then gets
//! every key.
//!
//! The shell sets up the terminal itself rather than through `ratatui::init`,
//! whose panic hook restores the terminal from any thread: an app's worker
//! thread panicking must not tear down the TUI that is about to report it.

use std::borrow::Cow;
use std::io::stdout;
use std::ops::Range;
use std::sync::Mutex;
use std::sync::mpsc::Sender;
use std::thread::ThreadId;
use std::time::Duration;

use anyhow::Result;
use crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers,
    MouseButton, MouseEventKind,
};
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::{
    Frame, Terminal,
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout, Position, Rect},
    widgets::Paragraph,
};

use crate::core::layout::PaneLayout;
use crate::tui::theme::TuiTheme;

/// How long the event loop waits for a terminal event before giving the app a
/// [`ShellApp::poll_background`] turn.
const POLL_INTERVAL: Duration = Duration::from_millis(50);

/// What [`ShellApp::poll_background`] asks of the shell.
pub(crate) enum Tick<E> {
    Idle,
    Redraw,
    /// Restore the terminal for a subprocess, ack on the sender, then block
    /// in [`ShellApp::wait_for_resume`] until the app says it is back.
    Suspend(Sender<()>),
    /// Hand the live terminal to [`ShellApp::take_over`] — a nested shell of
    /// the app's own — then redraw. Nothing is torn down, so the screen does
    /// not flicker between the two.
    TakeOver,
    Exit(E),
}

/// The two panes of the shell layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PaneId {
    Left,
    Right,
}

impl PaneId {
    fn other(self) -> PaneId {
        match self {
            PaneId::Left => PaneId::Right,
            PaneId::Right => PaneId::Left,
        }
    }
}

/// Static layout configuration an app hands to the shell.
pub(crate) struct ShellConfig {
    /// Initial split percentages (first pane, second pane), across the width
    /// side by side and down the height stacked. The user can resize the
    /// split at runtime with Ctrl-Left/Ctrl-Right or Ctrl-Up/Ctrl-Down.
    pub split: (u16, u16),
    /// `Some(layout)` starts the panes in that layout and lets Ctrl-L flip it
    /// and Ctrl-Up/Ctrl-Down resize when stacked; `None` keeps them side by
    /// side, and those keys do nothing.
    pub layout: Option<PaneLayout>,
    /// `Some(shown)` lets Ctrl-D hide the right pane, which starts shown or
    /// not as given; `None` keeps it always shown and leaves Ctrl-D to the app.
    pub diff_pane: Option<bool>,
}

/// Bounds and step for the user-resizable split, in percent of the width.
const SPLIT_MIN: u16 = 10;
const SPLIT_MAX: u16 = 90;
const SPLIT_STEP: u16 = 2;

/// What an app's key handler tells the shell.
pub(crate) enum KeyResult<E> {
    /// Key consumed (or ignored); keep looping.
    Handled,
    /// Leave the event loop with this exit value.
    Exit(E),
}

/// One TUI application hosted by the [`Shell`].
pub(crate) trait ShellApp {
    /// Why the event loop ended.
    type Exit;

    fn config(&self) -> ShellConfig;
    fn theme(&self) -> &TuiTheme;

    /// Exit value for the shell-global quit keys (`q`, Ctrl-C).
    fn quit_exit(&mut self) -> Self::Exit;

    /// Every key press the shell didn't consume.
    fn handle_key(
        &mut self,
        focused: PaneId,
        code: KeyCode,
        modifiers: KeyModifiers,
    ) -> KeyResult<Self::Exit>;

    /// Mouse event inside `pane`'s rect. The shell has already hit-tested and
    /// moved focus on mouse-down; `area` is the pane rect for offset math.
    fn handle_mouse(
        &mut self,
        pane: PaneId,
        kind: MouseEventKind,
        modifiers: KeyModifiers,
        pos: Position,
        area: Rect,
    );

    /// Full pane content including its Block — titles stay app-owned.
    fn render_pane(&mut self, frame: &mut Frame, pane: PaneId, area: Rect, focused: bool);

    /// Transient status-bar message; shown instead of hints until cleared.
    fn notice(&self) -> Option<&str> {
        None
    }
    /// The right pane was shown or hidden with Ctrl-D.
    fn diff_pane_toggled(&mut self, _shown: bool) {}
    /// The layout was flipped with Ctrl-L; `layout` is the one now in use.
    fn layout_toggled(&mut self, _layout: PaneLayout) {}
    /// Called by the shell on every key press, before dispatch.
    fn clear_notice(&mut self) {}
    /// Full status-bar override for a modal state (shown after `notice`).
    fn mode_hint(&self) -> Option<String> {
        None
    }
    /// Status-bar hint segments, joined with " | ".
    fn status_hints(&self, focused: PaneId) -> Vec<Cow<'static, str>>;

    /// Whether a modal (popup, running action) owns the keyboard: the shell
    /// then forwards every key, its own included, to `handle_key`, and drops
    /// mouse events.
    fn modal_active(&self) -> bool {
        false
    }
    /// Background work between terminal events, every [`POLL_INTERVAL`].
    fn poll_background(&mut self) -> Tick<Self::Exit> {
        Tick::Idle
    }
    /// After a [`Tick::Suspend`]: block until the subprocess is done with the
    /// terminal. Must not read terminal events.
    fn wait_for_resume(&mut self) {}
    /// After a [`Tick::TakeOver`]: the app draws on `terminal` until this
    /// returns, by running a nested shell on it ([`Shell::run_nested`]). The
    /// terminal is the host's, already set up — leave it that way.
    fn take_over(&mut self, _terminal: &mut ratatui::DefaultTerminal) {}
    /// Drawn last, over the panes and the status bar (popups).
    fn render_overlay(&mut self, _frame: &mut Frame, _area: Rect) {}
}

/// The thread running a shell event loop, so the panic hook only restores
/// the terminal for a panic of the TUI itself — an app's worker thread
/// panicking is reported by the app, not by tearing the TUI down.
static TUI_THREAD: Mutex<Option<ThreadId>> = Mutex::new(None);

/// Points the panic hook at the thread running the loop; returns the thread
/// it pointed at, so a shell run from inside another one puts it back.
fn set_tui_thread(id: Option<ThreadId>) -> Option<ThreadId> {
    std::mem::replace(
        &mut *TUI_THREAD.lock().unwrap_or_else(|e| e.into_inner()),
        id,
    )
}

/// Install the terminal-restoring panic hook, once per process.
fn install_panic_hook() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let tui_thread = *TUI_THREAD.lock().unwrap_or_else(|e| e.into_inner());
            match tui_thread {
                Some(id) if id == std::thread::current().id() => {
                    leave_terminal();
                    prev(info);
                }
                // A worker's panic would print into the alternate screen, which
                // is discarded on exit: unreadable, and it corrupts the frame
                // ratatui still believes it drew. The join reports it instead.
                Some(_) => {}
                None => prev(info),
            }
        }));
    });
}

/// Raw mode, alternate screen, mouse capture; a cleared terminal to draw on.
fn enter_terminal() -> Result<ratatui::DefaultTerminal> {
    enable_raw_mode()?;
    // Without the alternate screen the clear below wipes the user's own
    // terminal, so only mouse capture is best-effort: the TUIs work without it.
    crossterm::execute!(stdout(), EnterAlternateScreen)?;
    let _ = crossterm::execute!(stdout(), EnableMouseCapture);
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout()))?;
    terminal.clear()?;
    Ok(terminal)
}

/// Undo [`enter_terminal`]; best-effort, there is nothing to do on failure.
fn leave_terminal() {
    let _ = crossterm::execute!(stdout(), DisableMouseCapture, LeaveAlternateScreen);
    let _ = disable_raw_mode();
}

/// Hosts a [`ShellApp`]: layout, focus, event loop, terminal lifecycle.
pub(crate) struct Shell<A: ShellApp> {
    pub app: A,
    focus: PaneId,
    /// First pane's share in percent, of the width or the height; `None`
    /// until the first render seeds it from [`ShellConfig::split`].
    split: Option<u16>,
    /// `None` until seeded from [`ShellConfig::layout`].
    layout: Option<PaneLayout>,
    /// Whether the right pane is hidden; `None` until seeded from
    /// [`ShellConfig::diff_pane`].
    hidden: Option<bool>,
    /// Pane rects of the last render, for mouse routing.
    areas: [Rect; 2],
    /// Whether a left-button press on the pane border is resizing the split.
    dragging: bool,
    /// Cells from the grabbed border line to the second pane, so the border
    /// stays under the pointer.
    grab: u16,
    /// Whether the pointer last moved onto the pane border.
    hovered: bool,
}

impl<A: ShellApp> Shell<A> {
    pub fn new(app: A) -> Self {
        Shell {
            app,
            focus: PaneId::Left,
            split: None,
            layout: None,
            hidden: None,
            areas: [Rect::default(); 2],
            dragging: false,
            grab: 0,
            hovered: false,
        }
    }

    /// Set up the terminal, run the event loop, restore the terminal.
    /// Returns the app so callers can extract state from it.
    pub fn run(mut self) -> Result<(A, A::Exit)> {
        // Panic-safe cleanup: restore the terminal before the previous
        // handler. The hook is installed once per process and is inert
        // between shell runs, so repeated runs don't nest wrappers.
        install_panic_hook();
        let outer = set_tui_thread(Some(std::thread::current().id()));

        let result = enter_terminal().and_then(|mut terminal| self.event_loop(&mut terminal));

        set_tui_thread(outer);
        leave_terminal();

        result.map(|exit| (self.app, exit))
    }

    /// Run the event loop on a terminal the caller set up, for a shell hosted
    /// inside another one: the host's alternate screen, raw mode and mouse
    /// capture stay as they are, so the two draw over each other seamlessly.
    /// The app comes back even when the loop fails, with what it changed.
    pub fn run_nested(mut self, terminal: &mut ratatui::DefaultTerminal) -> (A, Result<A::Exit>) {
        let exit = self.event_loop(terminal);
        (self.app, exit)
    }

    fn event_loop(&mut self, terminal: &mut ratatui::DefaultTerminal) -> Result<A::Exit> {
        let mut dirty = true;
        loop {
            if dirty {
                terminal.draw(|frame| self.render(frame))?;
                dirty = false;
            }
            match self.app.poll_background() {
                Tick::Idle => {}
                Tick::Redraw => dirty = true,
                Tick::Suspend(ack) => {
                    // The subprocess takes every mouse event until it returns.
                    self.dragging = false;
                    self.hovered = false;
                    leave_terminal();
                    let _ = ack.send(());
                    self.app.wait_for_resume();
                    *terminal = enter_terminal()?;
                    dirty = true;
                }
                Tick::TakeOver => {
                    // The nested shell takes every mouse event until it returns.
                    self.dragging = false;
                    self.hovered = false;
                    self.app.take_over(terminal);
                    self.adopt_app_layout();
                    dirty = true;
                }
                Tick::Exit(exit) => return Ok(exit),
            }
            if event::poll(POLL_INTERVAL)? {
                if let Some(exit) = self.handle_event(event::read()?) {
                    return Ok(exit);
                }
                dirty = true;
            }
        }
    }

    /// Draw both panes and the status bar. Public (crate) so tests can drive
    /// the real render path through a `TestBackend`.
    pub fn render(&mut self, frame: &mut Frame) {
        let left = match self.split {
            Some(left) => left,
            None => {
                let left = self.app.config().split.0.clamp(SPLIT_MIN, SPLIT_MAX);
                self.split = Some(left);
                left
            }
        };

        let hidden = self.pane_hidden();
        let direction = match self.current_layout() {
            PaneLayout::SideBySide => Direction::Horizontal,
            PaneLayout::Stacked => Direction::Vertical,
        };
        let outer = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(1), Constraint::Length(1)])
            .split(frame.area());
        let panes = Layout::default()
            .direction(direction)
            .constraints(if hidden {
                [Constraint::Percentage(100), Constraint::Length(0)]
            } else {
                [
                    Constraint::Percentage(left),
                    Constraint::Percentage(100 - left),
                ]
            })
            .split(outer[0]);
        self.areas = [panes[0], if hidden { Rect::default() } else { panes[1] }];

        self.app
            .render_pane(frame, PaneId::Left, panes[0], self.focus == PaneId::Left);
        if !hidden {
            self.app
                .render_pane(frame, PaneId::Right, panes[1], self.focus == PaneId::Right);
        }
        self.render_status_bar(frame, outer[1]);
        if !hidden {
            self.render_grip(frame);
        }
        self.app.render_overlay(frame, frame.area());
    }

    /// The resize grip on the pane border (Spec 020).
    fn render_grip(&mut self, frame: &mut Frame) {
        let Some((lines, along)) = self.border() else {
            return;
        };
        if along.len() < 4 {
            return;
        }
        let stacked = self.current_layout() == PaneLayout::Stacked;
        let at = |line: u16, a: u16| if stacked { (a, line) } else { (line, a) };
        let (line, grip) = if stacked {
            ("─", "━")
        } else {
            ("│", "┃")
        };
        let active = self.grip_lit();
        let style = self.app.theme().border_active;
        let buf = frame.buffer_mut();
        // Only border cells: a pane's scrollbar thumb sits on its right border.
        let is_border = |symbol: &str| [line, "┌", "┐", "└", "┘"].contains(&symbol);
        if active {
            for a in along.clone() {
                for l in lines {
                    if is_border(buf[at(l, a)].symbol()) {
                        buf[at(l, a)].set_style(style);
                    }
                }
            }
        }
        // Unlit, the grip keeps each pane's own border style, focused or not.
        let start = along.start + (along.len() as u16 - 2) / 2;
        for a in start..start + 2 {
            for l in lines {
                if buf[at(l, a)].symbol() == line {
                    buf[at(l, a)].set_symbol(grip);
                }
            }
        }
    }

    /// Status bar priority: notice, then mode hint, then the hint segments.
    fn render_status_bar(&mut self, frame: &mut Frame, area: Rect) {
        let text = if let Some(notice) = self.app.notice() {
            format!(" {}", notice)
        } else if let Some(hint) = self.app.mode_hint() {
            hint
        } else {
            format!(" {}", self.app.status_hints(self.focus).join(" | "))
        };
        frame.render_widget(
            Paragraph::new(text).style(self.app.theme().status_bar),
            area,
        );
    }

    /// Handle one terminal event; `Some` means the loop is done. Public
    /// (crate) so tests can drive the real dispatch path.
    pub fn handle_event(&mut self, event: Event) -> Option<A::Exit> {
        match event {
            Event::Key(key) => {
                // On Windows, crossterm fires Press and Release; only handle
                // Press.
                if key.kind != KeyEventKind::Press {
                    return None;
                }
                self.app.clear_notice();
                if self.app.modal_active() {
                    return match self.app.handle_key(self.focus, key.code, key.modifiers) {
                        KeyResult::Handled => None,
                        KeyResult::Exit(exit) => Some(exit),
                    };
                }
                if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
                    return Some(self.app.quit_exit());
                }
                let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
                if ctrl && key.code == KeyCode::Char('l') {
                    if self.app.config().layout.is_some() {
                        self.dragging = false;
                        self.hovered = false;
                        let layout = self.current_layout().flipped();
                        self.layout = Some(layout);
                        self.app.layout_toggled(layout);
                    }
                    return None;
                }
                if ctrl && matches!(key.code, KeyCode::Up | KeyCode::Down) {
                    if self.current_layout() == PaneLayout::Stacked && !self.pane_hidden() {
                        self.resize_split(if key.code == KeyCode::Up {
                            -(SPLIT_STEP as i32)
                        } else {
                            SPLIT_STEP as i32
                        });
                    }
                    return None;
                }
                if ctrl && matches!(key.code, KeyCode::Left | KeyCode::Right) {
                    if self.current_layout() == PaneLayout::SideBySide && !self.pane_hidden() {
                        self.resize_split(if key.code == KeyCode::Left {
                            -(SPLIT_STEP as i32)
                        } else {
                            SPLIT_STEP as i32
                        });
                    }
                    return None;
                }
                if key.modifiers.contains(KeyModifiers::CONTROL)
                    && key.code == KeyCode::Char('d')
                    && self.app.config().diff_pane.is_some()
                {
                    self.dragging = false;
                    let hidden = !self.pane_hidden();
                    self.hidden = Some(hidden);
                    self.hovered = false;
                    if hidden {
                        self.focus = PaneId::Left;
                    }
                    self.app.diff_pane_toggled(!hidden);
                    return None;
                }
                match key.code {
                    KeyCode::Char('q') => Some(self.app.quit_exit()),
                    KeyCode::PageUp | KeyCode::PageDown if self.pane_hidden() => None,
                    KeyCode::Tab | KeyCode::BackTab => {
                        if !self.pane_hidden() {
                            self.focus = self.focus.other();
                        }
                        None
                    }
                    code => match self.app.handle_key(self.focus, code, key.modifiers) {
                        KeyResult::Handled => None,
                        KeyResult::Exit(exit) => Some(exit),
                    },
                }
            }
            Event::Mouse(_) if self.app.modal_active() => {
                self.dragging = false;
                self.hovered = false;
                None
            }
            Event::Mouse(mouse) => {
                let pos = Position {
                    x: mouse.column,
                    y: mouse.row,
                };
                if mouse.kind == MouseEventKind::Moved {
                    self.hovered = self.on_border(pos);
                }
                if self.drag_split(mouse.kind, pos) {
                    return None;
                }
                let (pane, area) = if self.areas[0].contains(pos) {
                    (PaneId::Left, self.areas[0])
                } else if self.areas[1].contains(pos) {
                    (PaneId::Right, self.areas[1])
                } else {
                    return None;
                };
                if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                    self.focus = pane;
                }
                self.app
                    .handle_mouse(pane, mouse.kind, mouse.modifiers, pos, area);
                None
            }
            Event::Resize(..) => {
                self.dragging = false;
                self.hovered = false;
                None
            }
            _ => None,
        }
    }

    fn pane_hidden(&mut self) -> bool {
        *self
            .hidden
            .get_or_insert_with(|| self.app.config().diff_pane == Some(false))
    }

    /// A nested shell may have flipped the layout the app keeps.
    fn adopt_app_layout(&mut self) {
        if let Some(layout) = self.app.config().layout {
            self.layout = Some(layout);
        }
    }

    fn current_layout(&mut self) -> PaneLayout {
        *self
            .layout
            .get_or_insert_with(|| self.app.config().layout.unwrap_or_default())
    }

    /// Grow (positive) or shrink (negative) the first pane.
    fn resize_split(&mut self, delta: i32) {
        let current = self
            .split
            .unwrap_or_else(|| self.app.config().split.0.clamp(SPLIT_MIN, SPLIT_MAX));
        self.set_split(current as i32 + delta);
    }

    /// Clamped so both panes stay visible.
    fn set_split(&mut self, percent: i32) {
        self.split = Some(percent.clamp(SPLIT_MIN as i32, SPLIT_MAX as i32) as u16);
    }

    /// Whether the event belongs to a split drag: a left press on either
    /// border line between the panes starts one, which then takes the
    /// left-button drags up to the release, moving the border to the
    /// pointer. Any other event ends it, so a release lost outside the window
    /// does not swallow the mouse.
    fn drag_split(&mut self, kind: MouseEventKind, pos: Position) -> bool {
        match kind {
            MouseEventKind::Down(MouseButton::Left) => {
                self.dragging = self.on_border(pos);
                let second = self.areas[1];
                self.grab = match self.current_layout() {
                    PaneLayout::SideBySide => second.x.saturating_sub(pos.x),
                    PaneLayout::Stacked => second.y.saturating_sub(pos.y),
                };
                self.dragging
            }
            MouseEventKind::Drag(MouseButton::Left) if self.dragging => {
                let [first, second] = self.areas;
                let (offset, total) = match self.current_layout() {
                    PaneLayout::SideBySide => {
                        (pos.x.saturating_sub(first.x), first.width + second.width)
                    }
                    PaneLayout::Stacked => {
                        (pos.y.saturating_sub(first.y), first.height + second.height)
                    }
                };
                let (offset, total) = (u32::from(offset) + u32::from(self.grab), u32::from(total));
                // A redraw can shrink the panes to nothing before the queued
                // resize ends the drag.
                if let Some(percent) = (offset * 100 + total / 2).checked_div(total) {
                    self.set_split(percent as i32);
                }
                true
            }
            MouseEventKind::Up(MouseButton::Left) if self.dragging => {
                self.dragging = false;
                self.hovered = self.on_border(pos);
                true
            }
            _ => {
                self.dragging = false;
                false
            }
        }
    }

    /// The two border lines between the shown panes and the span they run
    /// along: columns side by side, rows stacked.
    fn border(&mut self) -> Option<([u16; 2], Range<u16>)> {
        let [first, second] = self.areas;
        if self.pane_hidden() || second.is_empty() {
            return None;
        }
        Some(match self.current_layout() {
            PaneLayout::SideBySide => (
                [second.x.checked_sub(1)?, second.x],
                first.y..first.bottom(),
            ),
            PaneLayout::Stacked => ([second.y.checked_sub(1)?, second.y], first.x..first.right()),
        })
    }

    /// Whether `pos` is on either border line between the shown panes.
    fn on_border(&mut self, pos: Position) -> bool {
        let Some((lines, span)) = self.border() else {
            return false;
        };
        let (coord, other) = match self.current_layout() {
            PaneLayout::SideBySide => (pos.x, pos.y),
            PaneLayout::Stacked => (pos.y, pos.x),
        };
        lines.contains(&coord) && span.contains(&other)
    }

    #[cfg(test)]
    pub fn layout(&mut self) -> PaneLayout {
        self.current_layout()
    }

    /// Whether the border is hovered or dragged, which lights the grip.
    fn grip_lit(&mut self) -> bool {
        (self.hovered || self.dragging) && !self.pane_hidden() && !self.app.modal_active()
    }

    #[cfg(test)]
    pub fn split(&self) -> Option<u16> {
        self.split
    }

    #[cfg(test)]
    pub fn focus(&self) -> PaneId {
        self.focus
    }

    #[cfg(test)]
    pub fn areas(&self) -> [Rect; 2] {
        self.areas
    }
}

#[cfg(test)]
#[path = "shell_test.rs"]
mod tests;
