use super::*;
use crate::core::test_helpers::oid;
use crate::core::ui::Cancelled;
use crate::gui::commands::Cmd;
use crate::gui::state::tests::{row, select, selected, state, tick_until};

/// Press the piece reading `text` and drag it away.
fn drag(state: &mut State, text: &str) -> bool {
    let index = row(state, text);
    state.row_pressed(index, false, false);
    state.drag_started(index)
}

/// The read may have put another piece under the pointer.
#[test]
fn a_drag_lifted_after_the_repository_was_read_again_carries_nothing() {
    let mut state = state();
    let loose = row(&state, "Loose");
    state.row_pressed(loose, false, false);
    state.reads += 1;

    assert!(!state.drag_started(loose));

    assert!(state.drag().is_none());
    assert_eq!(state.status().1, "The repository changed: drag again");
    assert!(drag(&mut state, "Loose"), "pressed again");
}

/// What the drop would do, the pointer in `zone` of the piece reading
/// `text`, on it.
fn over(state: &mut State, text: &str, zone: Zone) -> &'static str {
    let hit = Hit {
        row: row(state, text),
        zone,
        inside: true,
    };
    state.dragged_over(Some(hit));
    let landing = state.drag().and_then(|drag| drag.landing.as_ref());
    landing.map_or("", |(_, effect)| effect.label())
}

fn notice(state: &State) -> String {
    state.status().1
}

#[test]
fn dragged_files_amend_a_commit_and_are_committed_on_a_branch() {
    let mut state = state();
    select(&mut state, "a.rs", &["b.rs"]);
    assert!(drag(&mut state, "a.rs"));
    assert_eq!(state.drag().unwrap().title, "2 files");

    assert_eq!(over(&mut state, "Loose", Zone::On), "AMEND");
    assert_eq!(over(&mut state, "feature-a", Zone::On), "COMMIT HERE");
    assert_eq!(over(&mut state, "upstream", Zone::On), "");
    assert_eq!(
        over(&mut state, "local changes", Zone::On),
        "",
        "where they are"
    );
}

#[test]
fn the_pieces_a_drag_can_land_on_are_marked_and_what_it_takes_too() {
    let mut state = state();
    assert!(drag(&mut state, "b.rs"));
    let role = |text: &str| state.drag_role(&state.rows[row(&state, text)]);

    assert_eq!(role("b.rs"), Role::Source);
    assert_eq!(role("Loose"), Role::Target);
    assert_eq!(role("feature-b"), Role::Target);
    assert_eq!(role("a.rs"), Role::None);
    assert_eq!(role("upstream"), Role::None);
    state.drag_cancelled();
    assert_eq!(
        state.drag_role(&state.rows[row(&state, "b.rs")]),
        Role::None
    );
}

#[test]
fn files_let_go_on_a_commit_are_folded_into_it() {
    let mut state = state();
    select(&mut state, "a.rs", &["b.rs"]);
    drag(&mut state, "b.rs");
    over(&mut state, "On a", Zone::On);

    assert_eq!(
        state.land(),
        Some(Action::Fold {
            sources: vec!["./a.rs".to_string(), "./b.rs".to_string()],
            target: oid(0xA1).to_string(),
            hunks: None,
        }),
        "by their paths"
    );
    assert!(state.drag().is_none());
}

/// A commit needs a message: the drop only says where it goes.
#[test]
fn local_changes_let_go_on_a_branch_ask_for_the_message_of_a_commit_there() {
    let mut state = state();
    state.draft.dest = state.commit_dests()[1].clone();
    drag(&mut state, "local changes");
    over(&mut state, "feature-a", Zone::On);

    assert_eq!(state.land(), None);
    let form = state.form().expect("the commit form");
    let feature_a = CommitDest::Branch("feature-a".to_string());
    assert_eq!(form.dests[form.dest], feature_a);
    let dest = form.dest;
    assert_eq!(
        state.accept("Add it", None, dest),
        Some(Action::Commit {
            source: CommitSource::Files(vec!["zz".to_string()]),
            dest: feature_a,
            message: Some("Add it".to_string()),
        })
    );
}

#[test]
fn a_dragged_commit_moves_by_the_edges_of_a_card_and_folds_in_its_middle() {
    let mut state = state();
    assert!(drag(&mut state, "Loose"));

    assert_eq!(over(&mut state, "On a", Zone::Over), "MOVE HERE");
    assert_eq!(over(&mut state, "On a", Zone::On), "AMEND");
    assert_eq!(over(&mut state, "On a", Zone::Under), "MOVE HERE");
    assert_eq!(over(&mut state, "feature-a", Zone::On), "MOVE HERE");
    assert_eq!(over(&mut state, "local changes", Zone::On), "UNCOMMIT");
    assert_eq!(over(&mut state, "Loose", Zone::On), "", "not onto itself");
}

