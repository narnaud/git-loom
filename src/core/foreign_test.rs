use git2::Oid;

use crate::core::foreign;
use crate::core::test_helpers::TestRepo;
use crate::core::weave::Weave;

/// `theirs` (T1) forks from the initial commit, below the integration base
/// (M1), and is merged with `--foreign`. Returns its tip.
fn repo_with_foreign_branch() -> (TestRepo, Oid) {
    let repo = TestRepo::new_with_remote();
    let old_base = repo.head_oid();
    repo.create_branch_at_commit("theirs", old_base);
    repo.switch_branch("theirs");
    let tip = repo.commit("T1", "t1.txt");
    repo.switch_branch("integration");
    repo.add_remote_commits(&["M1"]);
    repo.fetch_remote();
    repo.rebase_onto("origin/main", "origin/main");
    repo.in_dir(|| crate::merge::run_foreign(Some("theirs".to_string()), false))
        .unwrap();
    (repo, tip)
}

#[test]
fn marks_are_read_by_branch_name() {
    let (repo, tip) = repo_with_foreign_branch();
    repo.set_config("branch.With.Dots.loomForeign", &tip.to_string());
    let mut marks: Vec<(String, Oid)> = foreign::marks(&repo.repo)
        .unwrap()
        .into_iter()
        .map(|f| (f.name, f.pin))
        .collect();
    marks.sort();
    assert_eq!(
        marks,
        [("With.Dots".to_string(), tip), ("theirs".to_string(), tip)]
    );
}

#[test]
fn a_foreign_merge_is_rebuilt_from_its_pin_alone() {
    let (repo, tip) = repo_with_foreign_branch();
    let merge = repo.head_oid();
    let graph = Weave::from_repo(&repo.repo).unwrap();
    let todo = graph.to_todo();
    assert!(
        todo.contains(&format!("merge -C {merge} {tip} #")),
        "{todo}"
    );
    assert!(!todo.contains("pick"), "{todo}");
    assert!(!todo.contains("update-ref"), "{todo}");
    assert!(!graph.contains_commit(tip));
}

/// `mine` starts from T1 once upstream has it: until the next update, its
/// section holds T1 too.
#[test]
fn no_section_moves_a_foreign_ref() {
    let (repo, tip) = repo_with_foreign_branch();
    repo.create_branch_at_commit("mine", tip);
    repo.switch_branch("mine");
    let own = repo.commit("A1", "a1.txt");
    repo.switch_branch("integration");
    repo.merge_no_ff("mine");
    let todo = Weave::from_repo(&repo.repo).unwrap().to_todo();
    assert!(
        todo.contains(&format!("pick {tip} # T1\npick {own} # A1\nlabel mine\n")),
        "{todo}"
    );
}

/// The picker offers it, as `run` with a name does not go through the list.
#[test]
fn a_picked_branch_built_on_a_foreign_one_is_refused() {
    use crate::core::ui::{self, Answer, Request};

    let (repo, tip) = repo_with_foreign_branch();
    repo.create_branch_at_commit("mine", tip);
    repo.switch_branch("mine");
    repo.commit("A1", "a1.txt");
    repo.switch_branch("integration");
    let head = repo.head_oid();

    let error = repo.in_dir(|| {
        let (tx, rx) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            ui::install(tx, ui::test_words);
            let result = crate::merge::run(None, false);
            ui::uninstall();
            result
        });
        for request in rx {
            if let Request::Prompt { reply, .. } = request {
                reply.send(Some(Answer::Text("mine".into()))).unwrap();
            }
        }
        worker.join().unwrap().unwrap_err().to_string()
    });

    assert!(
        error.contains("built on foreign branch `theirs`"),
        "{error}"
    );
    assert_eq!(repo.head_oid(), head);
}

/// Its ref moved to the base, `commit` would otherwise take it as empty.
#[test]
fn the_commit_picker_leaves_out_a_foreign_branch_and_refuses_it_typed() {
    use crate::core::ui::{self, Answer, PromptKind, Request};

    let (repo, _tip) = repo_with_foreign_branch();
    let base = repo.find_remote_branch_target("origin/main");
    repo.create_branch_at("mine", &base.to_string());
    repo.repo
        .branch("theirs", &repo.find_commit(base), true)
        .unwrap();
    let head = repo.head_oid();
    repo.write_file("a1.txt", "a1");
    repo.stage_files(&["a1.txt"]);

    let mut offered = Vec::new();
    let error = repo.in_dir(|| {
        let (tx, rx) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            ui::install(tx, ui::test_words);
            let result = crate::commit::run(
                None,
                false,
                Some("A1".into()),
                None,
                vec![],
                vec![],
                &crate::core::graph::Theme::dark(),
            );
            ui::uninstall();
            result
        });
        for request in rx {
            if let Request::Prompt { kind, reply, .. } = request {
                if let PromptKind::Select { items, .. } = kind {
                    offered = items;
                }
                reply.send(Some(Answer::Text("theirs".into()))).unwrap();
            }
        }
        worker.join().unwrap().unwrap_err().to_string()
    });

    assert_eq!(offered, ["mine"]);
    assert!(
        error.contains("Branch `theirs` is foreign: loom never rewrites or pushes"),
        "{error}"
    );
    assert_eq!(repo.head_oid(), head);
    assert_eq!(repo.get_branch_target("theirs"), base);
}
