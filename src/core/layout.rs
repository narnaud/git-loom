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

/// The `--layout` of `git-loom-gui`'s arguments (without the program name);
/// every other argument is ignored.
// Only `gui::run` calls it.
#[cfg_attr(not(feature = "gui"), allow(dead_code))]
pub fn parse_gui_args<I>(args: I) -> Result<Option<PaneLayout>, String>
where
    I: IntoIterator,
    I::Item: AsRef<std::ffi::OsStr>,
{
    let mut args = args.into_iter();
    let mut found = None;
    while let Some(arg) = args.next() {
        let arg = arg.as_ref().to_string_lossy();
        let value = if arg == "--layout" {
            args.next()
                .map(|v| v.as_ref().to_string_lossy().into_owned())
        } else if let Some(value) = arg.strip_prefix("--layout=") {
            Some(value.to_string())
        } else {
            continue;
        };
        let value = value.ok_or("a value is required for '--layout <LAYOUT>'")?;
        let layout = PaneLayout::parse(&value).ok_or_else(|| {
            format!("invalid value '{value}' for '--layout <LAYOUT>' [possible values: side-by-side, stacked]")
        })?;
        if found.replace(layout).is_some() {
            return Err("the argument '--layout <LAYOUT>' cannot be used multiple times".into());
        }
    }
    Ok(found)
}

#[cfg(test)]
#[path = "layout_test.rs"]
mod tests;
