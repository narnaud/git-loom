//! The command line: its clap definition and the dispatch to the commands.

use crate::agent::AgentKind;
use crate::core::hunk_select::HunkArgs;
use crate::core::layout::LayoutArg;
use crate::core::{agent_mode, graph, msg, repo, trace_log, transaction, weave};
use crate::{
    absorb, add, agent, branch, commit, completions, diff, drop, fold, git, gui_launch, init,
    merge, push, resume, reword, show, split, status, swap, switch, trace, tui, unmerge, update,
    worktree,
};

use std::ffi::OsString;
use std::io::IsTerminal;
use std::sync::OnceLock;

use anyhow::Context;
use clap::builder::styling::{AnsiColor, Styles};
use clap::{Args, CommandFactory, FromArgMatches, Parser, Subcommand, ValueEnum};
use colored::control;

#[derive(ValueEnum, Clone, Copy)]
enum ThemeArg {
    /// Detect from terminal background color (default to dark if undetectable)
    Auto,
    /// Dark terminal background
    Dark,
    /// Light terminal background
    Light,
}

/// Terminal background the colors are tuned for.
#[derive(Clone, Copy, PartialEq)]
enum ThemeMode {
    Dark,
    Light,
}

// Help templates. `{h}`, `{l}` and `{p}` are the header, literal and
// placeholder styles and `{r}` resets; `apply_styles` substitutes them so the
// help output follows the terminal background and `--no-color`.
const ABOUT: &str = "\
{p}Weave your branches together{r}
Checkout the full docs here: https://narnaud.github.io/git-loom/";

const HELP_TEMPLATE: &str =
    "{about-with-newline}\n{usage-heading} {usage}{after-help}\n\n{h}Options:{r}\n{options}\n";

// Grouped command help, replacing clap's flat command list.
const GROUPED_COMMANDS: &str = "\
{h}Workflow:{r}
  {l}init{r}              Initialize a new integration branch
  {l}update{r}, {l}up{r}        Pull-rebase and update submodules
  {l}push{r}, {l}pr{r}          Push a branch to remote
  {l}agent{r}             Install the loom skill for AI agents

{h}Staging:{r}
  {l}add{r}               Stage files using short IDs or paths [{l}-p{r} for interactive hunks]

{h}Commits:{r}
  {l}commit{r}, {l}ci{r}        Create a commit on a feature branch [{l}-p{r} for interactive hunks]
  {l}fold{r}              Amend, fixup, or move commits [{l}-p{r} for interactive hunks] [{l}amend{r}, {l}fixup{r}, {l}mv{r}, {l}rub{r}]
  {l}absorb{r}            Auto-distribute changes into originating commits
  {l}split{r}             Split a commit into two [{l}-p{r} for interactive hunks]
  {l}swap{r}              Swap two commits
  {l}reword{r}, {l}rw{r}        Reword a commit message or rename a branch
  {l}drop{r}, {l}rm{r}          Drop a change, commit, or branch

{h}Branches:{r}
  {l}branch{r}, {l}br{r}        Create a feature branch
  {l}merge{r}             Merge an existing branch into integration
  {l}unmerge{r}           Remove a branch from integration (keeps the ref)
  {l}switch{r}, {l}sw{r}        Switch to any branch for testing (without merging)
  {l}worktree{r}, {l}wt{r}      Manage worktrees, each with its own integration branch (list by default, new, drop, path)

{h}Inspection:{r}
  {l}status{r}            Show the branch-aware status ({p}default{r} command)
  {l}tui{r}               Interactive status TUI (tree + diff, with actions)
  {l}gui{r}               Open the window (board + diff, with actions)
  {l}show{r}, {l}sh{r}          Show commit details (like git show)
  {l}diff{r}, {l}di{r}          Show a diff using short IDs (like git diff)
  {l}trace{r}             Show the latest command trace

{h}Recovery:{r}
  {l}continue{r}, {l}cont{r}    Resume a paused operation after resolving conflicts
  {l}abort{r}             Cancel a paused operation and restore original state";

/// Style palette for the help output. Yellow is unreadable on a light
/// background, so headers move to blue and placeholders to magenta there.
/// Returns a plain palette (no escapes at all) when colors are disabled.
fn help_styles(mode: ThemeMode, color: bool) -> Styles {
    if !color {
        return Styles::plain();
    }
    let (header, literal, placeholder) = match mode {
        ThemeMode::Dark => (AnsiColor::Yellow, AnsiColor::Green, AnsiColor::Blue),
        ThemeMode::Light => (AnsiColor::Blue, AnsiColor::Green, AnsiColor::Magenta),
    };
    Styles::styled()
        .header(header.on_default().bold())
        .usage(header.on_default().bold())
        .literal(literal.on_default())
        .placeholder(placeholder.on_default())
}

