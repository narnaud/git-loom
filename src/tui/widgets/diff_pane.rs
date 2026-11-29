//! Scrollable text pane: clamped scroll, paragraph rendering, scrollbar.

use ratatui::{
    Frame,
    buffer::Buffer,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Paragraph},
};

use crate::tui::widgets::common::render_scrollbar;

const CLIPPED_MARK: &str = "»";

/// Scroll state for a text pane. Long lines clip; there is no wrapping.
pub(crate) struct DiffPane {
    scroll: u16,
    /// Visible content height of the last render, for page scrolling.
    page_height: u16,
}

impl DiffPane {
    pub fn new() -> Self {
        DiffPane {
            scroll: 0,
            page_height: 0,
        }
    }

    pub fn scroll(&self) -> u16 {
        self.scroll
    }

    pub fn set_scroll(&mut self, scroll: u16) {
        self.scroll = scroll;
    }

    /// Scroll by a signed amount, saturating at both ends (the render clamps
    /// to the content height).
    pub fn scroll_by(&mut self, delta: i32) {
        self.scroll = if delta < 0 {
            self.scroll.saturating_sub(delta.unsigned_abs() as u16)
        } else {
            self.scroll.saturating_add(delta as u16)
        };
    }

    pub fn reset(&mut self) {
        self.scroll = 0;
    }

    /// Scroll by one page (the height rendered last frame), up or down.
    pub fn scroll_page(&mut self, dir: i32) {
        self.scroll_by(dir * self.page_height.max(1) as i32);
    }

    /// Render `lines` scrolled, clamped so the last line stays at the bottom,
    /// plus a scrollbar when the content overflows.
    pub fn render(
        &mut self,
        frame: &mut Frame,
        area: Rect,
        lines: Vec<Line<'_>>,
        block: Block<'_>,
    ) {
        let inner_height = area.height.saturating_sub(2) as usize;
        self.page_height = inner_height as u16;
        let total = lines.len();
        let max_scroll = u16::try_from(total.saturating_sub(inner_height)).unwrap_or(u16::MAX);
        self.scroll = self.scroll.min(max_scroll);

        let inner = block.inner(area);
        let clipped: Vec<u16> = lines
            .iter()
            .skip(self.scroll as usize)
            .take(inner_height)
            .enumerate()
            .filter(|(_, line)| inner.width > 0 && line.width() > inner.width as usize)
            .map(|(row, _)| row as u16)
            .collect();

        let paragraph = Paragraph::new(lines).block(block).scroll((self.scroll, 0));
        frame.render_widget(paragraph, area);
        for row in clipped {
            put_mark(
                frame.buffer_mut(),
                inner.right() - 1,
                inner.y + row,
                CLIPPED_MARK,
            );
        }
        render_scrollbar(frame, area, total, inner_height, self.scroll as usize);
    }
}

/// Paints `mark` at `x`, blanking the leading cell of a wide grapheme it cuts in two.
fn put_mark(buffer: &mut Buffer, x: u16, y: u16, mark: &str) {
    if let Some(prev) = x.checked_sub(1)
        && Span::raw(buffer[(prev, y)].symbol()).width() > 1
    {
        buffer[(prev, y)].set_symbol(" ");
    }
    buffer.set_string(x, y, mark, Style::default().add_modifier(Modifier::DIM));
}

#[cfg(test)]
#[path = "diff_pane_test.rs"]
mod tests;
