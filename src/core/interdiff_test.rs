use git2::Oid;

use super::{Interdiff, Version, between, settle_text};
use crate::core::test_helpers::TestRepo;
use crate::git;

/// `old` and `new` as versions of a branch, `upstream` as what the base took
/// in between: `base -> old`, `base -> upstream -> new`.
fn versions(base: &str, old: &str, upstream: &str, new: &str) -> (TestRepo, Interdiff) {
    let repo = TestRepo::new();
    let commit = |text: &str| repo.commit_multi(&[("f.txt", text)], "change");
    let old_base = commit(base);
    let old_tip = commit(old);
    repo.reset_hard(old_base);
    let new_base = commit(upstream);
    let new_tip = commit(new);
    let interdiff = between(
        &repo.repo,
        Version {
            base: old_base,
            tip: old_tip,
        },
        Version {
            base: new_base,
            tip: new_tip,
        },
    )
    .unwrap();
    (repo, interdiff)
}

/// The `+` and `-` lines of the diff.
fn shown(repo: &TestRepo, interdiff: &Interdiff) -> Vec<String> {
    let trees = [&interdiff.carried, &interdiff.new].map(|t| t.to_string());
    let [old, new] = &trees;
    let args = ["diff", "--no-color", "--no-ext-diff", "-U0", old, new];
    git::run_git_stdout(&repo.workdir(), &args)
        .unwrap()
        .lines()
        .skip_while(|l| !l.starts_with("@@"))
        .filter(|l| l.starts_with(['+', '-']) && !l.starts_with("+++") && !l.starts_with("---"))
        .map(String::from)
        .collect()
}

#[test]
fn a_rebase_alone_shows_nothing() {
    let (repo, interdiff) = versions(
        "a\nb\nc\nd\ne\n",
        "a\nb\nc\nd\nMINE\n",
        "UP\na\nb\nc\nd\ne\n",
        "UP\na\nb\nc\nd\nMINE\n",
    );
    assert_eq!(shown(&repo, &interdiff), Vec::<String>::new());
    assert!(interdiff.conflicts.is_empty());
}

#[test]
fn an_edit_made_without_a_rebase_shows_alone() {
    let repo = TestRepo::new();
    let commit = |text: &str| repo.commit_multi(&[("f.txt", text)], "change");
    let base = commit("a\nb\n");
    let old = commit("a\nMINE\n");
    repo.reset_hard(base);
    let new = commit("a\nMINE2\n");
    let versions = [old, new].map(|tip| Version { base, tip });
    let interdiff = between(&repo.repo, versions[0], versions[1]).unwrap();
    assert_eq!(shown(&repo, &interdiff), ["-MINE", "+MINE2"]);
    assert!(interdiff.conflicts.is_empty());
}

#[test]
fn an_edit_made_with_the_rebase_shows_alone() {
    let (repo, interdiff) = versions(
        "a\nb\nc\nd\ne\n",
        "a\nb\nc\nd\nMINE\n",
        "UP\na\nb\nc\nd\ne\n",
        "UP\na\nb\nc\nd\nMINE2\n",
    );
    assert_eq!(shown(&repo, &interdiff), ["-MINE", "+MINE2"]);
}

#[test]
fn a_conflict_resolved_by_keeping_both_sides_shows_nothing() {
    for resolved in [
        "a\nUP1\nUP2\nMINE1\nMINE2\nb\n",
        "a\nMINE1\nMINE2\nUP1\nUP2\nb\n",
        "a\nMINE1\nUP1\nMINE2\nUP2\nb\n",
    ] {
        let (repo, interdiff) = versions(
            "a\nb\n",
            "a\nMINE1\nMINE2\nb\n",
            "a\nUP1\nUP2\nb\n",
            resolved,
        );
        assert_eq!(interdiff.conflicts, ["f.txt"]);
        assert_eq!(shown(&repo, &interdiff), Vec::<String>::new(), "{resolved}");
    }
}