/// Substitute the style markers of a help template.
fn apply_styles(template: &str, styles: &Styles) -> String {
    let header = styles.get_header();
    template
        .replace("{h}", &header.to_string())
        .replace("{l}", &styles.get_literal().to_string())
        .replace("{p}", &styles.get_placeholder().to_string())
        .replace("{r}", &format!("{header:#}"))
}

#[derive(Parser)]
#[command(name = "git-loom", version)]
struct Cli {
    /// Disable colored output
    #[arg(long, global = true)]
    no_color: bool,

    /// Machine-readable JSON status output for AI agents (see also LOOM_AGENT)
    #[arg(long, global = true)]
    agent: bool,

    /// Color theme for graph output
    #[arg(long, global = true, default_value = "auto")]
    theme: ThemeArg,

    /// Show files changed in each commit (optionally filtered to specific commits)
    #[arg(short = 'f', long = "files", num_args = 0.., hide = true)]
    files: Option<Vec<String>>,

    /// Number of commits to show at and before the base (default: loom.statusContext, else 1)
    #[arg(short = 'n', long = "context", value_name = "N", hide = true)]
    context: Option<usize>,

    /// Show all branches including hidden ones (those matching loom.hideBranchPattern)
    #[arg(short = 'a', long = "all", hide = true)]
    all: bool,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    // -- Workflow --
    /// Initialize a new integration branch tracking a remote
    Init {
        /// Branch name (defaults to "integration")
        name: Option<String>,
    },
    /// Pull-rebase the integration branch and update submodules
    #[command(visible_alias = "up")]
    Update {
        /// Branch to update from its remote branch first (name or short ID)
        branch: Option<String>,
        /// Remove merged and gone branches without asking
        #[arg(short, long)]
        yes: bool,
    },
    /// Push a feature branch to remote and optionally create a PR or Gerrit review
    #[command(visible_alias = "pr")]
    Push {
        /// Branch name or short ID (if not provided, will prompt interactively)
        branch: Option<String>,
        /// Push branch without creating a PR or Gerrit review
        #[arg(long)]
        no_pr: bool,
        /// Push with --force instead of --force-with-lease --force-if-includes
        #[arg(short = 'f', long)]
        force: bool,
        /// Title of the PR created for this branch (default: its lone commit's subject, else asked)
        #[arg(long, conflicts_with = "no_pr")]
        title: Option<String>,
        /// Mark this branch's PR as a draft, or its Gerrit review as work in progress
        #[arg(long, visible_alias = "wip", conflicts_with = "no_pr")]
        draft: bool,
    },
    /// Set up AI agent integration
    Agent(AgentCmd),

    // -- Staging --
    /// Stage files using short IDs, paths, or 'zz' for all
    Add {
        /// Files to stage (short IDs, filenames, or 'zz' for all)
        #[arg(num_args = 0..)]
        files: Vec<String>,
        /// Select hunks to stage: a picker, or `--hunks` from its listing
        #[arg(short = 'p', long = "patch")]
        patch: bool,
        /// Hunk ids from a `-p` listing, instead of picking them interactively
        // One `--hunks` per id; see `fold`.
        #[arg(long = "hunks", requires = "patch", requires = "hunks_from")]
        hunks: Vec<String>,
        /// Fingerprint of the listing `--hunks` was taken from
        #[arg(long = "hunks-from", requires = "hunks")]
        hunks_from: Option<String>,
        /// Arguments forwarded verbatim to `git add` (everything after `--`)
        #[arg(last = true, num_args = 0.., allow_hyphen_values = true, value_name = "GIT_ARG")]
        git_args: Vec<String>,
    },

