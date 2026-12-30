//! The window of git-loom, which `git-loom-gui` runs (Spec 024).

mod board;
mod commands;
mod diff;
mod drag;
mod forms;
mod hunks;
mod model;
mod paused;
mod recent;
mod repositories;
mod state;
mod window;
mod worktrees;

use std::io::Write;

use crate::core::weave::SEQUENCE_EDITOR;
use crate::gui::recent::Recent;
use crate::gui::state::State;

/// The window and its types, generated from `ui/app.slint`.
#[allow(clippy::all)]
mod ui {
    slint::include_modules!();
}

/// Run `git-loom-gui` on the arguments of the process, and exit with its
/// status.
pub fn run() -> ! {
    crate::core::process::hide_child_consoles();
    // A rebase names the running executable as git's sequence editor
    // (`git::loom_exe_path`): that call is the CLI's to answer, here too.
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == SEQUENCE_EDITOR)
    {
        crate::cli::run()
    }
    // Every git the window starts would follow them, whatever repository or
    // worktree the window went to.
    for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] {
        // SAFETY: the process has no other thread yet.
        unsafe { std::env::remove_var(name) };
    }
    let layout = match crate::core::layout::parse_gui_args(std::env::args_os().skip(1)) {
        Ok(layout) => layout,
        Err(message) => {
            let _ = writeln!(std::io::stderr(), "error: {message}");
            std::process::exit(2)
        }
    };
    let git = crate::git::check_git_version();
    let state = State::launch(git, layout, Recent::of_user());
    let code = match window::run(state) {
        Ok(()) => 0,
        Err(error) => {
            // Not `eprintln!`, which panics on a stderr whose reader is gone.
            let _ = writeln!(std::io::stderr(), "git-loom-gui: {error}");
            1
        }
    };
    std::process::exit(code)
}
