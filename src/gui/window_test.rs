use super::*;
use crate::core::ui::Level;
use crate::gui::state::tests::{row, select, selected, state};

fn press(state: &mut State, key: Key) -> bool {
    key_pressed(state, &SharedString::from(key), false)
}

#[test]
fn the_arrow_keys_and_escape_act_on_the_selection() {
    let mut state = state();

    assert!(press(&mut state, Key::DownArrow));
    assert_eq!(selected(&state), ["local changes"]);
    select(&mut state, "Loose", &[]);
    assert!(press(&mut state, Key::DownArrow));
    assert_eq!(selected(&state), ["feature-b"]);

    assert!(press(&mut state, Key::LeftArrow));
    assert!(press(&mut state, Key::DownArrow));
    assert_eq!(selected(&state), ["feature-a"], "feature-b is closed");

    assert!(press(&mut state, Key::UpArrow));
    assert!(press(&mut state, Key::RightArrow));
    assert!(press(&mut state, Key::DownArrow));
    assert_eq!(selected(&state), ["Second on b"], "and open again");

    assert!(press(&mut state, Key::Escape));
    assert!(selected(&state).is_empty());
}

#[test]
fn a_key_that_is_not_the_selections_is_left_to_the_window() {
    let mut state = state();

    assert!(!press(&mut state, Key::Return));
    assert!(!key_pressed(&mut state, "a", false));

    assert!(selected(&state).is_empty());
}

#[test]
fn f5_reads_the_repository_again() {
    let repo = crate::core::test_helpers::TestRepo::new_with_remote();
    let mut state = repo.in_dir(State::load).unwrap();
    let reads = state.reads();

    assert!(repo.in_dir(|| press(&mut state, Key::F5)));

    assert_eq!(state.reads(), reads + 1);
    assert_eq!(state.status(), (Level::Plain, "Reloaded".to_string()));
}

#[test]
fn escape_ends_a_pick_by_click() {
    let mut state = state();
    select(&mut state, "Loose", &[]);
    state.prepare(Cmd::Move);

    assert!(press(&mut state, Key::Escape));

    assert!(state.drag().is_none());
    assert_eq!(state.status(), (Level::Plain, "move cancelled".to_string()));
}

#[test]
fn escape_ends_a_drag_which_holds_the_other_keys() {
    let mut state = state();
    select(&mut state, "b.rs", &[]);
    assert!(state.drag_started(row(&state, "b.rs")));

    assert!(press(&mut state, Key::DownArrow));
    assert_eq!(selected(&state), ["b.rs"]);
    assert!(press(&mut state, Key::Escape));

    assert!(state.drag().is_none());
    assert_eq!(selected(&state), ["b.rs"], "only the drag ends");
}

#[test]
fn f1_and_the_question_mark_open_the_help() {
    let mut state = state();
    assert!(press(&mut state, Key::F1));
    assert_eq!(state.reader(), Some(&Reader::Help));
    state.close_reader();

    assert!(key_pressed(&mut state, "?", false));

    assert_eq!(state.reader(), Some(&Reader::Help));
}

#[test]
fn ctrl_l_toggles_the_layout_whichever_text_the_platform_sends() {
    let mut state = state();

    for (at, text) in ["l", "L", "\u{c}"].into_iter().enumerate() {
        assert!(key_pressed(&mut state, text, true), "{text:?}");
        let stacked = at % 2 == 0;
        assert_eq!(state.layout() == PaneLayout::Stacked, stacked, "{text:?}");
    }
}

#[test]
fn l_without_control_is_left_to_the_window() {
    let mut state = state();

    for text in ["l", "L", "\u{c}"] {
        assert!(!key_pressed(&mut state, text, false), "{text:?}");
    }

    assert_eq!(state.layout(), PaneLayout::SideBySide);
}

#[test]
fn ctrl_o_lists_the_repositories_whichever_text_the_platform_sends() {
    for text in ["o", "O", "\u{f}"] {
        let mut state = state();
        assert!(!key_pressed(&mut state, text, false), "{text:?}");
        assert!(state.repositories().is_none());

        assert!(key_pressed(&mut state, text, true), "{text:?}");
        assert!(state.repositories().is_some(), "{text:?}");
    }
}

#[test]
fn a_drag_takes_ctrl_l_without_toggling() {
    let mut state = state();
    select(&mut state, "b.rs", &[]);
    assert!(state.drag_started(row(&state, "b.rs")));

    assert!(key_pressed(&mut state, "l", true));

    assert_eq!(state.layout(), PaneLayout::SideBySide);
    assert!(state.drag().is_some());
}

#[test]
fn a_grown_window_is_never_smaller_than_it_was() {
    assert_eq!(grown((640.0, 760.0), (426.0, 640.0)), (640.0, 760.0));
    assert_eq!(grown((400.0, 700.0), (1148.0, 640.0)), (1148.0, 700.0));
    assert_eq!(grown((300.0, 500.0), (426.0, 640.0)), (426.0, 640.0));
}