    // -- Commits --
    /// Create a commit on a feature branch without leaving integration
    #[command(visible_alias = "ci")]
    Commit {
        /// Target feature branch (name or short ID)
        #[arg(short = 'b', long = "branch")]
        branch: Option<String>,
        /// Make a loose commit on the integration branch, skipping the branch prompt
        // `-i` is the pre-#373 spelling, kept hidden and undocumented on purpose.
        #[arg(
            short = 'l',
            long = "loose",
            short_alias = 'i',
            conflicts_with = "branch"
        )]
        loose: bool,
        /// Commit message (if not provided, opens editor)
        #[arg(short, long)]
        message: Option<String>,
        /// Select hunks to stage before committing: a picker, or `--hunks`
        #[arg(short = 'p', long = "patch")]
        patch: bool,
        /// Hunk ids from a `-p` listing, instead of picking them interactively
        // One `--hunks` per id; see `fold`.
        #[arg(long = "hunks", requires = "patch", requires = "hunks_from")]
        hunks: Vec<String>,
        /// Fingerprint of the listing `--hunks` was taken from
        #[arg(long = "hunks-from", requires = "hunks")]
        hunks_from: Option<String>,
        /// Files to stage (short IDs, filenames, or 'zz' for all), none for all tracked changes
        files: Vec<String>,
        /// Arguments forwarded verbatim to `git commit` (everything after `--`)
        #[arg(last = true, num_args = 0.., allow_hyphen_values = true, value_name = "GIT_ARG")]
        git_args: Vec<String>,
    },
    /// Fold source(s) into a target (amend files, fixup commits, move commits, move files between commits)
    #[command(visible_aliases = ["amend", "fixup", "mv", "rub"])]
    Fold {
        /// Create a new branch from the source commit(s) and move them there
        #[arg(short = 'c', long = "create")]
        create: bool,
        /// Select hunks to fold: a picker, or `--hunks` from its listing
        #[arg(short = 'p', long = "patch", conflicts_with = "create")]
        patch: bool,
        /// Move the source commit(s) directly above this commit
        #[arg(long, value_name = "COMMIT", conflicts_with_all = ["below", "create", "patch"])]
        above: Option<String>,
        /// Move the source commit(s) directly below this commit
        #[arg(long, value_name = "COMMIT", conflicts_with_all = ["create", "patch"])]
        below: Option<String>,
        /// Hunk ids from a `-p` listing, instead of picking them interactively
        // No `value_delimiter`: a path may contain a comma, so it is one
        // `--hunks` per id, and `hunk_select` refuses a comma list.
        #[arg(long = "hunks", requires = "patch", requires = "hunks_from")]
        hunks: Vec<String>,
        /// Fingerprint of the listing `--hunks` was taken from
        #[arg(long = "hunks-from", requires = "hunks")]
        hunks_from: Option<String>,
        /// Source(s) and target: files, commits, or branches (last arg is the target, unless --above/--below names it)
        #[arg(required = true, num_args = 1..)]
        args: Vec<String>,
        /// Arguments forwarded verbatim to the `git commit` fold runs (everything after `--`)
        #[arg(last = true, num_args = 0.., allow_hyphen_values = true, value_name = "GIT_ARG")]
        git_args: Vec<String>,
    },
    /// Absorb working tree changes into the commits that introduced them
    Absorb {
        /// Show what would be absorbed without making changes
        #[arg(short = 'n', long)]
        dry_run: bool,
        /// Files to restrict absorption to (default: all tracked changed files)
        files: Vec<String>,
        /// Arguments forwarded verbatim to the `git commit` of each `fixup!` commit absorb makes (everything after `--`)
        #[arg(last = true, num_args = 0.., allow_hyphen_values = true, value_name = "GIT_ARG")]
        git_args: Vec<String>,
    },
    /// Split a commit into two sequential commits
    Split {
        /// Commit hash, short ID, or HEAD
        target: String,
        /// Message for the first commit (prompts if omitted)
        #[arg(short, long)]
        message: Option<String>,
        /// Pick hunks for the first commit: a picker, or `--hunks`
        #[arg(short = 'p', long = "patch")]
        patch: bool,
        /// Hunk ids from a `-p` listing, instead of picking them interactively
        // One `--hunks` per id; see `fold`.
        #[arg(long = "hunks", requires = "patch", requires = "hunks_from")]
        hunks: Vec<String>,
        /// Fingerprint of the listing `--hunks` was taken from
        #[arg(long = "hunks-from", requires = "hunks")]
        hunks_from: Option<String>,
        /// Files for the first commit (shows interactive picker if omitted)
        files: Vec<String>,
        /// Arguments forwarded verbatim to both `git commit`s split makes (everything after `--`)
        #[arg(last = true, num_args = 0.., allow_hyphen_values = true, value_name = "GIT_ARG")]
        git_args: Vec<String>,
    },
    /// Reword a commit message or rename a branch
    #[command(visible_alias = "rw")]
    Reword {
        /// Branch name, shortID, or commit hash
        target: String,
        /// New message or branch name (if not provided, opens editor for commits)
        #[arg(short, long)]
        message: Option<String>,
        /// Arguments forwarded verbatim to the `git commit --amend` of a commit reword (everything after `--`)
        #[arg(last = true, num_args = 0.., allow_hyphen_values = true, value_name = "GIT_ARG")]
        git_args: Vec<String>,
    },
    /// Swap two commits within the same sequence
    Swap {
        /// First commit hash or short ID
        a: String,
        /// Second commit hash or short ID
        b: String,
    },
    /// Drop a local change, a commit, or a branch from history
    #[command(visible_alias = "rm")]
    Drop {
        /// Commit hash, branch name, file, short ID, or `zz`; several files at once
        #[arg(required = true)]
        targets: Vec<String>,
        /// Skip confirmation prompt
        #[arg(short, long)]
        yes: bool,
    },

    // -- Branches --
    /// Create a feature branch
    #[command(visible_alias = "br")]
    Branch {
        /// Branch name (if not provided, will prompt interactively)
        name: Option<String>,

        /// Git's start point, only taken to refuse it with a hint naming `--on`
        #[arg(hide = true)]
        start_point: Option<String>,

        /// Where the new branch starts (default: the upstream base)
        ///
        /// A woven branch: stack on its tip, starting empty. A commit inside a
        /// branch: the new branch ends at it and takes it and the commits below
        /// it, and that branch stacks on the new one. A loose commit, or a branch
        /// whose tip is one: the loose commits up to it become the new branch.
        #[arg(long = "on", value_name = "BRANCH|COMMIT")]
        on: Option<String>,
    },

    /// Merge an existing branch into the integration branch
    Merge {
        /// Branch name (if not provided, shows interactive picker)
        branch: Option<String>,

        /// Also show remote branches without a local counterpart
        #[arg(short = 'a', long = "all")]
        all: bool,

        /// Merge a pull request (GitHub), merge request (GitLab) or change
        /// (Gerrit), fetched into a local `pr/<NUMBER>`
        #[arg(long, value_name = "NUMBER", conflicts_with_all = ["all", "branch"])]
        pr: Option<u64>,

        /// The branch is someone else's: never rewrite or push it
        #[arg(long, conflicts_with = "pr")]
        foreign: bool,
    },

    /// Remove a branch from the integration branch (keeps the branch ref)
    Unmerge {
        /// Branch name or short ID (if not provided, shows interactive picker)
        branch: Option<String>,
    },

    /// Switch to any branch for testing without merging it into the integration branch
    #[command(visible_alias = "sw")]
    Switch {
        /// Branch name or short ID (if not provided, shows interactive picker)
        branch: Option<String>,
    },

    /// Manage worktrees, each with its own integration branch (lists them by default)
    #[command(visible_alias = "wt")]
    Worktree {
        #[command(subcommand)]
        action: Option<WorktreeAction>,
    },

    // -- Inspection --
    /// Interactive status TUI: browse the tree, view diffs, and run actions
    Tui {
        #[command(flatten)]
        layout: LayoutArg,
    },
    /// Open the window on the integration branch (`git-loom-gui`)
    Gui {
        #[command(flatten)]
        layout: LayoutArg,
    },
    /// Show the branch-aware status
    Status {
        /// Show files changed in each commit (optionally filtered to specific commits)
        #[arg(short = 'f', long = "files", num_args = 0.., value_name = "COMMIT")]
        files: Option<Vec<String>>,
        /// Number of commits to show at and before the base (default: loom.statusContext, else 1)
        #[arg(short = 'n', long = "context", value_name = "N")]
        context: Option<usize>,
        /// Show all branches including hidden ones (those matching loom.hideBranchPattern)
        #[arg(short = 'a', long = "all")]
        all: bool,
    },
    /// Show the diff and metadata for a commit (like `git show`)
    #[command(visible_alias = "sh")]
    Show {
        /// Commit hash, branch name, or short ID (defaults to the last commit on the current branch)
        target: Option<String>,
        /// Arguments forwarded verbatim to `git show` (everything after `--`)
        #[arg(last = true, num_args = 0.., allow_hyphen_values = true, value_name = "GIT_ARG")]
        git_args: Vec<String>,
    },
    /// Show a diff using short IDs (like `git diff`)
    #[command(visible_alias = "di")]
    Diff {
        /// Files, commits, or commit ranges (short IDs supported, e.g. `ma`, `d0`, `d0..3a`)
        #[arg(num_args = 0..)]
        args: Vec<String>,
        /// Show staged changes (index vs HEAD)
        #[arg(long = "staged", visible_alias = "cached", conflicts_with = "all")]
        staged: bool,
        /// Show all changes, both staged and unstaged (working tree vs HEAD)
        #[arg(short = 'a', long = "all")]
        all: bool,
        /// Show what you changed in a branch or commit since it was pushed
        #[arg(long, conflicts_with_all = ["staged", "all"])]
        remote: bool,
        /// Arguments forwarded verbatim to `git diff` (everything after `--`)
        #[arg(last = true, num_args = 0.., allow_hyphen_values = true, value_name = "GIT_ARG")]
        git_args: Vec<String>,
    },
    /// Show the latest command trace
    Trace,

    // -- Recovery --
    /// Resume a paused loom operation after resolving conflicts
    #[command(visible_alias = "cont")]
    Continue,
    /// Cancel a paused loom operation and restore original state
    Abort,

    // -- Hidden --
    /// Generate shell completions (powershell, clink, bash, zsh, fish)
    #[command(hide = true)]
    Completions {
        /// Shell to generate completions for (powershell, clink, bash, zsh, fish)
        shell: String,
    },
    /// Internal: used as GIT_SEQUENCE_EDITOR to write a pre-generated todo file
    #[command(name = weave::SEQUENCE_EDITOR, hide = true)]
    InternalWriteTodo {
        /// Path to the source file containing the todo content
        #[arg(long = "source")]
        source: String,
        /// Path to the git rebase todo file (provided by git)
        todo_file: String,
    },
}

