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

const MORE_RIGHT: &str = "»";
const MORE_LEFT: &str = "«";

/// Scroll state for a text pane. Long lines clip; there is no wrapping.
pub(crate) struct DiffPane {
    scroll: u16,
    /// Leftmost visible column; clamped to the widest line on render.
    across: u16,
    /// Visible content height of the last render, for page scrolling.
    page_height: u16,
}

impl DiffPane {
    pub fn new() -> Self {
        DiffPane {
            scroll: 0,
            across: 0,
            page_height: 0,
        }
    }

    pub fn scroll(&self) -> u16 {
        self.scroll
    }

    #[cfg(test)]
    pub fn across(&self) -> u16 {
        self.across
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

    /// Scroll sideways by a signed number of columns, saturating at zero (the
    /// render clamps to the widest line).
    pub fn scroll_across(&mut self, delta: i32) {
        self.across = if delta < 0 {
            self.across.saturating_sub(delta.unsigned_abs() as u16)
        } else {
            self.across.saturating_add(delta as u16)
        };
    }

    pub fn reset(&mut self) {
        self.scroll = 0;
        self.across = 0;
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
        let inner = block.inner(area);
        let inner_height = area.height.saturating_sub(2) as usize;
        self.page_height = inner_height as u16;
        let total = lines.len();
        let max_scroll = u16::try_from(total.saturating_sub(inner_height)).unwrap_or(u16::MAX);
        self.scroll = self.scroll.min(max_scroll);
        let widest = lines.iter().map(Line::width).max().unwrap_or(0);
        let max_across =
            u16::try_from(widest.saturating_sub(inner.width as usize)).unwrap_or(u16::MAX);
        self.across = self.across.min(max_across);

        let mut marks = Vec::new();
        if inner.width > 0 {
            let (across, width) = (self.across as usize, inner.width as usize);
            for (row, line) in lines
                .iter()
                .skip(self.scroll as usize)
                .take(inner_height)
                .enumerate()
            {
                let y = inner.y + row as u16;
                let text = line.width();
                if across > 0 && text > 0 {
                    marks.push((inner.x, y, MORE_LEFT));
                }
                if text > across + width {
                    marks.push((inner.right() - 1, y, MORE_RIGHT));
                }
            }
        }

        let paragraph = Paragraph::new(lines)
            .block(block)
            .scroll((self.scroll, self.across));
        frame.render_widget(paragraph, area);
        for (x, y, mark) in marks {
            put_mark(frame.buffer_mut(), x, y, mark);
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
