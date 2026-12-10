use std::borrow::Cow;

use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::{Position, Rect};
use ratatui::{Frame, widgets::Paragraph};

use super::*;
use crate::core::graph::Theme;
use crate::tui::theme::TuiTheme;
use crate::tui::widgets::common::pane_block;

/// Minimal app recording what the shell forwards to it.
struct StubApp {
    theme: TuiTheme,
    keys: Vec<(PaneId, KeyCode)>,
    mouse: Vec<(PaneId, MouseEventKind)>,
    notice: Option<String>,
    mode_hint: Option<String>,
    cleared: usize,
    modal: bool,
    diff_pane: Option<bool>,
    toggled: Vec<bool>,
}

#[derive(Debug, PartialEq)]
enum StubExit {
    Quit,
    Done,
}

impl StubApp {
    fn new() -> Self {
        StubApp {
            theme: TuiTheme::from_graph_theme(&Theme::dark()),
            keys: Vec::new(),
            mouse: Vec::new(),
            notice: None,
            mode_hint: None,
            cleared: 0,
            modal: false,
            diff_pane: None,
            toggled: Vec::new(),
        }
    }
}

impl ShellApp for StubApp {
    type Exit = StubExit;

    fn config(&self) -> ShellConfig {
        ShellConfig {
            split: (50, 50),
            diff_pane: self.diff_pane,
        }
    }

    fn theme(&self) -> &TuiTheme {
        &self.theme
    }

    fn quit_exit(&mut self) -> StubExit {
        StubExit::Quit
    }

    fn handle_key(
        &mut self,
        focused: PaneId,
        code: KeyCode,
        _modifiers: KeyModifiers,
    ) -> KeyResult<StubExit> {
        if code == KeyCode::Enter {
            return KeyResult::Exit(StubExit::Done);
        }
        self.keys.push((focused, code));
        KeyResult::Handled
    }

    fn handle_mouse(&mut self, pane: PaneId, kind: MouseEventKind, _pos: Position, _area: Rect) {
        self.mouse.push((pane, kind));
    }

    fn render_pane(&mut self, frame: &mut Frame, _pane: PaneId, area: Rect, focused: bool) {
        let block = pane_block(" Stub ", &self.theme, focused);
        frame.render_widget(Paragraph::new("content").block(block), area);
    }

    fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    fn clear_notice(&mut self) {
        self.cleared += 1;
        self.notice = None;
    }

    fn mode_hint(&self) -> Option<String> {
        self.mode_hint.clone()
    }

    fn status_hints(&self, _focused: PaneId) -> Vec<Cow<'static, str>> {
        vec!["a hint".into(), "another".into()]
    }

    fn modal_active(&self) -> bool {
        self.modal
    }

    fn diff_pane_toggled(&mut self, shown: bool) {
        self.toggled.push(shown);
    }
}

fn key(code: KeyCode) -> Event {
    Event::Key(KeyEvent::new(code, KeyModifiers::NONE))
}

fn ctrl(code: KeyCode) -> Event {
    Event::Key(KeyEvent::new(code, KeyModifiers::CONTROL))
}

fn render<A: ShellApp>(shell: &mut Shell<A>, width: u16, height: u16) -> ratatui::buffer::Buffer {
    let backend = ratatui::backend::TestBackend::new(width, height);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal.draw(|f| shell.render(f)).unwrap();
    terminal.backend().buffer().clone()
}

fn buffer_text(buffer: &ratatui::buffer::Buffer) -> Vec<String> {
    (0..buffer.area.height)
        .map(|y| {
            (0..buffer.area.width)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
        })
        .collect()
}

#[test]
fn tab_toggles_focus() {
    let mut shell = Shell::new(StubApp::new());
    assert_eq!(shell.focus(), PaneId::Left);
    assert!(shell.handle_event(key(KeyCode::Tab)).is_none());
    assert_eq!(shell.focus(), PaneId::Right);
    assert!(shell.handle_event(key(KeyCode::BackTab)).is_none());
    assert_eq!(shell.focus(), PaneId::Left);
}

#[test]
fn ctrl_arrows_resize_the_split_without_reaching_the_app() {
    let mut shell = Shell::new(StubApp::new());
    render(&mut shell, 40, 10);
    assert_eq!(shell.split(), Some(50));
    assert_eq!(shell.areas()[0].width, 20);

    assert!(shell.handle_event(ctrl(KeyCode::Right)).is_none());
    assert!(shell.handle_event(ctrl(KeyCode::Right)).is_none());
    render(&mut shell, 40, 10);
    assert_eq!(shell.split(), Some(54));
    assert_eq!(shell.areas()[0].width, 22);

    assert!(shell.handle_event(ctrl(KeyCode::Left)).is_none());
    render(&mut shell, 40, 10);
    assert_eq!(shell.split(), Some(52));

    assert!(shell.app.keys.is_empty());
}