#[derive(Args)]
struct AgentCmd {
    #[command(subcommand)]
    action: AgentAction,
}

#[derive(Subcommand)]
enum AgentAction {
    /// Install the loom skill for an AI agent
    Install {
        /// AI agent to install the skill for
        // Named `kind`, not `agent`: the global `--agent` flag already owns
        // that clap id and the two would collide inside this subcommand.
        #[arg(value_enum, default_value = "claude", value_name = "AGENT")]
        kind: AgentKind,

        /// Install into the repository (e.g. .claude/skills/) instead of the home directory
        #[arg(long, conflicts_with = "dir")]
        project: bool,

        /// Override the install base directory (the skills/git-loom/SKILL.md suffix is appended)
        #[arg(long, hide = true)]
        dir: Option<std::path::PathBuf>,
    },
}

#[derive(Subcommand)]
enum WorktreeAction {
    /// Create the worktree <dir>-<name> beside the main one, on integration-<name>
    New {
        /// Worktree name
        name: String,
    },

    /// List the worktrees with their short IDs
    #[command(visible_alias = "ls")]
    List,

    /// Remove a worktree, and its branch when no commit would be lost
    #[command(visible_alias = "rm")]
    Drop {
        /// Worktree short ID, name, branch, or path
        worktree: String,
        /// Skip confirmation prompt
        #[arg(short, long)]
        yes: bool,
    },

