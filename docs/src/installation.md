# Installation

## Cargo (all platforms)

```bash
cargo install git-loom
```

To also install the window of [`git loom gui`](commands/gui.md), the `git-loom-gui` executable, add the `gui` feature. It needs Rust 1.95 or later:

```bash
cargo install git-loom --features gui
```

Both executables go to cargo's directory (`~/.cargo/bin`), where `git loom gui` looks for the window: beside `git-loom`.

On Linux, building the window needs the development files of fontconfig, xkbcommon and xcb. On Debian and Ubuntu:

```bash
sudo apt install libfontconfig-dev libxkbcommon-dev libxcb-shape0-dev libxcb-xfixes0-dev
```

## Scoop (Windows)

```
scoop bucket add narnaud https://github.com/narnaud/scoop-bucket
scoop install git-loom
```

## Pre-built binaries

Download the archive for your platform from the [Releases](https://github.com/narnaud/git-loom/releases) page and put the binary on your `PATH`:

| Platform | Archive |
|----------|---------|
| Linux x86_64 | `git-loom-x86_64-unknown-linux-gnu.tar.gz` |
| Linux aarch64 | `git-loom-aarch64-unknown-linux-gnu.tar.gz` |
| macOS Apple Silicon | `git-loom-aarch64-apple-darwin.tar.gz` |
| Windows x86_64 | `git-loom-x86_64-pc-windows-msvc.zip` |

Each archive also holds `git-loom-gui` (`git-loom-gui.exe` on Windows), the window of [`git loom gui`](commands/gui.md): keep it in the same folder as `git-loom`.

## From Source

Requires Rust 1.88 or later, or 1.95 for the window.

```bash
git clone https://github.com/narnaud/git-loom.git
cd git-loom
cargo install --path .
# or, with the window:
cargo install --path . --features gui
```

## Requirements

- **Git 2.43 or later.**
- **Optional:** the [`gh`](https://cli.github.com) (2.81 or later) or [`az`](https://learn.microsoft.com/en-us/cli/azure/) CLI, for `git loom push` to create pull requests on GitHub or Azure DevOps, and `gh` for `git loom merge --pr` to merge GitHub pull requests.

Once installed, the binary answers to `git loom` as well as `git-loom`.
