#!/bin/bash
# Usage: gui.sh [shots] — plays gui.tape on the window and records
# ../src/assets/git-loom-gui.mp4. With `shots` nothing is recorded: only the
# frames the tape's `shot` steps name are drawn, into $DEMO_BUILD/shots, to
# try a tape out.
set -e
source "$(dirname "$0")/env.sh"
ROOT=$(cd "$DEMO/../.." && pwd)
BUILD=${DEMO_BUILD:-$ROOT/target/demo}
SRC="$BUILD/gui-src"
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$BUILD/gui-target}
mkdir -p "$SRC" "$BUILD/shots"

# The recorder needs the window's private glue: it goes at the end of a copy
# of the window's tests, never in the checkout. Dates are kept, so that cargo
# builds again only what changed.
(cd "$ROOT" && git ls-files -co --exclude-standard -z -- . ':!docs' ':!src/gui/window_test.rs' \
  | tar --null -T - -cf -) | tar -xf - -C "$SRC"
tests="$ROOT/src/gui/window_test.rs"
cat "$tests" "$DEMO/gui_record.rs" > "$BUILD/window_test.rs"
[ "$DEMO/gui_record.rs" -nt "$tests" ] && newest="$DEMO/gui_record.rs" || newest="$tests"
touch -r "$newest" "$BUILD/window_test.rs"
cp -p "$BUILD/window_test.rs" "$SRC/src/gui/window_test.rs"

bash "$DEMO/setup.sh" gui
cd "$SRC"
# The recorder finds what the tape names with Slint's testing API, which
# reads the elements' names from their debug info, and places what is in a
# popup with Slint's core.
slint=$(sed -n '/^name = "slint"$/{n;s/^version = "\(.*\)"$/\1/p}' Cargo.lock)
cargo add -q --offline --dev "i-slint-backend-testing@=$slint"
cargo add -q --offline --dev --no-default-features "i-slint-core@=$slint"
touch -r "$ROOT/Cargo.toml" Cargo.toml
touch -r "$ROOT/Cargo.lock" Cargo.lock
export SLINT_EMIT_DEBUG_INFO=1
# The binary git is handed as the sequence editor of a rebase the window starts.
cargo build --locked --features gui --bin git-loom
# The tape runs the hidden steps of scene.sh from it.
export DEMO
export LOOM_DEMO_TAPE=$(cygpath -m "$DEMO/gui.tape")
export LOOM_DEMO_REPO=$(cygpath -m "$DEMO_WORK/gui/taskflow")
if [ "$1" = shots ]; then
  rm -f "$BUILD"/shots/*
  export LOOM_DEMO_SHOTS=$(cygpath -m "$BUILD/shots")
else
  export LOOM_DEMO_RAW=$(cygpath -m "$BUILD/git-loom-gui-raw.mp4")
  export LOOM_DEMO_CAPTIONS=$(cygpath -m "$BUILD/git-loom-gui.ass")
fi
cargo test --locked --features gui --lib record_demo -- --ignored --nocapture 2>&1 \
  | grep -E "^DEMO|panicked|^error|^warning: unused|-->|^test result" || true

if [ "$1" = shots ]; then
  for shot in "$BUILD"/shots/*.bmp; do
    [ -e "$shot" ] && ffmpeg -v error -y -i "$shot" "${shot%.bmp}.png" && rm "$shot"
  done
else
  # The ass filter takes a path whose drive colon it would read as an option separator.
  (cd "$BUILD" && ffmpeg -v error -y -i git-loom-gui-raw.mp4 -vf ass=git-loom-gui.ass \
    -c:v libx264 -preset slow -crf 20 -pix_fmt yuv420p -movflags +faststart \
    "$(cygpath -m "$ROOT/docs/src/assets/git-loom-gui.mp4")")
fi