    /// Print a worktree's path
    Path {
        /// Worktree short ID, name, branch, or path (defaults to the main
        /// worktree from a linked one, else a picker)
        worktree: Option<String>,
    },
}

/// Run `git-loom` on the arguments of the process, and exit with its status.
pub fn run() -> ! {
    let cli = parse_cli(&std::env::args_os().collect::<Vec<_>>());

    // Explicit opt-in only — never inferred from a missing terminal. The
    // sequence-editor subprocess is excluded: it inherits LOOM_AGENT from its
    // parent loom process, but its stderr flows through git and must stay clean.
    // `completions` too: its script is for a shell to source, never an agent.
    let never_agent = matches!(
        cli.command,
        Some(Command::InternalWriteTodo { .. }) | Some(Command::Completions { .. })
    );
    agent_mode::set(
        !never_agent
            && (cli.agent
                || std::env::var_os("LOOM_AGENT").is_some_and(|v| !v.is_empty() && v != "0")),
    );

    if !colors_enabled(cli.no_color, msg::human_stream_is_terminal()) {
        control::set_override(false);
    }

    // Completions don't need git, handle before version check
    if let Some(Command::Completions { shell }) = cli.command {
        finish_and_exit(completions::run(shell));
    }

    // The sequence-editor child of a rebase: its parent already checked git,
    // and it is never trace-logged nor blocked by the paused operation.
    if let Some(Command::InternalWriteTodo { source, todo_file }) = &cli.command {
        finish_and_exit(handle_write_todo(source, todo_file));
    }

    // Agent setup needs no git or repo either (unless --project), works while
    // an operation is paused, and is never trace-logged.
    if let Some(Command::Agent(cmd)) = cli.command {
        let result = match cmd.action {
            AgentAction::Install { kind, project, dir } => agent::install::run(kind, project, dir),
        };
        finish_and_exit(result);
    }

    // The window is another executable, which checks git and the repo itself.
    if let Some(Command::Gui { layout }) = cli.command {
        finish_and_exit(gui_launch::run(layout.layout));
    }

    if let Err(e) = git::check_git_version() {
        finish_and_exit(Err(e));
    }

    // Initialize logger for commands that modify the repo (skip for
    // Status/Trace/Show which are read-only). Tui browsing is read-only too; it
    // initializes the logger itself when an action runs.
    let should_log = !matches!(
        cli.command,
        Some(Command::Trace)
            | Some(Command::Show { .. })
            | Some(Command::Diff { .. })
            | Some(Command::Tui { .. })
    );
    if should_log && let Ok(repo) = repo::open_repo() {
        let git_dir = repo.path().to_path_buf();
        let cmd_line = std::env::args().collect::<Vec<_>>().join(" ");
        let resuming = matches!(cli.command, Some(Command::Abort) | Some(Command::Continue));
        trace_log::init(&git_dir, &cmd_line, resuming);
    }

    // Check for a paused loom operation and block most commands if one exists.
    // Exempt: show, trace, continue, abort, tui (it opens on the paused
    // operation), worktree list/path.
    let is_exempt = matches!(
        cli.command,
        Some(Command::Show { .. })
            | Some(Command::Tui { .. })
            | Some(Command::Diff { .. })
            | Some(Command::Trace)
            | Some(Command::Continue)
            | Some(Command::Abort)
            | Some(Command::Worktree {
                action: None | Some(WorktreeAction::List | WorktreeAction::Path { .. })
            })
    );
    if !is_exempt
        && let Ok(repo) = repo::open_repo()
        && let Err(e) = transaction::refuse_if_paused(repo.path())
    {
        finish_and_exit(Err(e));
    }

    // The status TUI is a full-screen terminal UI — same rule as the hunk
    // pickers (a guard in tui::app::run backstops future call paths).
    if agent_mode::enabled() && matches!(cli.command, Some(Command::Tui { .. })) {
        finish_and_exit(Err(anyhow::anyhow!(
            "the TUI is interactive and unavailable in agent mode\n\
             Use `loom status` instead"
        )));
    }

    let theme = graph_theme(resolve_theme_mode(cli.theme));

    let result = match cli.command {
        None => status::run(cli.files, cli.context, cli.all, theme),
        Some(Command::Status {
            files,
            context,
            all,
        }) => status::run(files, context, all, theme),
        Some(Command::Tui { layout }) => tui::app::run(theme, layout.layout),
        Some(Command::Init { name }) => init::run(name),
        Some(Command::Add {
            files,
            patch,
            hunks,
            hunks_from,
            git_args,
        }) => add::run(
            files,
            patch,
            HunkArgs::new(hunks, hunks_from),
            git_args,
            &theme,
        ),
        Some(Command::Switch { branch }) => switch::run(branch),
        Some(Command::Worktree { action }) => match action {
            Some(WorktreeAction::New { name }) => worktree::new::run(name),
            None | Some(WorktreeAction::List) => worktree::list::run(&theme),
            Some(WorktreeAction::Drop { worktree, yes }) => worktree::drop::run(worktree, yes),
            Some(WorktreeAction::Path { worktree }) => worktree::path::run(worktree),
        },
        Some(Command::Branch {
            start_point: Some(at),
            on,
            ..
        }) => Err(match on {
            None => anyhow::anyhow!(
                "`loom branch` takes no start point\nUse `--on {}`",
                git::shell_quote(&at)
            ),
            Some(_) => anyhow::anyhow!(
                "`loom branch` takes no start point besides `--on`\nRemove the extra argument `{}`",
                git::shell_quote(&at)
            ),
        }),
        Some(Command::Branch { name, on, .. }) => branch::run(name, on),
        Some(Command::Merge {
            pr: Some(number), ..
        }) => merge::run_pull_request(number),
        Some(Command::Merge {
            branch,
            all,
            foreign: true,
            ..
        }) => merge::run_foreign(branch, all),
        Some(Command::Merge { branch, all, .. }) => merge::run(branch, all),
        Some(Command::Unmerge { branch }) => unmerge::run(branch),
        Some(Command::Reword {
            target,
            message,
            git_args,
        }) => reword::run(target, message, git_args),
        Some(Command::Commit {
            branch,
            loose,
            message,
            patch,
            hunks,
            hunks_from,
            files,
            git_args,
        }) => commit::run(
            branch,
            loose,
            message,
            patch.then_some(HunkArgs::new(hunks, hunks_from)),
            files,
            git_args,
            &theme,
        ),
        Some(Command::Swap { a, b }) => swap::run(a, b),
        Some(Command::Drop { targets, yes }) => drop::run(targets, yes),
        Some(Command::Absorb {
            dry_run,
            files,
            git_args,
        }) => absorb::run(dry_run, files, git_args),
        Some(Command::Show { target, git_args }) => show::run(target, git_args),
        Some(Command::Diff {
            args,
            remote: true,
            git_args,
            ..
        }) => diff::run_remote(args, git_args),
        Some(Command::Diff {
            args,
            staged,
            all,
            git_args,
            ..
        }) => diff::run(args, staged, all, git_args),
        Some(Command::Split {
            target,
            message,
            patch,
            hunks,
            hunks_from,
            files,
            git_args,
        }) => split::run(
            target,
            message,
            patch,
            HunkArgs::new(hunks, hunks_from),
            files,
            git_args,
            &theme,
        ),
        Some(Command::Push {
            branch,
            no_pr,
            force,
            title,
            draft,
        }) => push::run(branch, no_pr, force, title, draft),
        Some(Command::Update { branch, yes }) => update::run(branch, yes),
        Some(Command::Fold {
            create,
            patch,
            above,
            below,
            hunks,
            hunks_from,
            args,
            git_args,
        }) => {
            let anchor = above
                .map(fold::Anchor::Above)
                .or(below.map(fold::Anchor::Below));
            fold::run(
                create,
                patch,
                anchor,
                HunkArgs::new(hunks, hunks_from),
                args,
                git_args,
                &theme,
            )
        }
        Some(Command::Trace) => trace::run(),
        Some(Command::Continue) => resume::continue_run(),
        Some(Command::Abort) => resume::abort_run(),
        Some(Command::Completions { .. })
        | Some(Command::Agent(_))
        | Some(Command::Gui { .. })
        | Some(Command::InternalWriteTodo { .. }) => unreachable!(),
    };

    trace_log::finalize();

    finish_and_exit(result);
}