#[test]
fn a_commit_goes_beside_a_card_from_the_room_around_it() {
    let mut state = state();
    drag(&mut state, "Loose");
    let beside = |state: &mut State, text: &str, zone: Zone| {
        let hit = Hit {
            row: row(state, text),
            zone,
            inside: false,
        };
        state.dragged_over(Some(hit));
        let landing = state.drag().unwrap().landing.clone();
        landing.map(|(_, effect)| effect)
    };

    assert_eq!(
        beside(&mut state, "Second on b", Zone::Under),
        Some(Effect::Move(MoveSlot::Below(oid(0xB2))))
    );
    assert_eq!(
        beside(&mut state, "First on b", Zone::Over),
        Some(Effect::Move(MoveSlot::Above(oid(0xB1))))
    );
    drag_cancelled_then(&mut state, "b.rs");
    assert_eq!(
        beside(&mut state, "First on b", Zone::Over),
        None,
        "a file folds into a card it is on"
    );
}

/// Another button let go mid-drag takes Slint's grab: the drag's own
/// release never comes, and a later click must not land it.
#[test]
fn a_press_ends_a_drag_whose_release_was_lost() {
    let mut state = state();
    assert!(drag(&mut state, "Loose"));
    assert_eq!(over(&mut state, "On a", Zone::On), "AMEND");

    state.row_pressed(row(&state, "On a"), false, false);

    assert!(state.drag().is_none());
    assert_eq!(selected(&state), ["On a"]);
}

fn drag_cancelled_then(state: &mut State, text: &str) {
    state.drag_cancelled();
    assert!(drag(state, text));
}

#[test]
fn a_commit_let_go_on_an_edge_moves_there() {
    let mut state = state();
    drag(&mut state, "Loose");
    over(&mut state, "First on b", Zone::Under);

    assert_eq!(
        state.land(),
        Some(Action::Move {
            commit: oid(0x01),
            slot: MoveSlot::Below(oid(0xB1)),
        })
    );
}

/// `fold --above/--below` refuses the place the commit already has.
#[test]
fn a_commit_is_not_offered_the_place_it_already_has() {
    let mut state = state();
    assert!(drag(&mut state, "Second on b"));

    assert_eq!(
        over(&mut state, "First on b", Zone::Over),
        "AMEND",
        "between it and its parent, it folds"
    );
    assert_eq!(over(&mut state, "First on b", Zone::Under), "MOVE HERE");
    assert_eq!(
        over(&mut state, "feature-b", Zone::On),
        "",
        "the branch it ends"
    );
    assert_eq!(over(&mut state, "feature-a", Zone::On), "MOVE HERE");
}

#[test]
fn a_file_of_a_commit_goes_to_another_commit_or_back_to_the_local_changes() {
    let mut state = state();
    state.row_toggled(row(&state, "Second on b"));
    assert!(drag(&mut state, "y.rs"));

    assert_eq!(over(&mut state, "Loose", Zone::On), "MOVE");
    assert_eq!(over(&mut state, "local changes", Zone::On), "UNCOMMIT");
    assert_eq!(
        over(&mut state, "Second on b", Zone::On),
        "",
        "its own commit"
    );
    assert_eq!(over(&mut state, "feature-a", Zone::On), "");
}

#[test]
fn several_commits_a_branch_or_the_base_are_not_dragged() {
    let mut state = state();

    select(&mut state, "Loose", &["On a"]);
    assert!(!drag(&mut state, "On a"));
    assert_eq!(notice(&state), "fold: one commit at a time");
    assert!(!drag(&mut state, "feature-a"));
    assert_eq!(notice(&state), "fold: a branch cannot be folded");
    assert!(!drag(&mut state, "upstream"));

    assert!(state.drag().is_none());
}

#[test]
fn a_drag_let_go_over_nothing_runs_nothing() {
    let mut state = state();
    drag(&mut state, "b.rs");
    over(&mut state, "upstream", Zone::On);

    assert_eq!(state.land(), None);
    assert!(state.drag().is_none());
}

#[test]
fn a_pointer_off_the_pieces_lands_nowhere() {
    let mut state = state();
    drag(&mut state, "b.rs");
    over(&mut state, "Loose", Zone::On);

    state.dragged_over(None);
    assert!(state.drag().unwrap().landing.is_none());
}

/// A drag takes the whole selection, so pressing a piece of it waits.
#[test]
fn a_press_in_a_selection_selects_that_piece_alone_once_let_go_undragged() {
    let mut state = state();
    select(&mut state, "a.rs", &["b.rs"]);
    let a = row(&state, "a.rs");

    state.row_pressed(a, false, false);
    assert_eq!(selected(&state), ["a.rs", "b.rs"]);
    state.row_released(a);
    assert_eq!(selected(&state), ["a.rs"]);

    select(&mut state, "a.rs", &["b.rs"]);
    state.row_pressed(a, false, false);
    assert!(state.drag_started(a));
    state.drag_cancelled();
    state.row_released(a);
    assert_eq!(selected(&state), ["a.rs", "b.rs"]);
}

