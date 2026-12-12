# git-loom

![git-loom](docs/src/assets/banner-adaptive.svg)

*git-loom* is a Git CLI tool that makes working with integration branches seamless. Inspired by tools like [jujutsu](https://github.com/martinvonz/jj) and [Git Butler](https://gitbutler.com/), git-loom helps you work on multiple features simultaneously while keeping your branches organized and independent.

![git-loom status](docs/src/assets/git-loom-status-838.png)

▶ Watch it in action: [command line](https://narnaud.github.io/git-loom/assets/git-loom-cli.mp4) · [TUI](https://narnaud.github.io/git-loom/assets/git-loom-tui.mp4) · [GUI](https://narnaud.github.io/git-loom/assets/git-loom-gui.mp4)

> [!IMPORTANT]
> *git-loom* has been written with the help of AI, especially [Claude](https://claude.ai/)

## Documentation

Full documentation is available at **<https://narnaud.github.io/git-loom/>**

- [Shell setup](https://narnaud.github.io/git-loom/shell-setup.html) (completions for PowerShell, Clink, bash, zsh, fish)
- [Configuration](https://narnaud.github.io/git-loom/configuration.html) (remote type, push remote, hidden branches)
- [Working with AI agents](https://narnaud.github.io/git-loom/guides/agents.html) (let Claude Code drive loom)

## Commands

```
Workflow:
  init              Initialize a new integration branch
  update, up        Pull-rebase and update submodules
  push, pr          Push a branch to remote
  agent             Install the loom skill for AI agents

Staging:
  add               Stage files using short IDs or paths [-p for interactive hunks]

Commits:
  commit, ci        Create a commit on a feature branch [-p for interactive hunks]
  fold              Amend, fixup, or move commits [-p for interactive hunks] [amend, fixup, mv, rub]
  absorb            Auto-distribute changes into originating commits
  split             Split a commit into two [-p for interactive hunks]
  swap              Swap two commits
  reword, rw        Reword a commit message or rename a branch
  drop, rm          Drop a change, commit, or branch

Branches:
  branch, br        Create a feature branch
  merge             Merge an existing branch into integration
  unmerge           Remove a branch from integration (keeps the ref)
  switch, sw        Switch to any branch for testing (without merging)
  worktree, wt      Manage worktrees, each with its own integration branch (list by default, new, drop, path)

Inspection:
  status            Show the branch-aware status (default command)
  tui               Interactive status TUI (tree + diff, with actions)
  gui               Open the window (board + diff, with actions)
  show, sh          Show commit details (like git show)
  diff, di          Show a diff using short IDs (like git diff)
  trace             Show the latest command trace

Recovery:
  continue, cont    Resume a paused operation after resolving conflicts
  abort             Cancel a paused operation and restore original state
```

## Installation

```bash
cargo install git-loom
```

With the window of `git loom gui`, `git-loom-gui` (Rust 1.95 or later):

```bash
cargo install git-loom --features gui
```

See the [installation guide](https://narnaud.github.io/git-loom/installation.html) for more options (Scoop, pre-built binaries, from source).

## Contributing

Contributions are welcome!

### Pre-commit Setup

This project uses [pre-commit](https://pre-commit.com/) to manage Git hooks. Install the hooks with:

```bash
pre-commit install --install-hooks
```

This ensures commit messages and code quality checks run automatically before each commit.

## License

MIT License - Copyright (c) Nicolas Arnaud-Cormos

See [LICENSE](LICENSE) file for details.

## Acknowledgments

Inspired by:

- [jujutsu](https://github.com/martinvonz/jj) - A Git-compatible VCS with powerful features for managing complex workflows
- [Git Butler](https://gitbutler.com/) - A Git client that makes working with virtual branches easy

The window of `git-loom-gui` is made with [Slint](https://slint.dev), under its Royalty-free License 2.0.