/// Report the command result and exit.
///
/// In agent mode the last line of stdout is always a single JSON status (see
/// spec 019); prompts answered structurally (the `NeedsInput` marker) skip the
/// human error line because the JSON is the message.
fn finish_and_exit(result: anyhow::Result<()>) -> ! {
    if agent_mode::enabled() {
        // Advisory only, and before `finish` so the notice reaches the JSON
        // `messages`: an agent that loaded a stale skill cannot notice a newer
        // one by itself (spec 019).
        agent::install::report_outdated_skills();
        if let Err(e) = &result
            && e.downcast_ref::<agent_mode::NeedsInput>().is_none()
        {
            msg::error(&e.to_string());
        }
        std::process::exit(agent_mode::finish(&result));
    }
    if let Err(e) = result {
        msg::error(&e.to_string());
        std::process::exit(1);
    }
    std::process::exit(0);
}

/// Build the CLI and parse `args`. The help text is generated here rather than
/// in the derive attributes because clap renders it while parsing, before
/// `run` gets a chance to look at `--no-color` or the terminal background.
fn parse_cli(args: &[OsString]) -> Cli {
    // Clap renders help on stdout whatever agent mode does with the rest.
    let color = colors_enabled(
        args.iter().any(|arg| arg == "--no-color"),
        std::io::stdout().is_terminal(),
    );
    // Only a colored help needs a theme. Resolving it unconditionally would
    // also pin the one-shot detection here, before `run` has read `--agent`,
    // and make every piped run pay a terminal query for a color it discards.
    let mode = if color {
        resolve_theme_mode(early_theme(args))
    } else {
        ThemeMode::Dark
    };
    let styles = help_styles(mode, color);
    let mut command = Cli::command()
        .styles(styles.clone())
        .about(apply_styles(ABOUT, &styles))
        .after_help(apply_styles(GROUPED_COMMANDS, &styles))
        .help_template(apply_styles(HELP_TEMPLATE, &styles));
    if !color {
        command = command.color(clap::ColorChoice::Never);
    }
    let matches = command
        .try_get_matches_from_mut(args)
        .unwrap_or_else(|err| err.exit());
    let cli = Cli::from_arg_matches(&matches).unwrap_or_else(|err| err.exit());
    // The hidden top-level -f/-n/-a are `status` shortcuts that any other
    // command would silently drop. Not `args_conflicts_with_subcommands`: it
    // also rejects the global flags (`loom --no-color status`).
    if let Some(name) = matches.subcommand_name() {
        let shortcut = [
            ("--files", cli.files.is_some()),
            ("--context", cli.context.is_some()),
            ("--all", cli.all),
        ]
        .into_iter()
        .find_map(|(flag, set)| set.then_some(flag));
        if let Some(flag) = shortcut {
            command
                .error(
                    clap::error::ErrorKind::ArgumentConflict,
                    format!("the subcommand '{name}' cannot be used with '{flag}'"),
                )
                .exit();
        }
    }
    cli
}