#[test]
fn split_resize_is_clamped_to_keep_both_panes_visible() {
    let mut shell = Shell::new(StubApp::new());
    for _ in 0..100 {
        shell.handle_event(ctrl(KeyCode::Left));
    }
    assert_eq!(shell.split(), Some(10));
    for _ in 0..100 {
        shell.handle_event(ctrl(KeyCode::Right));
    }
    assert_eq!(shell.split(), Some(90));
}

#[test]
fn q_and_ctrl_c_quit() {
    let mut shell = Shell::new(StubApp::new());
    assert_eq!(
        shell.handle_event(key(KeyCode::Char('q'))),
        Some(StubExit::Quit)
    );
    assert_eq!(
        shell.handle_event(Event::Key(KeyEvent::new(
            KeyCode::Char('c'),
            KeyModifiers::CONTROL
        ))),
        Some(StubExit::Quit)
    );
}

#[test]
fn modal_gets_every_key_and_swallows_the_mouse() {
    let mut shell = Shell::new(StubApp::new());
    shell.app.modal = true;
    render(&mut shell, 80, 12);

    assert!(shell.handle_event(key(KeyCode::Char('q'))).is_none());
    assert!(shell.handle_event(key(KeyCode::Tab)).is_none());
    assert_eq!(shell.focus(), PaneId::Left);
    assert!(shell.handle_event(ctrl(KeyCode::Char('c'))).is_none());
    assert_eq!(
        shell.app.keys,
        vec![
            (PaneId::Left, KeyCode::Char('q')),
            (PaneId::Left, KeyCode::Tab),
            (PaneId::Left, KeyCode::Char('c')),
        ]
    );

    let right = shell.areas()[1];
    shell.handle_event(Event::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: right.x + 1,
        row: right.y + 1,
        modifiers: KeyModifiers::NONE,
    }));
    assert_eq!(shell.focus(), PaneId::Left);
    assert!(shell.app.mouse.is_empty());
}

#[test]
fn other_keys_reach_the_app_with_focus() {
    let mut shell = Shell::new(StubApp::new());
    shell.handle_event(key(KeyCode::Char('x')));
    shell.handle_event(key(KeyCode::Tab));
    shell.handle_event(key(KeyCode::Char('y')));
    assert_eq!(
        shell.app.keys,
        vec![
            (PaneId::Left, KeyCode::Char('x')),
            (PaneId::Right, KeyCode::Char('y')),
        ]
    );
}

#[test]
fn app_exit_value_passes_through() {
    let mut shell = Shell::new(StubApp::new());
    assert_eq!(
        shell.handle_event(key(KeyCode::Enter)),
        Some(StubExit::Done)
    );
}

#[test]
fn every_key_clears_the_notice() {
    let mut shell = Shell::new(StubApp::new());
    shell.app.notice = Some("oops".to_string());
    shell.handle_event(key(KeyCode::Char('x')));
    assert_eq!(shell.app.cleared, 1);
    assert!(shell.app.notice.is_none());
}

#[test]
fn mouse_down_moves_focus_and_reaches_the_app() {
    let mut shell = Shell::new(StubApp::new());
    render(&mut shell, 80, 12);
    let right = shell.areas()[1];

    shell.handle_event(Event::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: right.x + 1,
        row: right.y + 1,
        modifiers: KeyModifiers::NONE,
    }));
    assert_eq!(shell.focus(), PaneId::Right);
    assert_eq!(
        shell.app.mouse,
        vec![(PaneId::Right, MouseEventKind::Down(MouseButton::Left))]
    );
}

#[test]
fn wheel_does_not_move_focus() {
    let mut shell = Shell::new(StubApp::new());
    render(&mut shell, 80, 12);
    let right = shell.areas()[1];

    shell.handle_event(Event::Mouse(MouseEvent {
        kind: MouseEventKind::ScrollDown,
        column: right.x + 1,
        row: right.y + 1,
        modifiers: KeyModifiers::NONE,
    }));
    assert_eq!(shell.focus(), PaneId::Left);
    assert_eq!(
        shell.app.mouse,
        vec![(PaneId::Right, MouseEventKind::ScrollDown)]
    );
}