#[test]
fn nothing_is_dragged_while_a_command_runs() {
    let mut state = state();
    // Cancelled, so the end reads no repository.
    state
        .worker
        .run("loom".to_string(), || Err(Cancelled.into()));

    assert!(!drag(&mut state, "b.rs"));

    tick_until(&mut state, |state| !state.busy());
}

#[test]
fn no_menu_opens_while_dragging() {
    let mut state = state();
    assert!(drag(&mut state, "b.rs"));

    assert!(!state.row_menu(row(&state, "Loose")));
    assert_eq!(selected(&state), ["b.rs"]);
}

// ── Fold into…, Move… ──

#[test]
fn fold_into_waits_for_a_click_on_where_it_goes() {
    let mut state = state();
    select(&mut state, "b.rs", &[]);

    assert_eq!(state.prepare(Cmd::FoldInto), None);
    assert!(!state.drag().unwrap().held());
    assert_eq!(
        notice(&state),
        "Fold b.rs into… — click where it goes, Esc to cancel"
    );
    over(&mut state, "upstream", Zone::On);
    assert_eq!(state.click(), None);
    assert_eq!(
        notice(&state),
        "Click where it goes, or press Esc to cancel"
    );
    assert!(state.drag().is_some(), "it waits");

    assert_eq!(over(&mut state, "Loose", Zone::On), "AMEND");
    assert_eq!(
        state.click(),
        Some(Action::Fold {
            sources: vec!["./b.rs".to_string()],
            target: oid(0x01).to_string(),
            hunks: None,
        })
    );
    assert!(state.drag().is_none());
}

#[test]
fn a_pick_by_click_offers_only_what_it_was_asked_for() {
    let mut state = state();
    select(&mut state, "Loose", &[]);

    state.prepare(Cmd::FoldInto);
    assert_eq!(over(&mut state, "On a", Zone::Over), "AMEND");
    assert_eq!(over(&mut state, "feature-a", Zone::On), "");
    state.drag_cancelled();

    state.prepare(Cmd::Move);
    assert_eq!(over(&mut state, "On a", Zone::Over), "MOVE HERE");
    assert_eq!(
        over(&mut state, "On a", Zone::On),
        "",
        "a move folds into nothing"
    );
    assert_eq!(over(&mut state, "On a", Zone::Under), "MOVE HERE");
    assert_eq!(over(&mut state, "feature-a", Zone::On), "MOVE HERE");
    assert_eq!(over(&mut state, "local changes", Zone::On), "");
}

/// The window then finds a card over or under the pointer, never on it.
#[test]
fn a_move_by_click_has_all_of_a_card_beside_it() {
    let mut state = state();
    assert!(drag(&mut state, "Loose"));
    assert!(!state.drag().unwrap().beside_only(), "a drag folds too");
    state.drag_cancelled();

    select(&mut state, "Loose", &[]);
    state.prepare(Cmd::Move);

    assert!(state.drag().unwrap().beside_only());
}

#[test]
fn local_changes_are_folded_from_the_menu_not_committed() {
    let mut state = state();
    select(&mut state, "b.rs", &[]);
    state.prepare(Cmd::FoldInto);

    assert_eq!(over(&mut state, "feature-a", Zone::On), "");
    assert_eq!(over(&mut state, "On a", Zone::On), "AMEND");
}

#[test]
fn move_takes_one_commit() {
    let mut state = state();
    select(&mut state, "Loose", &["On a"]);

    assert_eq!(state.prepare(Cmd::Move), None);

    assert!(state.drag().is_none());
    assert_eq!(notice(&state), "move: one commit at a time");
}

/// A drag offers no foreign commit or tag, which the command would refuse
/// (Spec 025).
#[test]
fn a_drag_lands_nowhere_on_a_foreign_branch() {
    use crate::core::test_helpers::TestRepo;

    let repo = TestRepo::new_with_remote();
    let base = repo.find_remote_branch_target("origin/main");
    for (name, message) in [("theirs", "Theirs one"), ("mine", "Mine one")] {
        repo.create_branch_at(name, &base.to_string());
        repo.switch_branch(name);
        repo.commit(message, &format!("{name}.txt"));
        repo.switch_branch("integration");
    }
    crate::core::foreign::mark(&repo.workdir(), "theirs").unwrap();
    repo.merge_no_ff("theirs");
    repo.merge_no_ff("mine");
    let mut state = repo.in_dir(State::load).unwrap();
    assert!(drag(&mut state, "Mine one"));

    for zone in [Zone::Over, Zone::On, Zone::Under] {
        assert_eq!(over(&mut state, "Theirs one", zone), "");
        assert_eq!(over(&mut state, "theirs", zone), "");
    }
}
