use ratatui::{Terminal, backend::TestBackend, widgets::Block};

use super::*;

#[test]
fn a_line_cut_at_the_right_edge_ends_in_the_mark() {
    let backend = TestBackend::new(10, 4);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| {
            let lines = vec![Line::from("short"), Line::from("0123456789abc")];
            DiffPane::new().render(frame, frame.area(), lines, Block::bordered());
        })
        .unwrap();
    let buffer = terminal.backend().buffer();
    assert_eq!(buffer[(8, 1)].symbol(), " ");
    assert_eq!(buffer[(8, 2)].symbol(), CLIPPED_MARK);
}

#[test]
fn the_mark_blanks_the_wide_grapheme_it_cuts() {
    let backend = TestBackend::new(10, 4);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| {
            let lines = vec![Line::from("123456界X")];
            DiffPane::new().render(frame, frame.area(), lines, Block::bordered());
        })
        .unwrap();
    let buffer = terminal.backend().buffer();
    assert_eq!(buffer[(7, 1)].symbol(), " ");
    assert_eq!(buffer[(8, 1)].symbol(), CLIPPED_MARK);
}
