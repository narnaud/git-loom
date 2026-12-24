# src/gui

- `src/gui/` (feature `gui`, Slint): the window. `state.rs` decides what it
  shows and `board.rs` in what order, with no window, `commands.rs` what
  its menus and buttons offer, `forms.rs` what its dialogs ask, `hunks.rs`
  which hunks its picker keeps, `drag.rs` what a drag does where it is let
  go, `paused.rs` what a paused operation leaves to stage and `diff.rs` how
  a diff reads as files, hunks and numbered lines; `window.rs` copies that
  onto the window as `model.rs` words it;
  `ui/*.slint` draws it, and alone gives anything a size or a place: Rust
  lays nothing out, and no `.slint` file sets a `font-size`; `mod.rs`
  starts it.