#[test]
fn a_conflict_shows_what_its_resolution_dropped_and_wrote() {
    let (repo, interdiff) = versions("a\nb\nc\n", "a\nMINE\nc\n", "a\nUP\nc\n", "a\nBOTH\nc\n");
    assert_eq!(shown(&repo, &interdiff), ["-UP", "-MINE", "+BOTH"]);

    let (repo, interdiff) = versions("a\nb\nc\n", "a\nMINE\nc\n", "a\nUP\nc\n", "a\nUP\nc\n");
    assert_eq!(shown(&repo, &interdiff), ["-MINE"]);
}

#[test]
fn a_line_one_side_removed_shows_when_the_resolution_brings_it_back() {
    let settled = settle_text(
        b"a\nb\nc\n",
        b"a\nUP\nc\n",
        b"a\nb\nMINE\nc\n",
        b"a\nb\nUP\nMINE\nc\n",
    );
    assert_eq!(String::from_utf8(settled).unwrap(), "a\nUP\nMINE\nc\n");
}

#[test]
fn a_line_both_sides_added_is_expected_once() {
    let diff = |new: &str| {
        let (repo, interdiff) = versions("a\nb\n", "a\n\nMINE\nb\n", "a\n\nUP\nb\n", new);
        shown(&repo, &interdiff)
    };
    assert_eq!(diff("a\n\nUP\nMINE\nb\n"), Vec::<String>::new());
    assert_eq!(diff("a\n\nUP\n\nMINE\nb\n"), Vec::<String>::new());
    assert_eq!(diff("a\n\nUP\n\nNEW\nMINE\nb\n"), ["+", "+NEW"]);
}

/// A blank line parts each block from the one before it.
#[test]
fn blocks_both_sides_added_show_nothing_when_both_are_kept_whole() {
    let block = |name: &str| format!("\n{name} {{\n}}\n");
    let (mine, up) = (block("mine"), block("up"));
    let file = |blocks: &str| format!("a {{\n}}\n{blocks}end\n");
    for kept in [[&up[..], &mine].concat(), [&mine[..], &up].concat()] {
        let (repo, interdiff) = versions(&file(""), &file(&mine), &file(&up), &file(&kept));
        assert_eq!(shown(&repo, &interdiff), Vec::<String>::new(), "{kept}");
    }
}

/// Taken twice, the `u` both sides added would hide the one of the new block.
#[test]
fn a_line_both_sides_added_does_not_hide_the_same_line_added_since() {
    let (repo, interdiff) = versions(
        "s\nt\nw\nx\n",
        "s\nt2\nu\nw\nx\n",
        "s\nt\nu\nw2\nx\n",
        "s\nt2\nu\nw2\nx\n\nnew:\ns\nt2\nu\nw2\nx\n",
    );
    assert_eq!(
        shown(&repo, &interdiff),
        ["+", "+new:", "+s", "+t2", "+u", "+w2", "+x"]
    );
}

#[test]
fn a_line_both_sides_edited_shows_even_when_it_holds_both_edits() {
    let (repo, interdiff) = versions(
        "x = get(p);\n",
        "y = info(p);\n",
        "x = await get(p);\n",
        "y = await info(p);\n",
    );
    assert_eq!(
        shown(&repo, &interdiff),
        ["-x = await get(p);", "-y = info(p);", "+y = await info(p);"]
    );
}

/// Upstream has the bottom commit of a stack; the one above it rewrote the
/// same lines, which conflicts when both are merged as one.
#[test]
fn a_stack_whose_bottom_landed_shows_only_the_edit_above() {
    let repo = TestRepo::new();
    let commit = |text: &str| repo.commit_multi(&[("f.txt", text)], "change");
    let old_base = commit("a\nb\n");
    commit("a\np\nq\nb\n");
    let old_tip = commit("a\np\n# q\nb\n");
    repo.reset_hard(old_base);
    let new_base = commit("a\np\nq\nb\n");
    let old = Version {
        base: old_base,
        tip: old_tip,
    };
    let compare = |text: &str| {
        repo.reset_hard(new_base);
        let new = Version {
            base: new_base,
            tip: commit(text),
        };
        let interdiff = between(&repo.repo, old, new).unwrap();
        assert!(interdiff.conflicts.is_empty());
        shown(&repo, &interdiff)
    };
    assert_eq!(compare("a\np\n# q\nb\n"), Vec::<String>::new());
    assert_eq!(compare("a\np\nq\nb\nz\n"), ["-# q", "+q", "+z"]);
}