/// Whether colored output should be emitted at all. `is_terminal` is the
/// probe of whichever stream the text goes to: help is always stdout, while
/// runtime output follows agent mode onto stderr.
fn colors_enabled(no_color: bool, is_terminal: bool) -> bool {
    !no_color
        && std::env::var_os("NO_COLOR").is_none()
        && std::env::var_os("TERM").is_none_or(|v| v != "dumb")
        && is_terminal
}

/// Read `--theme` from the raw args, for the same reason as `parse_cli`.
/// Unknown values fall back to `Auto`; clap reports them during the real parse.
fn early_theme(args: &[OsString]) -> ThemeArg {
    let mut rest = args.iter().skip(1).filter_map(|arg| arg.to_str());
    while let Some(arg) = rest.next() {
        let value = match arg.strip_prefix("--theme") {
            Some("") => rest.next(),
            Some(tail) => tail.strip_prefix("="),
            None => continue,
        };
        if let Some(value) = value
            && let Ok(theme) = ThemeArg::from_str(value, true)
        {
            return theme;
        }
    }
    ThemeArg::Auto
}

fn resolve_theme_mode(arg: ThemeArg) -> ThemeMode {
    match arg {
        ThemeArg::Dark => ThemeMode::Dark,
        ThemeArg::Light => ThemeMode::Light,
        ThemeArg::Auto => detect_theme_mode(),
    }
}