#[test]
fn status_bar_prefers_notice_then_mode_hint_then_hints() {
    let mut shell = Shell::new(StubApp::new());

    let rows = buffer_text(&render(&mut shell, 60, 8));
    assert!(rows.last().unwrap().starts_with(" a hint | another"));

    shell.app.mode_hint = Some(" special mode".to_string());
    let rows = buffer_text(&render(&mut shell, 60, 8));
    assert!(rows.last().unwrap().starts_with(" special mode"));

    shell.app.notice = Some("something happened".to_string());
    let rows = buffer_text(&render(&mut shell, 60, 8));
    assert!(rows.last().unwrap().starts_with(" something happened"));
}

/// The hunk selector's composed status bar must match the spec string.
#[test]
fn hunk_selector_status_bar_matches_spec() {
    use crate::tui::hunk_selector::test_support::sample_app;

    let mut shell = Shell::new(sample_app());
    let rows = buffer_text(&render(&mut shell, 110, 10));
    assert!(
        rows.last()
            .unwrap()
            .starts_with(" Toggle: space | Confirm: Enter | Help: ? | Cancel: Esc"),
        "got: {:?}",
        rows.last().unwrap()
    );
}

fn diff_pane_shell(shown: bool) -> Shell<StubApp> {
    let mut app = StubApp::new();
    app.diff_pane = Some(shown);
    Shell::new(app)
}

#[test]
fn hidden_diff_pane_gives_the_left_pane_the_full_width() {
    let mut shell = diff_pane_shell(false);
    render(&mut shell, 40, 10);
    assert_eq!(shell.areas()[0].width, 40);
    assert_eq!(shell.areas()[1].width, 0);
    assert!(
        shell
            .handle_event(Event::Mouse(MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: 39,
                row: 2,
                modifiers: KeyModifiers::NONE,
            }))
            .is_none()
    );
    assert_eq!(shell.app.mouse[0].0, PaneId::Left);
}

#[test]
fn ctrl_d_toggles_the_diff_pane_and_keeps_the_split() {
    let mut shell = diff_pane_shell(true);
    shell.handle_event(ctrl(KeyCode::Right));
    shell.handle_event(key(KeyCode::Tab));
    assert_eq!(shell.focus(), PaneId::Right);

    assert!(shell.handle_event(ctrl(KeyCode::Char('d'))).is_none());
    render(&mut shell, 40, 10);
    assert_eq!(shell.focus(), PaneId::Left);
    assert_eq!(shell.areas()[1].width, 0);

    shell.handle_event(key(KeyCode::Tab));
    shell.handle_event(ctrl(KeyCode::Right));
    shell.handle_event(key(KeyCode::PageDown));
    assert_eq!(shell.focus(), PaneId::Left);
    assert_eq!(shell.split(), Some(52));

    shell.handle_event(ctrl(KeyCode::Char('d')));
    render(&mut shell, 50, 10);
    assert_eq!(shell.areas()[0].width, 26);
    assert_eq!(shell.app.toggled, vec![false, true]);
    assert!(shell.app.keys.is_empty());
}

#[test]
fn ctrl_d_is_left_to_the_app_without_a_diff_pane_setting() {
    let mut shell = Shell::new(StubApp::new());
    shell.handle_event(ctrl(KeyCode::Char('d')));
    render(&mut shell, 40, 10);
    assert_eq!(shell.areas()[1].width, 20);
    assert!(shell.app.toggled.is_empty());
}

#[test]
fn ctrl_d_does_nothing_while_a_modal_is_active() {
    let mut shell = diff_pane_shell(true);
    shell.app.modal = true;
    shell.handle_event(ctrl(KeyCode::Char('d')));
    render(&mut shell, 40, 10);
    assert_eq!(shell.areas()[1].width, 20);
    assert!(shell.app.toggled.is_empty());
}

fn mouse(kind: MouseEventKind, column: u16, row: u16) -> Event {
    Event::Mouse(MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    })
}

#[test]
fn dragging_the_pane_border_resizes_the_split_without_reaching_the_app() {
    let mut shell = Shell::new(StubApp::new());
    render(&mut shell, 40, 10);
    let border = shell.areas()[1].x;

    shell.handle_event(mouse(MouseEventKind::Down(MouseButton::Left), border, 3));
    shell.handle_event(mouse(MouseEventKind::Drag(MouseButton::Left), 30, 3));
    assert_eq!(shell.split(), Some(75));
    shell.handle_event(mouse(MouseEventKind::Drag(MouseButton::Left), 0, 3));
    assert_eq!(shell.split(), Some(10));
    shell.handle_event(mouse(MouseEventKind::Drag(MouseButton::Left), 39, 3));
    assert_eq!(shell.split(), Some(90));
    shell.handle_event(mouse(MouseEventKind::Up(MouseButton::Left), 39, 3));
    assert!(!shell.grip_lit());
    shell.handle_event(mouse(MouseEventKind::Drag(MouseButton::Left), 20, 3));
    assert_eq!(shell.split(), Some(90));

    render(&mut shell, 40, 10);
    let border = shell.areas()[1].x;
    shell.handle_event(mouse(
        MouseEventKind::Down(MouseButton::Left),
        border - 1,
        3,
    ));
    shell.handle_event(mouse(MouseEventKind::Drag(MouseButton::Left), 20, 3));
    assert_eq!(shell.split(), Some(50));

    assert_eq!(shell.focus(), PaneId::Left);
    assert_eq!(
        shell.app.mouse,
        vec![(PaneId::Right, MouseEventKind::Drag(MouseButton::Left))]
    );
}

