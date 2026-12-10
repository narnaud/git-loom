//! `git-loom-gui` refuses a bad `--layout` before any window (Spec 024).
#![cfg(feature = "gui")]
#![allow(clippy::disallowed_methods, reason = "it starts the executable itself")]

use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[test]
fn the_window_executable_refuses_a_bad_layout_with_exit_2() {
    let dir = tempfile::tempdir().unwrap();
    let mut window = Command::new(env!("CARGO_BIN_EXE_git-loom-gui"))
        .args(["--layout", "bad"])
        .current_dir(dir.path())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // A window would never exit by itself.
    let deadline = Instant::now() + Duration::from_secs(30);
    let status = loop {
        if let Some(status) = window.try_wait().unwrap() {
            break status;
        }
        if Instant::now() > deadline {
            window.kill().unwrap();
            panic!("no refusal: a window opened instead");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let mut stderr = String::new();
    window
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut stderr)
        .unwrap();

    assert_eq!(status.code(), Some(2), "{stderr}");
    assert!(stderr.contains("invalid value 'bad'"), "{stderr}");
}