/// Query the terminal for its background color, at most once per run.
fn detect_theme_mode() -> ThemeMode {
    static DETECTED: OnceLock<ThemeMode> = OnceLock::new();
    *DETECTED.get_or_init(|| {
        // The stream the colors it picks are written to: stderr in agent mode
        // (spec 019). Reached from `parse_cli` only for a colored help, which
        // is stdout and not in agent mode, so the answer is the right one
        // whichever call gets here first.
        if !msg::human_stream_is_terminal() {
            return ThemeMode::Dark;
        }
        use terminal_colorsaurus::{QueryOptions, ThemeMode as Detected, theme_mode};
        match theme_mode(QueryOptions::default()) {
            Ok(Detected::Light) => ThemeMode::Light,
            _ => ThemeMode::Dark,
        }
    })
}

fn graph_theme(mode: ThemeMode) -> graph::Theme {
    match mode {
        ThemeMode::Dark => graph::Theme::dark(),
        ThemeMode::Light => graph::Theme::light(),
    }
}

fn handle_write_todo(source: &str, todo_file: &str) -> anyhow::Result<()> {
    // Save the original git todo to a sidecar file (for logging)
    if let Ok(original) = std::fs::read_to_string(todo_file) {
        let sidecar = format!("{}.original", source);
        let _ = std::fs::write(sidecar, original);
    }

    let content = std::fs::read_to_string(source)
        .with_context(|| format!("Failed to read source file '{}'", source))?;
    std::fs::write(todo_file, content)
        .with_context(|| format!("Failed to write todo file '{}'", todo_file))?;
    Ok(())
}

#[cfg(test)]
#[path = "cli_test.rs"]
mod tests;
