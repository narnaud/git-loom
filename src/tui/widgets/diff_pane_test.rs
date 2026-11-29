use ratatui::{Terminal, backend::TestBackend, buffer::Buffer, widgets::Block};

use super::*;

fn render(pane: &mut DiffPane, lines: &[&str]) -> Buffer {
    let mut terminal = Terminal::new(TestBackend::new(10, 4)).unwrap();
    terminal
        .draw(|frame| {
            let lines = lines.iter().map(|l| Line::from(*l)).collect();
            pane.render(frame, frame.area(), lines, Block::bordered());
        })
        .unwrap();
    terminal.backend().buffer().clone()
}

fn rows(buffer: &Buffer) -> Vec<String> {
    (1..3)
        .map(|y| (1..9).map(|x| buffer[(x, y)].symbol()).collect())
        .collect()
}

fn render_rows(pane: &mut DiffPane) -> Vec<String> {
    rows(&render(pane, &["short", "0123456789abc"]))
}

#[test]
fn a_line_cut_at_the_right_edge_ends_in_the_mark() {
    let buffer = render(&mut DiffPane::new(), &["short", "0123456789abc"]);
    assert_eq!(buffer[(8, 1)].symbol(), " ");
    assert_eq!(buffer[(8, 2)].symbol(), CLIPPED_MARK);
}

#[test]
fn the_mark_blanks_the_wide_grapheme_it_cuts() {
    let buffer = render(&mut DiffPane::new(), &["123456界X"]);
    assert_eq!(rows(&buffer)[0], "123456 »");
}

#[test]
fn scrolling_right_stops_at_the_widest_line() {
    let mut pane = DiffPane::new();
    pane.scroll_across(9);
    assert_eq!(render_rows(&mut pane), ["        ", "56789abc"]);
}

#[test]
fn the_mark_follows_the_scroll() {
    let mut pane = DiffPane::new();
    pane.scroll_across(2);
    assert_eq!(render_rows(&mut pane), ["ort     ", "2345678»"]);
}

#[test]
fn reset_brings_the_text_back_to_the_first_column() {
    let mut pane = DiffPane::new();
    pane.scroll_across(3);
    render_rows(&mut pane);
    pane.reset();
    assert_eq!(render_rows(&mut pane)[1], "0123456»");
}