/// The commit above takes back what the landed one added. Merged as one, the
/// stack no longer says so, and upstream's `X` would stay.
#[test]
fn a_stack_whose_bottom_landed_still_takes_back_what_it_added() {
    let repo = TestRepo::new();
    let commit =
        |text: &str, other: &str| repo.commit_multi(&[("f.txt", text), ("g.txt", other)], "change");
    let old_base = commit("a\nb\n", "");
    commit("a\nX\nb\n", "");
    let old_tip = commit("a\nb\n", "g\n");
    repo.reset_hard(old_base);
    let new_base = commit("a\nX\nb\n", "");
    let old = Version {
        base: old_base,
        tip: old_tip,
    };
    let compare = |text: &str| {
        repo.reset_hard(new_base);
        let new = Version {
            base: new_base,
            tip: commit(text, "g\n"),
        };
        let interdiff = between(&repo.repo, old, new).unwrap();
        assert!(interdiff.conflicts.is_empty());
        shown(&repo, &interdiff)
    };
    assert_eq!(compare("a\nb\n"), Vec::<String>::new());
    assert_eq!(compare("a\nX\nb\n"), ["+X"]);
}

#[test]
fn a_stack_one_commit_of_which_conflicts_is_merged_as_one() {
    let repo = TestRepo::new();
    let commit =
        |text: &str, other: &str| repo.commit_multi(&[("f.txt", text), ("g.txt", other)], "change");
    let old_base = commit("a\nb\nc\n", "");
    commit("a\nMINE\nc\n", "");
    let old_tip = commit("a\nMINE\nc\n", "g\n");
    repo.reset_hard(old_base);
    let new_base = commit("a\nUP\nc\n", "");
    let new_tip = commit("a\nBOTH\nc\n", "g\n");
    let old = Version {
        base: old_base,
        tip: old_tip,
    };
    let new = Version {
        base: new_base,
        tip: new_tip,
    };
    let interdiff = between(&repo.repo, old, new).unwrap();
    assert_eq!(interdiff.conflicts, ["f.txt"]);
    assert_eq!(shown(&repo, &interdiff), ["-UP", "-MINE", "+BOTH"]);
}

/// The conflict of the third commit must not undo the replay of those below
/// it: merged as one from the bottom, the stack keeps the `X` it took back.
#[test]
fn a_conflict_keeps_what_replayed_below_it() {
    let repo = TestRepo::new();
    let commit = |f: &str, h: &str| repo.commit_multi(&[("f.txt", f), ("h.txt", h)], "change");
    let old_base = commit("a\nb\n", "1\n2\n3\n");
    commit("a\nX\nb\n", "1\n2\n3\n");
    commit("a\nb\n", "1\n2\n3\n");
    commit("a\nb\n", "1\nMINE\n3\n");
    let old_tip = commit("a\nb\nEND\n", "1\nMINE\n3\n");
    repo.reset_hard(old_base);
    let new_base = commit("a\nX\nb\n", "1\nUP\n3\n");
    let old = Version {
        base: old_base,
        tip: old_tip,
    };
    let compare = |f: &str| {
        repo.reset_hard(new_base);
        let new = Version {
            base: new_base,
            tip: commit(f, "1\nUP\nMINE\n3\n"),
        };
        let interdiff = between(&repo.repo, old, new).unwrap();
        assert_eq!(interdiff.conflicts, ["h.txt"]);
        shown(&repo, &interdiff)
    };
    assert_eq!(compare("a\nb\nEND\n"), Vec::<String>::new());
    assert_eq!(compare("a\nX\nb\nEND\n"), ["+X"]);
}

#[test]
fn an_edited_line_dropped_beside_an_added_one_shows() {
    let (repo, interdiff) = versions("a\nb\n", "a\nb\nMINE\n", "a\nUP\n", "a\nMINE\n");
    assert_eq!(shown(&repo, &interdiff), ["-UP"]);
}

#[test]
fn a_last_line_without_a_newline_stays_a_line_of_its_own() {
    let settled = settle_text(b"a\nz", b"a\nUP\nz", b"a\nMINE\nz\nEND", b"");
    assert_eq!(String::from_utf8(settled).unwrap(), "a\nUP\nMINE\nz\nEND");
}