#[test]
fn the_pane_border_does_not_drag_while_the_diff_pane_is_hidden() {
    let mut shell = diff_pane_shell(true);
    render(&mut shell, 40, 10);
    let border = shell.areas()[1].x;

    shell.handle_event(mouse(MouseEventKind::Down(MouseButton::Left), border, 3));
    shell.handle_event(ctrl(KeyCode::Char('d')));
    shell.handle_event(mouse(MouseEventKind::Drag(MouseButton::Left), 30, 3));
    assert_eq!(shell.split(), Some(50));

    shell.handle_event(mouse(MouseEventKind::Down(MouseButton::Left), border, 3));
    shell.handle_event(mouse(MouseEventKind::Drag(MouseButton::Left), 30, 3));
    assert_eq!(shell.split(), Some(50));
}

#[test]
fn a_lost_release_does_not_keep_the_drag_swallowing_the_mouse() {
    let mut shell = Shell::new(StubApp::new());
    render(&mut shell, 40, 10);
    let border = shell.areas()[1].x;

    shell.handle_event(mouse(MouseEventKind::Down(MouseButton::Left), border, 3));
    shell.handle_event(mouse(MouseEventKind::ScrollDown, 30, 3));
    shell.handle_event(mouse(MouseEventKind::Drag(MouseButton::Left), 30, 3));
    assert_eq!(shell.split(), Some(50));
    assert_eq!(
        shell.app.mouse,
        vec![
            (PaneId::Right, MouseEventKind::ScrollDown),
            (PaneId::Right, MouseEventKind::Drag(MouseButton::Left)),
        ]
    );
}

/// The grip's rows, each with whether it is lit; lit, both border columns
/// are active, and unlit, each keeps its pane's border style.
fn grip(shell: &mut Shell<StubApp>) -> Vec<(u16, bool)> {
    let buffer = render(shell, 40, 10);
    let border = shell.areas()[1].x;
    let active = shell.app.theme.border_active.fg.unwrap();
    (0..buffer.area.height)
        .filter(|&y| buffer[(border - 1, y)].symbol() == "┃")
        .map(|y| {
            assert_eq!(buffer[(border, y)].symbol(), "┃");
            let lit = [border - 1, border].map(|x| buffer[(x, y)].fg == active);
            if lit != [true, true] {
                for x in [border - 1, border] {
                    assert_eq!(buffer[(x, y)].fg, buffer[(x, 1)].fg);
                }
            }
            (y, lit == [true, true])
        })
        .collect()
}

#[test]
fn hovering_the_pane_border_lights_the_grip() {
    let mut shell = Shell::new(StubApp::new());
    assert_eq!(grip(&mut shell), vec![(3, false), (4, false)]);
    let border = shell.areas()[1].x;

    shell.handle_event(mouse(MouseEventKind::Moved, border - 1, 7));
    assert_eq!(grip(&mut shell), vec![(3, true), (4, true)]);
    let buffer = render(&mut shell, 40, 10);
    assert_eq!(
        buffer[(border, 7)].fg,
        shell.app.theme.border_active.fg.unwrap()
    );
    assert!(shell.grip_lit());

    shell.handle_event(mouse(MouseEventKind::Moved, border + 3, 7));
    assert_eq!(grip(&mut shell), vec![(3, false), (4, false)]);
    assert!(!shell.grip_lit());
    assert_eq!(
        shell.app.mouse,
        vec![
            (PaneId::Left, MouseEventKind::Moved),
            (PaneId::Right, MouseEventKind::Moved),
        ]
    );
}

#[test]
fn no_grip_while_the_diff_pane_is_hidden() {
    let mut shell = diff_pane_shell(true);
    render(&mut shell, 40, 10);
    shell.handle_event(mouse(MouseEventKind::Moved, shell.areas()[1].x, 3));
    shell.handle_event(ctrl(KeyCode::Char('d')));
    assert!(!shell.grip_lit());
    let rows = buffer_text(&render(&mut shell, 40, 10));
    assert!(rows.iter().all(|row| !row.contains('┃')), "{rows:?}");
}
