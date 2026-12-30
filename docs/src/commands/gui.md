# gui

A window on the integration branch: your local changes, the branches as cards on a board, and the diff of what you select, with loom's actions a right click or a drag away.

<video src="../assets/git-loom-gui.mp4" controls muted playsinline preload="metadata" width="100%"></video>

## Usage

```
git loom gui [--layout side-by-side|stacked]
```

It starts the window, `git-loom-gui`, on the current directory and returns at once: the terminal stays free. `git-loom-gui` can also be started by itself, from the repository's folder, or from anywhere, such as a shortcut: outside a repository it opens on a [start page](#repositories).

The window is a separate executable: install it with `cargo install git-loom --features gui`, or take it from the Windows release archive (see [Installation](../installation.md)). `git loom gui` looks for it beside `git-loom`.

### Options

| Option | Effect |
|--------|--------|
| `--layout <LAYOUT>` | `side-by-side` or `stacked`, for this run only. It overrides [`loom.guiLayout`](../configuration.md#loomguilayout) and never writes it. |

## Layout

A bar starts with a folder button, which opens [another repository](#repositories), then names the folder of the working tree and the integration branch, with `Update` in its middle: it runs [`update`](update.md), and counts the upstream commits not yet in the integration branch, as of the last fetch. Under it, three panes, left to right:

| Pane | Shows |
|------|-------|
| Local changes | The files `git loom status` lists as local changes, with the lines each adds and removes, under the `Commit…`, `Hunks…` and `Absorb` buttons |
| Board | The integration branch, top down as `git loom status` draws it: each branch is a frame of cards, one per commit, on a thread of its color; the commits no branch owns sit on the trunk; the upstream is at the bottom |
| Inspector | The diff of the selected piece, under its title and a button for each of its first commands |

A status bar under them says how the last command went, and holds `About`, `Log` and `Trace`.

A branch's tag says how it stands against its remote: `✓ pushed`, `↑ <n> to push`, `↓ behind its remote` or `✗ remote gone`, nothing when it was never pushed. A tag's chevron, or a double click on it, closes the frame onto its tag; a card's opens it onto the files of its commit. Branches stacked on one another share one frame.

The diff reads file by file: each file under a header with its status and line counts (click it to close the file), each hunk under the lines it covers, and each line with its numbers before and after the change. In a line edited in place, what changed is marked darker.

For a branch, one of its commits or a file of such a commit, `Full | Remote` beside the title switches the diff between the full one and what you changed since the branch was pushed, as [`diff --remote`](diff.md#comparing-with-what-is-pushed) shows it. The choice stays as you select other pieces; the local changes, the commits on the trunk and the upstream have nothing pushed to compare with, and keep their full diff. A Gerrit patch set you do not have is not fetched: the pane asks you to run `loom diff --remote`, then press `F5`.

### Repositories

Started outside a repository, the window lists the repositories it was on before, the last one first: click one, or `Open folder…` to open another. The folder button of the bar, or `Ctrl-O`, opens the same list over the panes, and the repository you pick replaces the one shown.

| Input | Effect |
|-------|--------|
| Click a repository, `Enter` | Open it, on its main [worktree](worktree.md), or the one the window was last on for a bare repository; the bar goes to [the others](#worktrees) |
| `Open folder…` | Pick the folder of another repository, or any folder inside it |
| `✕`, `Delete` | Take it off the list; its folder is left as it is |
| `↑` / `↓` | Move to the previous / next repository |
| `Esc`, `Cancel` | Close the list |

A repository the window cannot open, such as one on a branch with no upstream, is refused with its reason over the list, and the window stays where it is; `Open folder…` still opens another of its worktrees. One whose folder is gone stays listed until you take it off.

### Worktrees

In a repository with several [worktrees](worktree.md), the folder's name in the bar is a button: it lists them by folder, with the parent folders where several have the same name, and picking one moves the window there, as if it had been started in that worktree. Paths are then shown from its root. A worktree the window cannot open on, such as one with a detached HEAD, is refused with its reason, and the window stays where it is.

### Stacked layout

`Ctrl-L` stacks the panes, local changes over the board over the inspector, each at full width; press it again to put them back side by side. The hunk picker and the paused view follow it.

The layout is `--layout` if given, else [`loom.guiLayout`](../configuration.md#loomguilayout), else side by side. Each `Ctrl-L` saves the layout it switches to in the repository's config; the TUI keeps its own, [`loom.tuiLayout`](../configuration.md#loomtuilayout).

## Navigation

Any file, card, tag, the `Local changes` header and the base can be selected. A selection holds one kind of piece, as in the [TUI](tui.md#navigation): local files, commits, branches, files of commits, or the header.

| Input | Effect |
|-------|--------|
| Click | Select a piece alone |
| `Ctrl`+click | Add a piece of the same kind, or take it out |
| `Shift`+click | Select from the piece last put on to this one |
| `↑` / `↓` | Select the previous / next piece alone |
| `←` / `→` | Close / open a card or a branch; `←` on a file selects its commit |
| Double click, or a chevron | Open or close a card or a branch |
| `Esc` | Select nothing |
| `F5` | Reload |
| `F1` / `?` | Show every input |
| `Ctrl-O` | Open [another repository](#repositories) |
| `Ctrl-L` | Stack the panes / put them side by side (remembered, see [`loom.guiLayout`](../configuration.md#loomguilayout)) |
| Drag a divider | Widen one pane and narrow the other |

The window reloads by itself when the repository changes from another terminal, or a file of the working tree is saved. What is selected and still shown stays selected.

## Actions

A right click opens the menu of the selection, with what it does not take greyed out; `⋯` beside the inspector's title opens the same menu. Each item runs the loom command the TUI runs on the same pieces.

| Item | On | Runs |
|------|----|------|
| `Commit…` | Local changes | [`commit`](commit.md): asks the message and where the commit goes, a branch or the integration branch as a loose commit |
| `Commit hunks…` | Local changes | [`commit -p`](commit.md): picks the hunks first |
| `Absorb` | Local changes | [`absorb`](absorb.md) |
| `Fold into…` | Local changes, a commit, files of a commit | [`fold`](fold.md): click where it goes |
| `Fold hunks into…` | Local changes, a commit | [`fold -p`](fold.md): picks the hunks, then click where they go |
| `Move…` | A commit | [`fold --above/--below`](fold.md): click where it goes |
| `Uncommit` | A commit, a file of a commit | [`fold <it> zz`](fold.md): back into the local changes |
| `Reword…` | A commit | [`reword`](reword.md) |
| `Split…` | A commit | [`split -p`](split.md): picks the hunks of the first commit |
| `Split into its own commit…` | Files of a commit | [`split`](split.md): those files become the first commit |
| `New branch here…` | A commit, a branch | [`branch --on`](branch.md) |
| `Push`, `Force push` | A branch | [`push`](push.md), [`push -f`](push.md) |
| `Take the remote version…` | A pushed branch | [`update <branch>`](update.md): replaces its commits with its remote's |
| `Rename…` | A branch | [`reword`](reword.md) |
| `Unmerge` | A branch | [`unmerge`](unmerge.md), after confirmation |
| `Drop`, `Drop all local changes` | Local changes, a commit, a branch | [`drop`](drop.md), after confirmation |
| `Update` | The base | [`update`](update.md), as the bar's button does |

The `Commit…`, `Hunks…` and `Absorb` buttons over the local changes take the files selected there, or every local change (`Commit all…`, `Absorb all`). On the trunk, above the first branch, `New branch…` runs [`branch`](branch.md) at the base and `Merge a branch…` runs [`merge`](merge.md).

What an item ending in `…` needs is asked first, in a dialog: `Esc` closes it without running anything. A message takes `Ctrl+Enter`, a name `Enter`. The commit dialog starts where the last commit went, and keeps the last message until that commit goes through. The window opens no editor: a command's own questions are dialogs too.

One command runs at a time. Meanwhile the menus and buttons are greyed out, and the window refuses to close, which would kill git mid-way. When it ends, the window reloads and keeps the selection in place; a branch the command created or renamed is selected instead.

## Drag and Drop

Drag a piece onto another: what it can land on turns green, and the piece under the pointer says what letting go there does.

| Drag | Onto | Does |
|------|------|------|
| Local changes, local files | A commit | `AMEND`: [fold](fold.md) them into it |
| | A branch's tag | `COMMIT HERE`: `Commit…` to that branch |
| A commit | Above or below another commit | `MOVE HERE`: [`fold --above/--below`](fold.md) |
| | A branch's tag | `MOVE HERE`: [fold](fold.md) it onto that branch |
| | An older commit it is built on | `AMEND`: [fold](fold.md) it into that commit |
| | The local changes | `UNCOMMIT` |
| A file of a commit | Another commit | `MOVE` |
| | The local changes | `UNCOMMIT` |

`Esc`, or letting go anywhere else, runs nothing. One commit is dragged at a time, and a branch not at all.

## Hunk Picker

`Commit hunks…`, `Fold hunks into…` and `Split…` open the hunk picker over the window: the files on the left, every hunk of every file on the right.

| Input | Effect |
|-------|--------|
| Click a hunk, `Space` | Keep the hunk, or leave it out |
| Click a file's box, `F` | Keep every hunk of the file, or none |
| Click a file | Go to its hunks |
| `↑` / `↓` | Move to the previous / next hunk |
| `All` / `None` | Every hunk of every file |
| `Enter`, the confirm button | Go on with the hunks kept |
| `Esc`, `Cancel` | Close it, running nothing |

## Conflicts

When a command pauses on a conflict, or when the window opens while an operation is paused, the board gives its room to the inspector. The local changes pane lists the files the operation leaves, conflicts marked `!` in red, under a line saying where it stands; the inspector shows the selected file against HEAD, conflict markers included.

Resolve the files in your editor, then:

| Input | Effect |
|-------|--------|
| `Stage`, a double click on a file | Stage the file, and select the next |
| `Continue` | [Continue](continue.md) |
| `Abort…` | [Abort](abort.md), after confirmation |

Closing the window leaves the operation paused: the next window, [`tui`](tui.md), or `git loom continue` and `git loom abort` take it up.

## Log and Trace

`Log` shows each command the window ran, and everything it reported. `Trace` shows the latest [trace](trace.md), as `git loom trace` prints it. `About` shows the version of git-loom and its license.

## Prerequisites

- `git-loom-gui` installed beside `git-loom` (see [Installation](../installation.md))
- On a branch with an upstream, as for [`status`](status.md): otherwise the window says why on its [start page](#repositories)
- On Linux, `Open folder…` needs a desktop portal with a file chooser (GNOME's, KDE's or GTK's), or `zenity`: without either, it does nothing
- Not available in [agent mode](agent.md)