#[test]
fn a_file_both_versions_delete_shows_nothing_when_upstream_changed_it() {
    for (base, upstream) in [("a\nb\n", "a\nUP\n"), ("a\0b", "a\0UP")] {
        let repo = TestRepo::new();
        let delete = || {
            git::run_git(&repo.workdir(), &["rm", "-q", "f.txt"]).unwrap();
            git::run_git(&repo.workdir(), &["commit", "-qm", "delete"]).unwrap();
            repo.head_oid()
        };
        let old_base = repo.commit_multi(&[("f.txt", base)], "base");
        let old = Version {
            base: old_base,
            tip: delete(),
        };
        repo.reset_hard(old_base);
        let new_base = repo.commit_multi(&[("f.txt", upstream)], "upstream");
        let new = Version {
            base: new_base,
            tip: delete(),
        };
        let interdiff = between(&repo.repo, old, new).unwrap();
        assert_eq!(interdiff.conflicts, ["f.txt"]);
        assert_eq!(interdiff.carried, interdiff.new, "{base:?}");
    }
}

/// The commits are built without the working tree, where Windows has no
/// executable bit.
#[test]
fn a_conflicted_file_keeps_the_mode_change_of_either_side() {
    const PLAIN: i32 = 0o100644;
    const EXECUTABLE: i32 = 0o100755;
    let t = TestRepo::new();
    let repo = &t.repo;
    let commit = |parent: Option<Oid>, text: &str, mode: i32| {
        let mut tree = repo.treebuilder(None).unwrap();
        let blob = repo.blob(text.as_bytes()).unwrap();
        tree.insert("f.txt", blob, mode).unwrap();
        let tree = repo.find_tree(tree.write().unwrap()).unwrap();
        let author = git2::Signature::now("Test", "test@example.com").unwrap();
        let parent = parent.map(|p| repo.find_commit(p).unwrap());
        let parents: Vec<_> = parent.iter().collect();
        repo.commit(None, &author, &author, "change", &tree, &parents)
            .unwrap()
    };
    let old_base = commit(None, "a\nb\n", PLAIN);
    for (mine, up) in [(PLAIN, EXECUTABLE), (EXECUTABLE, PLAIN)] {
        let old = Version {
            base: old_base,
            tip: commit(Some(old_base), "a\nMINE\nb\n", mine),
        };
        let new_base = commit(Some(old_base), "a\nUP\nb\n", up);
        for resolved in [PLAIN, EXECUTABLE] {
            let new = Version {
                base: new_base,
                tip: commit(Some(new_base), "a\nUP\nMINE\nb\n", resolved),
            };
            let interdiff = between(repo, old, new).unwrap();
            assert_eq!(interdiff.conflicts, ["f.txt"]);
            let carried = repo.find_tree(interdiff.carried).unwrap();
            let carried = carried.get_name("f.txt").unwrap();
            assert_eq!(carried.filemode(), EXECUTABLE);
            assert_eq!(shown(&t, &interdiff), Vec::<String>::new());
        }
    }
}

#[test]
fn a_file_removed_upstream_shows_only_the_lines_of_the_author() {
    let repo = TestRepo::new();
    let old_base = repo.commit_multi(&[("f.txt", "a\nb\n")], "base");
    let old_tip = repo.commit_multi(&[("f.txt", "a\nMINE\nb\n")], "change");
    repo.reset_hard(old_base);
    std::fs::remove_file(repo.workdir().join("f.txt")).unwrap();
    git::run_git(&repo.workdir(), &["commit", "-qam", "upstream removes it"]).unwrap();
    let new_base = repo.head_oid();
    repo.write_file("g.txt", "a\n");
    git::run_git(&repo.workdir(), &["add", "g.txt"]).unwrap();
    git::run_git(&repo.workdir(), &["commit", "-qm", "change"]).unwrap();
    let new_tip = repo.head_oid();
    let old = Version {
        base: old_base,
        tip: old_tip,
    };
    let new = Version {
        base: new_base,
        tip: new_tip,
    };
    let interdiff = between(&repo.repo, old, new).unwrap();
    assert_eq!(shown(&repo, &interdiff), ["-MINE", "+a"]);
}
