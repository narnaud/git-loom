//! How a front-end arranges its panes (Specs 020 and 024).

use clap::{Args, ValueEnum};

/// The two arrangements of a front-end's panes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum PaneLayout {
    #[default]
    SideBySide,
    Stacked,
}

impl PaneLayout {
    pub fn as_str(self) -> &'static str {
        match self {
            PaneLayout::SideBySide => "side-by-side",
            PaneLayout::Stacked => "stacked",
        }
    }

    /// Reads the two names of [`PaneLayout::as_str`] and nothing else.
    pub fn parse(text: &str) -> Option<PaneLayout> {
        match text {
            "side-by-side" => Some(PaneLayout::SideBySide),
            "stacked" => Some(PaneLayout::Stacked),
            _ => None,
        }
    }

    pub fn flipped(self) -> PaneLayout {
        match self {
            PaneLayout::SideBySide => PaneLayout::Stacked,
            PaneLayout::Stacked => PaneLayout::SideBySide,
        }
    }
}

/// The `--layout` option, flattened into each command that takes it.
#[derive(Args, Clone, Copy, Debug, Default)]
pub struct LayoutArg {
    /// Arrange the panes `stacked` or `side-by-side` for this run
    #[arg(long, value_name = "LAYOUT")]
    pub layout: Option<PaneLayout>,
}

#[cfg(test)]
#[path = "layout_test.rs"]
mod tests;
