use super::*;
use crate::core::test_helpers::{base_info, branch, commit, oid};
use crate::session::tree::test_support::{branch_row, commit_row, local_changes, upstream_row};

const A: u8 = 0x01;
const B: u8 = 0x02;
const C: u8 = 0x03;

/// ```text
/// │╭─ [top]
/// │● C
/// │● B
/// │● A
/// ├╯
/// ```
fn info() -> RepoInfo {
    RepoInfo {
        commits: vec![
            commit(C, "C", Some(B)),
            commit(B, "B", Some(A)),
            commit(A, "A", Some(0xAA)),
        ],
        branches: vec![branch("top", C, None)],
        ..base_info()
    }
}

#[test]
fn a_new_commit_goes_on_the_integration_line_or_a_branch_of_the_tree() {
    let tree = [
        local_changes(1),
        branch_row("top", None),
        commit_row(C),
        branch_row("below", None),
        commit_row(A),
        upstream_row(),
    ];

    assert_eq!(
        commit_dests(&tree, Path::new("")),
        [
            CommitDest::Integration,
            CommitDest::Branch("top".to_string()),
            CommitDest::Branch("below".to_string()),
        ]
    );
}

#[test]
fn a_fold_of_no_rows_lands_nowhere() {
    assert_eq!(
        fold_targets(&[], Path::new(""), &[], false),
        Err("select source rows first")
    );
}

/// A menu asks it: no repository is opened, so a commit may go anywhere.
#[test]
fn what_can_fold_is_told_without_the_graph() {
    let tree = [local_changes(0), commit_row(B), commit_row(A)];
    let rows = |keys: &[u8]| -> Vec<&Row> {
        let wanted: Vec<String> = keys.iter().map(|k| oid(*k).to_string()).collect();
        tree.iter().filter(|r| wanted.contains(&r.key)).collect()
    };

    assert_eq!(can_fold(&tree, &rows(&[B])), Ok(()));
    assert_eq!(can_fold(&tree, &rows(&[B, A])), Err("one commit at a time"));
    assert_eq!(can_fold(&tree, &[&tree[0]]), Err("no local changes"));
    assert_eq!(can_fold(&tree, &[]), Err("select source rows first"));
}

#[test]
fn a_commit_does_not_move_to_the_place_it_has() {
    let info = info();

    assert!(!can_move(&info, oid(B), &MoveSlot::Stay));
    assert!(!can_move(&info, oid(B), &MoveSlot::Above(oid(A))));
    assert!(!can_move(&info, oid(B), &MoveSlot::Below(oid(C))));
}

#[test]
fn a_commit_does_not_move_next_to_itself() {
    let info = info();

    assert!(!can_move(&info, oid(B), &MoveSlot::Above(oid(B))));
    assert!(!can_move(&info, oid(B), &MoveSlot::Below(oid(B))));
}

#[test]
fn a_commit_moves_past_its_neighbors() {
    let info = info();

    assert!(can_move(&info, oid(B), &MoveSlot::Above(oid(C))));
    assert!(can_move(&info, oid(B), &MoveSlot::Below(oid(A))));
}

/// `loom fold <tip> <its branch>` would move nothing.
#[test]
fn the_tip_of_a_branch_does_not_move_to_that_branch() {
    let info = info();
    let top = MoveSlot::Branch("top".to_string());

    assert!(!can_move(&info, oid(C), &top));
    assert!(can_move(&info, oid(B), &top));
}

/// The TUI and GUI offer no foreign commit to fold or move onto, nor a
/// foreign branch to commit to, which the command would refuse.
#[test]
fn a_foreign_branch_and_its_commits_are_no_destination() {
    use crate::core::test_helpers::TestRepo;

    let test_repo = TestRepo::new_with_remote();
    let base = test_repo.find_remote_branch_target("origin/main");
    for (name, file) in [("theirs", "t.txt"), ("mine", "m.txt")] {
        test_repo.create_branch_at(name, &base.to_string());
        test_repo.switch_branch(name);
        test_repo.commit(name, file);
        test_repo.switch_branch("integration");
    }
    crate::core::foreign::mark(&test_repo.workdir(), "theirs").unwrap();
    test_repo.merge_no_ff("theirs");
    test_repo.merge_no_ff("mine");
    test_repo.write_file("t.txt", "changed");
    let theirs = test_repo.get_branch_target("theirs");
    let mine = test_repo.get_branch_target("mine");
    let snapshot = test_repo
        .in_dir(|| crate::session::snapshot::load_snapshot(0))
        .unwrap();
    let expanded = HashSet::new();
    let tree = tree::build_rows(
        &snapshot.sections(None),
        &snapshot.ids,
        &snapshot.cwd_prefix,
        &expanded,
    );
    let changes = tree
        .iter()
        .find(|r| matches!(r.kind, RowKind::LocalChanges { .. }))
        .unwrap();

    let folds: Vec<String> = fold_targets(&tree, &snapshot.workdir, &[changes], false)
        .unwrap()
        .into_iter()
        .map(|t| t.arg)
        .collect();
    assert_eq!(folds, vec![mine.to_string()]);
    assert_eq!(
        commit_dests(&tree, &snapshot.workdir),
        [
            CommitDest::Integration,
            CommitDest::Branch("mine".to_string())
        ]
    );
    let slots = move_slots(&snapshot, &tree, &expanded, mine);
    assert!(
        !slots.iter().any(|slot| match slot {
            MoveSlot::Above(oid) | MoveSlot::Below(oid) => *oid == theirs,
            MoveSlot::Branch(name) => name == "theirs",
            MoveSlot::Stay => false,
        }),
        "{slots:?}"
    );
}
