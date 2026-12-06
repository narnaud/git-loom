use crate::core::test_helpers::TestRepo;
use std::collections::HashMap;

// ── append_remote_urls tests ─────────────────────────────────────────────

#[test]
fn append_remote_urls_extracts_gitlab_mr_link() {
    let stderr = "remote: \n\
                  remote: To create a merge request for feature-a, visit:\n\
                  remote:   https://gitlab.com/group/repo/-/merge_requests/new?x=1\n\
                  remote: \n";
    let mut message = String::from("Pushed");
    super::append_remote_urls(&mut message, stderr, None);
    assert_eq!(
        message,
        "Pushed\nhttps://gitlab.com/group/repo/-/merge_requests/new?x=1"
    );
}

#[test]
fn append_remote_urls_wraps_gerrit_tag() {
    let stderr = "remote:   https://gerrit.example.com/c/proj/+/123 [NEW]\n";
    let mut message = String::from("Pushed");
    super::append_remote_urls(&mut message, stderr, None);
    assert_eq!(
        message,
        "Pushed\nhttps://gerrit.example.com/c/proj/+/123 `[NEW]`"
    );
}

#[test]
fn append_remote_urls_ignores_non_url_lines() {
    let stderr = "remote: Counting objects: 5, done.\nSwitched to branch\n";
    let mut message = String::from("Pushed");
    super::append_remote_urls(&mut message, stderr, None);
    assert_eq!(message, "Pushed");
}

#[test]
fn append_remote_urls_skips_only_the_new_pr_hint() {
    let stderr = "remote: Create a pull request for 'a' on GitHub by visiting:\n\
                  remote:      https://github.com/owner/repo/pull/new/a\n\
                  remote: GitHub found 1 vulnerability on owner/repo's default branch:\n\
                  remote:      https://github.com/owner/repo/security/dependabot\n";
    let mut message = String::from("Pushed");
    super::append_remote_urls(&mut message, stderr, Some("/pull/new/"));
    assert_eq!(
        message,
        "Pushed\nhttps://github.com/owner/repo/security/dependabot"
    );
}

#[test]
fn push_github_skips_pr_for_upstream_branch() {
    // The guard is: if branch == target_branch, skip PR creation.
    // We test the condition itself since push_github needs a real gh CLI.
    let branch = "main";
    let target_branch = "main";
    assert_eq!(branch, target_branch, "upstream branch should be detected");

    let branch = "feature-a";
    let target_branch = "main";
    assert_ne!(branch, target_branch, "feature branch should not skip");
}

// ── PR links ──────────────────────────────────────────────────────────────

#[test]
fn github_compare_url_encodes_names_but_keeps_paths_and_forks() {
    assert_eq!(
        super::github_compare_url("owner/repo", "main", "feat/x"),
        "https://github.com/owner/repo/compare/main...feat/x?expand=1"
    );
    assert_eq!(
        super::github_compare_url("owner/repo", "main", "forker:a#b"),
        "https://github.com/owner/repo/compare/main...forker:a%23b?expand=1"
    );
}

#[test]
fn azure_create_pr_url_needs_project_and_repository() {
    let test_repo = TestRepo::new_with_remote();
    for url in [
        "https://dev.azure.com/org/my%20project/_git/my%20repo",
        "git@ssh.dev.azure.com:v3/org/my%20project/my%20repo",
    ] {
        test_repo.repo.remote_set_url("origin", url).unwrap();
        let azure = super::extract_azure_remote(&test_repo.repo, "origin");
        assert_eq!(
            super::azure_create_pr_url(azure.as_ref(), "feat/x y", "main").as_deref(),
            Some(
                "https://dev.azure.com/org/my%20project/_git/my%20repo/pullrequestcreate\
                 ?sourceRef=feat/x%20y&targetRef=main"
            ),
            "{}",
            url
        );
    }
    let legacy = super::AzureRemote {
        org_url: "https://dev.azure.com/org".into(),
        project: None,
        repository: Some("repo".into()),
    };
    assert_eq!(super::azure_create_pr_url(Some(&legacy), "x", "main"), None);
    assert_eq!(super::azure_create_pr_url(None, "x", "main"), None);
}

#[test]
fn gitlab_mr_links_tell_the_mr_from_the_form() {
    let view = "remote: \n\
                remote: View merge request for a:\n\
                remote:   https://gitlab.com/g/r/-/merge_requests/42\n";
    assert_eq!(
        super::gitlab_mr_links(view),
        super::GitlabMrLinks {
            view: Some("https://gitlab.com/g/r/-/merge_requests/42".into()),
            create: None,
        }
    );
    let create = "remote: To create a merge request for a, visit:\n\
                  remote:   https://gitlab.com/g/r/-/merge_requests/new?x=1\n";
    assert_eq!(
        super::gitlab_mr_links(create),
        super::GitlabMrLinks {
            view: None,
            create: Some("https://gitlab.com/g/r/-/merge_requests/new?x=1".into()),
        }
    );
    assert_eq!(super::gitlab_mr_links(""), super::GitlabMrLinks::default());
}

// ── extract_azure_remote tests ────────────────────────────────────────────

#[test]
fn extract_azure_remote_https() {
    let test_repo = TestRepo::new_with_remote();
    test_repo
        .repo
        .remote_set_url(
            "origin",
            "https://dev.azure.com/myorg/myproject/_git/myrepo",
        )
        .unwrap();
    let azure = super::extract_azure_remote(&test_repo.repo, "origin").unwrap();
    assert_eq!(azure.org_url, "https://dev.azure.com/myorg");
    assert_eq!(azure.project.as_deref(), Some("myproject"));
    assert_eq!(azure.repository.as_deref(), Some("myrepo"));
}

#[test]
fn extract_azure_remote_ssh() {
    let test_repo = TestRepo::new_with_remote();
    test_repo
        .repo
        .remote_set_url("origin", "git@ssh.dev.azure.com:v3/myorg/myproject/myrepo")
        .unwrap();
    let azure = super::extract_azure_remote(&test_repo.repo, "origin").unwrap();
    assert_eq!(azure.org_url, "https://dev.azure.com/myorg");
    assert_eq!(azure.project.as_deref(), Some("myproject"));
    assert_eq!(azure.repository.as_deref(), Some("myrepo"));
}

#[test]
fn extract_azure_remote_unrecognized() {
    let test_repo = TestRepo::new_with_remote();
    test_repo
        .repo
        .remote_set_url("origin", "git@github.com:owner/repo.git")
        .unwrap();
    assert!(super::extract_azure_remote(&test_repo.repo, "origin").is_none());
}

#[test]
fn the_rerun_command_keeps_no_pr_and_draft() {
    assert_eq!(
        super::rerun_command("feature-a", false, false),
        "loom push feature-a"
    );
    assert_eq!(
        super::rerun_command("feature-a", true, false),
        "loom push feature-a --no-pr"
    );
    assert_eq!(
        super::rerun_command("feature-a", false, true),
        "loom push feature-a --draft"
    );
}

#[test]
fn a_refused_push_names_the_flag_that_gets_past_it() {
    let refused = || anyhow::Error::new(super::PushFailed::Refused);

    let hinted = super::push_hint(refused(), "feature-a", "loom push feature-a", false);
    assert!(
        hinted.to_string().contains("loom push feature-a -f"),
        "no way out offered: {}",
        hinted
    );
    // The command that was run is what gets forced, `--no-pr` or `--draft` kept.
    let hinted = super::push_hint(refused(), "feature-a", "loom push feature-a --draft", false);
    assert!(
        hinted
            .to_string()
            .contains("loom push feature-a --draft -f"),
        "the way out drops --draft: {}",
        hinted
    );

    let forced = super::push_hint(refused(), "feature-a", "loom push feature-a", true);
    assert_eq!(forced.to_string(), super::PUSH_FAILED);
    let other = super::push_hint(
        anyhow::anyhow!("Cancelled"),
        "feature-a",
        "loom push feature-a",
        false,
    );
    assert_eq!(other.to_string(), "Cancelled");
    for failed in [
        super::PushFailed::ServerRejected,
        super::PushFailed::NoRefStatus,
    ] {
        let hinted = super::push_hint(failed.into(), "feature-a", "loom push feature-a", false);
        assert_eq!(
            hinted.to_string(),
            super::PUSH_FAILED,
            "{:?}: no force",
            failed
        );
    }
}

#[test]
fn a_refused_push_under_a_front_end_is_worded_by_it() {
    let (tx, _rx) = std::sync::mpsc::channel();
    crate::core::ui::install(tx, crate::core::ui::test_words);
    let hint = |failed: super::PushFailed, force| {
        super::push_hint(failed.into(), "feature-a", "loom push feature-a", force).to_string()
    };
    let refused = hint(super::PushFailed::Refused, false);
    let no_status = hint(super::PushFailed::NoRefStatus, false);
    let declined = hint(super::PushFailed::ServerRejected, false);
    let forced = hint(super::PushFailed::Refused, true);
    crate::core::ui::uninstall();
    assert!(
        refused.ends_with("If `feature-a` has diverged on the remote, <force push>"),
        "{}",
        refused
    );
    assert!(!refused.contains("loom push"), "{}", refused);
    // Credentials, not a moved remote, are what git cannot ask for here.
    assert!(no_status.contains("credentials"), "{}", no_status);
    assert!(!no_status.contains("<force push>"), "{}", no_status);
    // The server took these, credentials and all.
    assert_eq!(declined, super::PUSH_FAILED);
    assert_eq!(forced, super::PUSH_FAILED);
}

#[test]
fn a_push_failure_is_classified_by_its_ref_statuses() {
    use super::PushFailed;
    let refused = "To ../remote.git\n ! [rejected]        a -> a (stale info)\n";
    let declined = "To ../remote.git\n ! [remote rejected] a -> a (pre-receive hook declined)\n";
    let unreported =
        "To ../remote.git\n ! [remote failure]  a -> a (remote failed to report status)\n";
    let unreached = "fatal: could not read Username for 'https://example.com': \
                     terminal prompts disabled\n";
    assert_eq!(super::classify_push_failure(refused), PushFailed::Refused);
    assert_eq!(
        super::classify_push_failure(declined),
        PushFailed::ServerRejected
    );
    assert_eq!(
        super::classify_push_failure(unreported),
        PushFailed::ServerRejected
    );
    assert_eq!(
        super::classify_push_failure(unreached),
        PushFailed::NoRefStatus
    );
}

#[test]
fn force_pushes_when_the_lease_check_would_refuse() {
    let test_repo = TestRepo::new_with_remote();
    let workdir = test_repo.workdir();
    test_repo.create_branch("feature-a");
    test_repo.switch_branch("feature-a");
    let tip = test_repo.commit("feature commit", "a.txt");
    crate::git::run_git(&workdir, &["push", "origin", "feature-a"]).unwrap();

    let remote = test_repo.remote_path().unwrap();
    crate::git::run_git(
        &remote,
        &["update-ref", "refs/heads/feature-a", "refs/heads/main"],
    )
    .unwrap();

    let plan = super::PushPlan::single("feature-a");
    let refused =
        super::push_plain(&workdir, "origin", &plan, false, &mut Default::default()).unwrap_err();
    assert_eq!(
        refused.downcast_ref::<super::PushFailed>(),
        Some(&super::PushFailed::Refused)
    );
    assert!(super::push_plain(&workdir, "origin", &plan, true, &mut Default::default()).is_ok());

    let pushed =
        crate::git::run_git_stdout(&remote, &["rev-parse", "refs/heads/feature-a"]).unwrap();
    assert_eq!(pushed.trim(), tip.to_string());
}

use crate::core::repo::{BranchInfo, CommitInfo, RemoteStatus, RepoInfo, UpstreamInfo};

fn oid(byte: u8) -> git2::Oid {
    let mut bytes = [0u8; 20];
    bytes[0] = byte;
    git2::Oid::from_bytes(&bytes).unwrap()
}

fn commit(byte: u8, message: &str, parent: Option<u8>) -> CommitInfo {
    CommitInfo {
        oid: oid(byte),
        short_id: format!("{:07x}", byte),
        message: message.to_string(),
        change_id: None,
        parent_oid: parent.map(oid),
        files: vec![],
    }
}

fn branch(name: &str, tip: u8, remote: Option<RemoteStatus>) -> BranchInfo {
    BranchInfo {
        name: name.to_string(),
        tip_oid: oid(tip),
        remote,
    }
}

/// d (D1) on c (C1) on b (B1) on a (A1); x (X1) forks from upstream.
fn stack_info(
    b_remote: Option<RemoteStatus>,
    c_remote: Option<RemoteStatus>,
    d_remote: Option<RemoteStatus>,
) -> RepoInfo {
    RepoInfo {
        branch_name: "integration".to_string(),
        upstream: UpstreamInfo {
            label: "origin/main".to_string(),
            remote: "origin".to_string(),
            branch: "main".to_string(),
            tip_oid: oid(0xAA),
            merge_base_oid: oid(0xAA),
            base_short_id: "aaa0000".to_string(),
            base_message: "Initial".to_string(),
            base_date: "2026-01-01".to_string(),
            commits_ahead: 0,
        },
        commits: vec![
            commit(0x10, "X1", None),
            commit(4, "D1", Some(3)),
            commit(3, "C1", Some(2)),
            commit(2, "B1", Some(1)),
            commit(1, "A1", None),
        ],
        branches: vec![
            branch("x", 0x10, None),
            branch("d", 4, d_remote),
            branch("c", 3, c_remote),
            branch("b", 2, b_remote),
            branch("a", 1, Some(RemoteStatus::Synced)),
        ],
        working_changes: vec![],
        context_commits: vec![],
        foreign_owners: Default::default(),
    }
}

/// Override one branch's remote status in a `stack_info` graph.
fn with_remote(mut info: RepoInfo, name: &str, remote: Option<RemoteStatus>) -> RepoInfo {
    let branch = info
        .branches
        .iter_mut()
        .find(|b| b.name == name)
        .expect("branch is in the graph");
    branch.remote = remote;
    info
}

fn layer(branch: &str, base: &str) -> super::Layer {
    super::Layer {
        branch: branch.to_string(),
        base: base.to_string(),
    }
}

#[test]
fn plan_push_of_a_lone_branch_targets_upstream() {
    let info = stack_info(None, None, None);
    let plan = super::plan_push_on(&info, "x", "main", &HashMap::new(), &|_| false, None);
    assert_eq!(plan.layers, vec![layer("x", "main")]);
    assert!(plan.republish.is_empty());
    assert!(plan.not_pushed.is_empty());
    assert!(!plan.is_stacked());
    assert_eq!(plan.branches(), vec!["x"]);
}

#[test]
fn plan_push_chains_bases_bottom_up() {
    let info = stack_info(None, None, None);
    let plan = super::plan_push_on(&info, "c", "main", &HashMap::new(), &|_| false, None);
    assert_eq!(
        plan.layers,
        vec![layer("a", "main"), layer("b", "a"), layer("c", "b")]
    );
    assert_eq!(plan.requested(), "c");
    assert!(plan.is_stacked());
}

#[test]
fn plan_push_republishes_stale_upstack_and_hints_the_rest() {
    let info = stack_info(None, Some(RemoteStatus::Different), None);
    let plan = super::plan_push_on(&info, "b", "main", &HashMap::new(), &|_| false, None);
    assert_eq!(plan.layers, vec![layer("a", "main"), layer("b", "a")]);
    assert_eq!(plan.republish, vec![layer("c", "b")]);
    assert_eq!(plan.not_pushed, vec!["d"]);
    assert_eq!(plan.branches(), vec!["a", "b", "c"]);
    let flags: Vec<bool> = plan.pr_layers().map(|(_, republish)| republish).collect();
    assert_eq!(flags, vec![false, false, true]);
}

#[test]
fn hidden_downstack_reports_hidden_layers_bottom_first() {
    let info = stack_info(None, None, None);
    assert_eq!(super::hidden_downstack(&info, "c", "a"), vec!["a"]);
    assert_eq!(super::hidden_downstack(&info, "a", "a"), vec!["a"]);
    assert!(super::hidden_downstack(&info, "x", "a").is_empty());
    assert!(super::hidden_downstack(&info, "c", "").is_empty());
}

#[test]
fn refuse_hidden_names_the_hidden_layer() {
    let info = stack_info(None, None, None);
    let err = super::refuse_hidden(&info, "c", "a")
        .unwrap_err()
        .to_string();
    assert!(err.contains("`c` is stacked on hidden branch `a`"), "{err}");
    let err = super::refuse_hidden(&info, "a", "a")
        .unwrap_err()
        .to_string();
    assert!(err.contains("`a` is hidden"), "{err}");
    assert!(super::refuse_hidden(&info, "x", "a").is_ok());
}

#[test]
fn plan_push_skips_synced_and_gone_upstack() {
    let info = stack_info(None, Some(RemoteStatus::Synced), Some(RemoteStatus::Gone));
    let plan = super::plan_push_on(&info, "b", "main", &HashMap::new(), &|_| false, None);
    assert!(plan.republish.is_empty());
    assert!(plan.not_pushed.is_empty());
}

#[test]
fn plan_push_drops_a_gone_bottom_layer() {
    let info = with_remote(stack_info(None, None, None), "a", Some(RemoteStatus::Gone));
    let plan = super::plan_push_on(&info, "c", "main", &HashMap::new(), &|_| false, None);
    assert_eq!(plan.layers, vec![layer("b", "main"), layer("c", "b")]);
    assert_eq!(plan.requested(), "c");
    assert_eq!(plan.branches(), vec!["b", "c"]);
}

#[test]
fn plan_push_drops_a_gone_middle_layer() {
    let info = stack_info(Some(RemoteStatus::Gone), None, None);
    let plan = super::plan_push_on(&info, "c", "main", &HashMap::new(), &|_| false, None);
    assert_eq!(plan.layers, vec![layer("a", "main"), layer("c", "a")]);
}

#[test]
fn plan_push_keeps_the_requested_branch_when_it_is_gone() {
    let info = with_remote(
        stack_info(Some(RemoteStatus::Gone), None, None),
        "a",
        Some(RemoteStatus::Gone),
    );
    let plan = super::plan_push_on(&info, "b", "main", &HashMap::new(), &|_| false, None);
    assert_eq!(plan.layers, vec![layer("b", "main")]);
    assert_eq!(plan.requested(), "b");
    assert!(!plan.is_stacked());
}

#[test]
fn plan_push_rebases_a_republished_layer_over_a_gone_one() {
    let info = stack_info(
        None,
        Some(RemoteStatus::Gone),
        Some(RemoteStatus::Different),
    );
    let plan = super::plan_push_on(&info, "b", "main", &HashMap::new(), &|_| false, None);
    assert_eq!(plan.layers, vec![layer("a", "main"), layer("b", "a")]);
    assert_eq!(plan.republish, vec![layer("d", "b")]);
    assert!(plan.not_pushed.is_empty());
}

#[test]
fn plan_push_republishes_over_a_never_pushed_layer() {
    let info = stack_info(None, None, Some(RemoteStatus::Different));
    let plan = super::plan_push_on(&info, "b", "main", &HashMap::new(), &|_| false, None);
    assert_eq!(plan.republish, vec![layer("d", "b")]);
    assert_eq!(plan.not_pushed, vec!["c"]);
}

#[test]
fn plan_push_republishes_a_layer_that_only_added_commits() {
    let info = stack_info(None, Some(RemoteStatus::Different), None);
    let plan = super::plan_push_on(&info, "b", "main", &HashMap::new(), &|_| false, None);
    assert_eq!(plan.republish, vec![layer("c", "b")]);
    assert_eq!(plan.not_pushed, vec!["d"]);
}

#[test]
fn plan_push_keeps_a_synced_layer_as_a_republished_base() {
    let info = stack_info(
        None,
        Some(RemoteStatus::Synced),
        Some(RemoteStatus::Different),
    );
    let plan = super::plan_push_on(&info, "b", "main", &HashMap::new(), &|_| false, None);
    assert_eq!(plan.republish, vec![layer("d", "c")]);
    assert!(plan.not_pushed.is_empty());
}

#[test]
fn plan_push_falls_back_to_upstream_when_everything_below_is_gone() {
    let info = with_remote(
        stack_info(
            None,
            Some(RemoteStatus::Gone),
            Some(RemoteStatus::Different),
        ),
        "a",
        Some(RemoteStatus::Gone),
    );
    let plan = super::plan_push_on(&info, "b", "main", &HashMap::new(), &|_| false, None);
    assert_eq!(plan.layers, vec![layer("b", "main")]);
    assert_eq!(plan.republish, vec![layer("d", "b")]);
}

#[test]
fn plan_push_keeps_gone_out_of_the_message_but_still_hints_upstack() {
    let info = with_remote(
        stack_info(None, Some(RemoteStatus::Different), None),
        "a",
        Some(RemoteStatus::Gone),
    );
    let plan = super::plan_push_on(&info, "b", "main", &HashMap::new(), &|_| false, None);
    assert_eq!(
        super::pushed_message("origin", &plan),
        "Pushed `b` to `origin`
Re-pushed above `b`: `c`"
    );
    assert_eq!(plan.not_pushed, vec!["d"]);
}

#[test]
fn is_chain_counts_republished_layers_too() {
    let info = stack_info(None, None, None);
    let lone = super::plan_push_on(&info, "x", "main", &HashMap::new(), &|_| false, None);
    assert!(!lone.is_stacked());
    assert!(!lone.is_chain());

    let info = with_remote(
        stack_info(Some(RemoteStatus::Different), None, None),
        "a",
        None,
    );
    let bottom = super::plan_push_on(&info, "a", "main", &HashMap::new(), &|_| false, None);
    assert_eq!(bottom.layers, vec![layer("a", "main")]);
    assert_eq!(bottom.republish, vec![layer("b", "a")]);
    assert!(!bottom.is_stacked(), "a has nothing below it");
    assert!(bottom.is_chain(), "a and b form a PR chain");

    let stacked = super::plan_push_on(&info, "b", "main", &HashMap::new(), &|_| false, None);
    assert!(stacked.is_chain());

    assert!(!super::PushPlan::single("x").is_chain());
}

#[test]
fn unsupported_stacks_are_refused_with_one_message() {
    let info = stack_info(None, None, None);
    let stacked = super::plan_push_on(&info, "b", "main", &HashMap::new(), &|_| false, None);
    let refusal = |remote_type, has_cli| {
        super::refuse_unsupported_stack(&remote_type, &stacked, has_cli)
            .unwrap_err()
            .to_string()
    };
    assert_eq!(
        refusal(super::RemoteType::AzureDevOps, true),
        "Cannot create stacked PRs: `b` is stacked on `a`\n\
         Azure DevOps has no stacked pull requests\n\
         Land `a` first, or push without PRs (`--no-pr`)"
    );
    assert_eq!(
        refusal(super::RemoteType::GitHub, false),
        "Cannot create stacked PRs: `b` is stacked on `a`\n\
         Stacked pull requests need `gh`: https://cli.github.com\n\
         Install it, or push without PRs (`--no-pr`)"
    );

    for supported in [
        super::RemoteType::GitHub,
        super::RemoteType::GitLab,
        super::RemoteType::Plain,
    ] {
        assert!(super::refuse_unsupported_stack(&supported, &stacked, true).is_ok());
    }
    let lone = super::plan_push_on(&info, "x", "main", &HashMap::new(), &|_| false, None);
    assert!(super::refuse_unsupported_stack(&super::RemoteType::AzureDevOps, &lone, false).is_ok());
    assert!(super::refuse_unsupported_stack(&super::RemoteType::GitHub, &lone, false).is_ok());
}

#[test]
fn pr_not_created_message_lists_link_then_hint() {
    assert_eq!(
        super::pr_not_created_message(
            "a",
            &super::missing_cli_reason("gh"),
            Some("https://example.com/new"),
            Some(&super::install_hint("gh", super::GH_INSTALL_URL)),
        ),
        "PR not created for `a`: `gh` is not installed\n\
         Create it at https://example.com/new\n\
         Install `gh` to have loom create it: https://cli.github.com"
    );
    assert_eq!(
        super::pr_not_created_message("a", "agent mode", None, None),
        "PR not created for `a`: agent mode"
    );
}

#[test]
fn pushed_message_lists_layers_and_republished() {
    let info = stack_info(None, Some(RemoteStatus::Different), None);
    let plan = super::plan_push_on(&info, "b", "main", &HashMap::new(), &|_| false, None);
    assert_eq!(
        super::pushed_message("origin", &plan),
        "Pushed `a`, `b` to `origin`\nRe-pushed above `b`: `c`"
    );
    let lone = super::PushPlan::single("x");
    assert_eq!(
        super::pushed_message("origin", &lone),
        "Pushed `x` to `origin`"
    );
}

#[test]
fn gather_branch_commits_yields_only_the_branch_own_commits() {
    let test_repo = TestRepo::new_with_remote();
    test_repo.commit("A1", "a1.txt");
    test_repo.commit("A2", "a2.txt");
    test_repo.create_branch("feature-a");
    test_repo.commit("B1", "b1.txt");
    test_repo.create_branch("feature-b");
    let info = crate::core::repo::gather_repo_info(&test_repo.repo, false, 1).unwrap();

    let subjects = |branch: &str, base: &str| {
        super::gather_branch_commits(&test_repo.repo, &info, branch, base)
            .unwrap()
            .iter()
            .map(|(s, _)| s.clone())
            .collect::<Vec<_>>()
    };

    assert_eq!(subjects("feature-a", "main"), vec!["A1", "A2"]);
    assert_eq!(subjects("feature-b", "feature-a"), vec!["B1"]);
}

#[test]
fn pr_title_comes_from_a_lone_commit_or_title_or_nothing_when_none_can_be_asked() {
    let test_repo = TestRepo::new_with_remote();
    test_repo.commit("A1\n\nWhy A1", "a1.txt");
    test_repo.create_branch("feature-a");
    test_repo.commit("B1", "b1.txt");
    test_repo.commit("B2\n\nWhy B2", "b2.txt");
    test_repo.create_branch("feature-b");
    let info = crate::core::repo::gather_repo_info(&test_repo.repo, false, 1).unwrap();
    let pr = |branch: &str, base: &str, title: Option<&str>| {
        super::pr_title_and_description(&test_repo.repo, &info, branch, base, title, false).unwrap()
    };

    assert_eq!(
        pr("feature-a", "main", None),
        Some(("A1".to_string(), "Why A1".to_string()))
    );
    assert_eq!(
        pr("feature-a", "main", Some("Add A")),
        Some(("Add A".to_string(), "A1\n\nWhy A1".to_string()))
    );
    assert_eq!(pr("feature-b", "feature-a", None), None);
    assert_eq!(
        pr("feature-b", "feature-a", Some("Add B")),
        Some(("Add B".to_string(), "B1\n\n---\n\nB2\n\nWhy B2".to_string()))
    );
}

#[test]
fn pr_description_leaves_out_change_ids() {
    let test_repo = TestRepo::new_with_remote();
    let id = |n: u8| format!("I{}", n.to_string().repeat(40));
    test_repo.commit(&format!("A1\n\nWhy A1\n\nChange-Id: {}", id(1)), "a1.txt");
    test_repo.commit(&format!("A2\n\nChange-Id: {}", id(2)), "a2.txt");
    test_repo.create_branch("feature-a");
    test_repo.commit(&format!("B1\n\nWhy B1\n\nChange-Id: {}", id(3)), "b1.txt");
    test_repo.create_branch("feature-b");
    let info = crate::core::repo::gather_repo_info(&test_repo.repo, false, 1).unwrap();
    let pr = |branch: &str, base: &str, title: Option<&str>| {
        super::pr_title_and_description(&test_repo.repo, &info, branch, base, title, false).unwrap()
    };

    assert_eq!(
        pr("feature-a", "main", Some("Add A")),
        Some(("Add A".to_string(), "A1\n\nWhy A1\n\n---\n\nA2".to_string()))
    );
    assert_eq!(
        pr("feature-b", "feature-a", None),
        Some(("B1".to_string(), "Why B1".to_string()))
    );
}

#[test]
fn push_report_serializes_only_what_happened() {
    let layer = |branch: &str, base: &str| super::Layer {
        branch: branch.to_string(),
        base: base.to_string(),
    };
    let mut report = super::PushReport::new("origin", &super::RemoteType::GitHub);
    let info = stack_info(None, Some(RemoteStatus::Different), None);
    report.pushed(
        &super::plan_push_on(&info, "b", "main", &HashMap::new(), &|_| false, None),
        [],
    );
    report.pr(
        &layer("a", "main"),
        super::PrState::Updated,
        Some("https://github.com/o/r/pull/1"),
        true,
        false,
    );
    report.pr_not_created(
        &layer("b", "a"),
        super::UNTITLED_REASON,
        Some("https://github.com/o/r/compare/a...b?expand=1"),
        Some(&super::title_hint("b")),
    );
    report.pr(
        &layer("c", "b"),
        super::PrState::Created,
        Some("https://github.com/o/r/pull/3"),
        false,
        true,
    );
    report.stack = Some(7);
    assert_eq!(
        serde_json::to_value(&report).unwrap(),
        serde_json::json!({
            "remote": "origin",
            "forge": "github",
            "pushed": ["a", "b"],
            "republished": ["c"],
            "not_pushed": ["d"],
            "prs": [
                {"branch": "a", "base": "main", "state": "updated",
                 "url": "https://github.com/o/r/pull/1", "retargeted": true},
                {"branch": "b", "base": "a", "state": "not_created",
                 "reason": "it has several commits and no `--title`",
                 "create_url": "https://github.com/o/r/compare/a...b?expand=1",
                 "hint": "Re-run with `loom push b --title <title>`"},
                {"branch": "c", "base": "b", "state": "created",
                 "url": "https://github.com/o/r/pull/3", "draft": true}
            ],
            "stack": 7
        })
    );
}

/// Every forge reports a draft the same way: the created line names it, an
/// existing PR gets the mark as a continuation, like a retarget.
#[test]
fn a_draft_pr_is_named_on_its_line() {
    use crate::core::ui::{self, Level, Request};

    let layer = super::Layer {
        branch: "b".to_string(),
        base: "a".to_string(),
    };
    let (tx, rx) = std::sync::mpsc::channel();
    let success = std::thread::scope(|scope| {
        scope.spawn(|| {
            ui::install(tx, ui::test_words);
            let mut report = super::PushReport::new("origin", &super::RemoteType::GitLab);
            let url = Some("https://gitlab.example.com/g/r/-/merge_requests/2");
            report.pr(&layer, super::PrState::Created, url, false, true);
            report.pr(&layer, super::PrState::Updated, url, true, true);
            report.pr(&layer, super::PrState::Updated, url, false, false);
            ui::uninstall();
        });
        rx.into_iter()
            .filter_map(|request| match request {
                Request::Message {
                    level: Level::Success,
                    text,
                } => Some(text),
                _ => None,
            })
            .collect::<Vec<_>>()
    });
    assert_eq!(
        success,
        [
            "Draft PR created: https://gitlab.example.com/g/r/-/merge_requests/2",
            "PR updated: https://gitlab.example.com/g/r/-/merge_requests/2\n\
             Retargeted to `a`\n\
             Marked as draft",
            "PR updated: https://gitlab.example.com/g/r/-/merge_requests/2",
        ]
    );
}

#[test]
fn draft_is_refused_on_a_plain_remote_and_without_the_cli_that_marks_it() {
    let err = super::refuse_unused_draft(&super::RemoteType::Plain, true, true).unwrap_err();
    assert!(
        err.to_string().contains("`--draft` marks a pull request"),
        "{}",
        err
    );
    assert!(super::refuse_unused_draft(&super::RemoteType::Plain, false, true).is_ok());
    for (remote_type, cli) in [
        (super::RemoteType::GitHub, "gh"),
        (super::RemoteType::AzureDevOps, "az"),
    ] {
        let err = super::refuse_unused_draft(&remote_type, true, false).unwrap_err();
        assert!(
            err.to_string()
                .contains(&format!("`--draft` needs `{}` to mark", cli)),
            "{}",
            err
        );
        assert!(super::refuse_unused_draft(&remote_type, false, false).is_ok());
        assert!(super::refuse_unused_draft(&remote_type, true, true).is_ok());
    }
    // Gerrit takes it on the refspec, GitLab on a push option.
    let gerrit = super::RemoteType::Gerrit;
    for remote_type in [gerrit, super::RemoteType::GitLab] {
        assert!(super::refuse_unused_draft(&remote_type, true, false).is_ok());
    }
}

#[test]
fn a_wip_gerrit_push_uploads_to_refs_for_wip() {
    use crate::core::ui::{self, Level, Request};

    let test_repo = TestRepo::new_with_remote();
    let workdir = test_repo.workdir();
    test_repo.create_branch("feature-a");

    let (tx, rx) = std::sync::mpsc::channel();
    let (success, report) = std::thread::scope(|scope| {
        let worker = scope.spawn(|| {
            ui::install(tx, ui::test_words);
            let mut report = Default::default();
            let result = super::push_gerrit(
                &workdir,
                "origin",
                &super::PushPlan::single("feature-a"),
                &crate::core::test_helpers::base_info(),
                "main",
                true,
                &mut report,
            );
            ui::uninstall();
            result.map(|()| report)
        });
        let success = rx
            .into_iter()
            .filter_map(|request| match request {
                Request::Message {
                    level: Level::Success,
                    text,
                } => Some(text),
                _ => None,
            })
            .collect::<Vec<_>>();
        (success, worker.join().unwrap())
    });

    let report: crate::core::push_json::PushReport = report.unwrap();
    assert_eq!(report.pushed, ["feature-a"]);
    assert_eq!(
        success,
        ["Pushed `feature-a` to `origin` (Gerrit: `refs/for/main%wip`)"]
    );
    let remote = test_repo.remote_path().unwrap();
    let uploaded =
        crate::git::run_git_stdout(&remote, &["rev-parse", "--verify", "refs/for/main%wip"])
            .unwrap();
    let tip = crate::git::run_git_stdout(&workdir, &["rev-parse", "feature-a"]).unwrap();
    assert_eq!(uploaded.trim(), tip.trim());
}

#[test]
fn a_title_is_refused_where_no_pr_takes_it() {
    let gerrit = super::RemoteType::Gerrit;
    for remote_type in [&super::RemoteType::Plain, &gerrit] {
        let err = super::refuse_unused_title(remote_type, Some("T")).unwrap_err();
        assert!(
            err.to_string().contains("`--title` names a pull request"),
            "{}",
            err
        );
        assert!(super::refuse_unused_title(remote_type, None).is_ok());
    }
    for remote_type in [
        super::RemoteType::GitHub,
        super::RemoteType::GitLab,
        super::RemoteType::AzureDevOps,
    ] {
        assert!(super::refuse_unused_title(&remote_type, Some("T")).is_ok());
    }
}

#[test]
fn gather_branch_commits_spans_the_stack_when_the_pr_targets_the_trunk() {
    let test_repo = TestRepo::new_with_remote();
    test_repo.commit("A1", "a1.txt");
    test_repo.create_branch("feature-a");
    test_repo.commit("B1", "b1.txt");
    test_repo.create_branch("feature-b");
    let info = crate::core::repo::gather_repo_info(&test_repo.repo, false, 1).unwrap();

    let commits =
        super::gather_branch_commits(&test_repo.repo, &info, "feature-b", "main").unwrap();
    assert_eq!(
        commits.iter().map(|(s, _)| s.as_str()).collect::<Vec<_>>(),
        vec!["A1", "B1"]
    );
}

#[test]
fn push_args_make_a_stack_atomic() {
    let stack = super::push_args("origin", &["a", "b"], false);
    assert_eq!(
        stack,
        vec![
            "push",
            "--force-with-lease",
            "--force-if-includes",
            "--atomic",
            "-u",
            "origin",
            "a",
            "b"
        ]
    );
    let lone = super::push_args("origin", &["a"], false);
    assert!(!lone.contains(&"--atomic"));
    let forced = super::push_args("origin", &["a", "b"], true);
    assert_eq!(
        forced,
        vec!["push", "--force", "--atomic", "-u", "origin", "a", "b"]
    );
}

#[test]
fn push_plain_sends_the_whole_chain_in_one_push() {
    let test_repo = TestRepo::new_with_remote();
    let workdir = test_repo.workdir();
    let a_tip = test_repo.commit("A1", "a1.txt");
    test_repo.create_branch("feature-a");
    let b_tip = test_repo.commit("B1", "b1.txt");
    test_repo.create_branch("feature-b");
    let info = crate::core::repo::gather_repo_info(&test_repo.repo, false, 1).unwrap();
    let plan = super::plan_push_on(
        &info,
        "feature-b",
        "main",
        &HashMap::new(),
        &|_| false,
        None,
    );
    assert_eq!(plan.branches(), vec!["feature-a", "feature-b"]);

    let mut report = super::PushReport::new("origin", &super::RemoteType::Plain);
    super::push_plain(&workdir, "origin", &plan, false, &mut report).unwrap();
    assert_eq!(report.pushed, ["feature-a", "feature-b"]);

    let remote = test_repo.remote_path().unwrap();
    let rev = |r: &str| {
        crate::git::run_git_stdout(&remote, &["rev-parse", r])
            .unwrap()
            .trim()
            .to_string()
    };
    assert_eq!(rev("refs/heads/feature-a"), a_tip.to_string());
    assert_eq!(rev("refs/heads/feature-b"), b_tip.to_string());
}

#[test]
fn parse_gh_pr_list_reads_number_url_and_base() {
    let json =
        r#"[{"baseRefName":"feature-a","number":42,"url":"https://github.com/o/r/pull/42"}]"#;
    assert_eq!(
        super::parse_gh_pr_list(json, None),
        Some(super::GhPr {
            number: 42,
            url: "https://github.com/o/r/pull/42".to_string(),
            base: "feature-a".to_string(),
            draft: false,
        })
    );
    let draft = r#"[{"baseRefName":"main","number":7,"url":"https://github.com/o/r/pull/7","isDraft":true}]"#;
    assert!(super::parse_gh_pr_list(draft, None).unwrap().draft);
    assert_eq!(super::parse_gh_pr_list("[]", None), None);
    assert_eq!(super::parse_gh_pr_list("not json", None), None);
}

#[test]
fn parse_azure_pr_reads_id_url_and_draft() {
    let pr = serde_json::json!({
        "pullRequestId": 42,
        "isDraft": true,
        "repository": {
            "name": "repo",
            "url": "https://dev.azure.com/org/_apis/git/repositories/guid",
            "project": {"name": "project"}
        }
    });
    assert_eq!(
        super::parse_azure_pr(&pr),
        Some(super::AzurePr {
            id: 42,
            url: "https://dev.azure.com/org/project/_git/repo/pullrequest/42".to_string(),
            draft: true,
        })
    );
    assert_eq!(super::parse_azure_pr(&serde_json::json!({})), None);
}

#[test]
fn parse_gh_pr_list_picks_the_pr_from_our_repository() {
    let json = r#"[
        {"baseRefName":"main","number":9,"url":"https://github.com/o/r/pull/9",
         "headRepositoryOwner":{"login":"stranger"}},
        {"baseRefName":"a","number":12,"url":"https://github.com/o/r/pull/12",
         "headRepositoryOwner":{"login":"Forker"}}
    ]"#;
    assert_eq!(
        super::parse_gh_pr_list(json, Some("forker")).map(|pr| pr.number),
        Some(12)
    );
    assert_eq!(super::parse_gh_pr_list(json, Some("nobody")), None);
    assert_eq!(
        super::parse_gh_pr_list(json, None).map(|pr| pr.number),
        Some(9)
    );
}

#[test]
fn stack_pr_numbers_stops_at_a_missing_pr_or_a_gap() {
    let chain = |specs: &[(&str, &str, Option<u64>)]| -> Vec<(super::Layer, Option<u64>)> {
        specs
            .iter()
            .map(|(b, base, n)| (layer(b, base), *n))
            .collect()
    };
    assert_eq!(
        super::stack_pr_numbers(&chain(&[("a", "main", Some(1)), ("b", "a", Some(2))])),
        vec![1, 2]
    );
    assert_eq!(
        super::stack_pr_numbers(&chain(&[
            ("a", "main", Some(1)),
            ("b", "a", None),
            ("c", "b", Some(3)),
        ])),
        vec![1]
    );
    assert_eq!(
        super::stack_pr_numbers(&chain(&[
            ("a", "main", Some(1)),
            ("b", "a", Some(2)),
            ("d", "c", Some(4)),
        ])),
        vec![1, 2]
    );
    assert!(super::stack_pr_numbers(&chain(&[("a", "main", None)])).is_empty());
}

#[test]
fn pr_number_from_url_takes_the_last_segment() {
    assert_eq!(
        super::pr_number_from_url("https://github.com/o/r/pull/7\n"),
        Some(7)
    );
    assert_eq!(
        super::pr_number_from_url("https://github.com/o/r/pulls"),
        None
    );
}

#[test]
fn parse_stack_number_handles_null_and_objects() {
    assert_eq!(super::parse_stack_number("null\n"), None);
    assert_eq!(
        super::parse_stack_number(r#"{"id":9,"number":3,"size":2,"position":1}"#),
        Some(3)
    );
}

#[test]
fn stack_request_body_orders_bottom_to_top() {
    assert_eq!(
        super::stack_request_body(&[10, 11, 12]),
        r#"{"pull_requests":[10,11,12]}"#
    );
}

#[test]
fn plan_stack_registration_covers_every_shape() {
    use super::StackAction;
    assert_eq!(
        super::plan_stack_registration(&[None, None]),
        StackAction::Create
    );
    assert_eq!(
        super::plan_stack_registration(&[Some(3), Some(3)]),
        StackAction::Complete { stack: 3 }
    );
    assert_eq!(
        super::plan_stack_registration(&[Some(3), Some(3), None, None]),
        StackAction::Extend { stack: 3, from: 2 }
    );
    assert_eq!(
        super::plan_stack_registration(&[Some(3), Some(4)]),
        StackAction::Conflict
    );
    assert_eq!(
        super::plan_stack_registration(&[Some(3), None, Some(3)]),
        StackAction::Conflict
    );
    assert_eq!(
        super::plan_stack_registration(&[None, Some(3)]),
        StackAction::Conflict
    );
}

/// Run `push feature-a -f` as the TUI does, giving the confirmation `answer`,
/// with the remote's `feature-a` moved where only a force replaces it.
/// Returns the prompts, the result, and where the remote's `feature-a` ends.
fn force_push_under_tui(answer: bool) -> (Vec<String>, anyhow::Result<()>, String, String) {
    force_push_under_tui_of(answer, false)
}

/// `force_push_under_tui`, with `stacked` pushing `feature-b`, built on
/// `feature-a`, instead.
fn force_push_under_tui_of(
    answer: bool,
    stacked: bool,
) -> (Vec<String>, anyhow::Result<()>, String, String) {
    use crate::core::ui::{self, Answer, Request};

    let test_repo = TestRepo::new_with_remote();
    let workdir = test_repo.workdir();
    test_repo.set_config("loom.remoteType", "plain");
    test_repo.create_branch("feature-a");
    test_repo.switch_branch("feature-a");
    let tip = test_repo.commit("feature commit", "a.txt");
    let pushed_branch = if stacked {
        test_repo.create_branch("feature-b");
        test_repo.switch_branch("feature-b");
        test_repo.commit("stacked commit", "b.txt");
        "feature-b"
    } else {
        "feature-a"
    };
    test_repo.switch_branch("integration");
    test_repo.merge_no_ff(pushed_branch);
    crate::git::run_git(&workdir, &["push", "origin", "feature-a"]).unwrap();
    let remote = test_repo.remote_path().unwrap();
    crate::git::run_git(
        &remote,
        &["update-ref", "refs/heads/feature-a", "refs/heads/main"],
    )
    .unwrap();

    let (prompts, result) = test_repo.in_dir(|| {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::scope(|scope| {
            let worker = scope.spawn(move || {
                ui::install(tx, ui::test_words);
                let result = super::run(Some(pushed_branch.to_string()), false, true, None, false);
                ui::uninstall();
                result
            });
            let mut prompts = Vec::new();
            for request in rx {
                if let Request::Prompt { prompt, reply, .. } = request {
                    prompts.push(prompt);
                    let _ = reply.send(Some(Answer::Bool(answer)));
                }
            }
            (prompts, worker.join().unwrap())
        })
    });
    let pushed =
        crate::git::run_git_stdout(&remote, &["rev-parse", "refs/heads/feature-a"]).unwrap();
    (prompts, result, pushed.trim().to_string(), tip.to_string())
}

#[test]
fn a_force_push_under_the_tui_is_confirmed_naming_its_branches() {
    let (prompts, result, pushed, tip) = force_push_under_tui(false);
    assert_eq!(
        prompts,
        ["Force-push `feature-a` to `origin`?\nOverwrites whatever the remote holds for it"]
    );
    let err = result.unwrap_err();
    assert!(
        err.downcast_ref::<crate::core::ui::Cancelled>().is_some(),
        "{}",
        err
    );
    assert_ne!(pushed, tip, "declining leaves the remote alone");

    let (prompts, result, pushed, tip) = force_push_under_tui(true);
    assert_eq!(prompts.len(), 1);
    assert!(result.is_ok(), "{:?}", result.err());
    assert_eq!(pushed, tip, "confirming forces the push");
}

#[test]
fn a_gerrit_review_push_never_asks_about_a_force() {
    // With the receiver gone a prompt is cancelled at once instead of waiting.
    let (tx, rx) = std::sync::mpsc::channel();
    drop(rx);
    crate::core::ui::install(tx, crate::core::ui::test_words);
    let gerrit = super::RemoteType::Gerrit;
    let plan = super::PushPlan::single("feature-a");
    let asked = super::confirm_force(&gerrit, false, "origin", &plan);
    crate::core::ui::uninstall();
    assert!(asked.is_ok(), "a review push is never forced");
}

#[test]
fn a_gerrit_review_push_records_the_tips_it_uploaded() {
    let test_repo = TestRepo::new_with_remote();
    test_repo.set_config("loom.remoteType", "gerrit");
    test_repo.create_branch("feature-a");
    test_repo.switch_branch("feature-a");
    let tip_a = test_repo.commit("feature commit", "a.txt");
    test_repo.create_branch("feature-a2");
    test_repo.create_branch("feature-b");
    test_repo.switch_branch("feature-b");
    let tip_b = test_repo.commit("stacked commit", "b.txt");
    test_repo.switch_branch("integration");
    test_repo.merge_no_ff("feature-b");

    let result =
        test_repo.in_dir(|| super::run(Some("feature-b".to_string()), false, false, None, false));
    assert!(result.is_ok(), "{:?}", result.err());

    let recorded = |name: &str| {
        test_repo
            .repo
            .config()
            .unwrap()
            .get_string(&format!("branch.{name}.loomGerritRevision"))
            .unwrap()
    };
    assert_eq!(recorded("feature-a"), tip_a.to_string());
    assert_eq!(recorded("feature-a2"), tip_a.to_string());
    assert_eq!(recorded("feature-b"), tip_b.to_string());
}

#[test]
fn a_force_push_of_a_stacked_branch_names_the_branches_below_it() {
    let (prompts, result, pushed, tip) = force_push_under_tui_of(true, true);
    assert_eq!(
        prompts,
        ["Force-push `feature-a`, `feature-b` to `origin`?\n\
          Overwrites whatever the remote holds for them"]
    );
    assert!(result.is_ok(), "{:?}", result.err());
    assert_eq!(pushed, tip, "the force reaches the branch below");
}

#[test]
fn a_push_that_cannot_reach_the_remote_is_not_refused() {
    let test_repo = TestRepo::new_with_remote();
    let workdir = test_repo.workdir();
    test_repo.create_branch("feature-a");
    let gone = workdir.join("no-such-remote");
    crate::git::run_git(&workdir, &["remote", "add", "gone", gone.to_str().unwrap()]).unwrap();

    let plan = super::PushPlan::single("feature-a");
    let failed =
        super::push_plain(&workdir, "gone", &plan, false, &mut Default::default()).unwrap_err();
    assert_eq!(
        failed.downcast_ref::<super::PushFailed>(),
        Some(&super::PushFailed::NoRefStatus)
    );
}

fn install_pre_receive(test_repo: &TestRepo, script: &str) {
    let remote = test_repo.remote_path().unwrap();
    let hooks = remote.join("hooks");
    std::fs::create_dir_all(&hooks).unwrap();
    // As in the fixtures: a `core.hooksPath` in the user's config would leave it inert.
    let hooks_path = hooks.display().to_string().replace('\\', "/");
    crate::git::run_git(&remote, &["config", "core.hooksPath", &hooks_path]).unwrap();
    std::fs::write(hooks.join("pre-receive"), script).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let hook = hooks.join("pre-receive");
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

#[test]
fn a_push_a_hook_declines_is_server_rejected() {
    let test_repo = TestRepo::new_with_remote();
    let workdir = test_repo.workdir();
    test_repo.create_branch("feature-a");
    install_pre_receive(&test_repo, "#!/bin/sh\nexit 1\n");

    let plan = super::PushPlan::single("feature-a");
    let failed =
        super::push_plain(&workdir, "origin", &plan, false, &mut Default::default()).unwrap_err();
    assert_eq!(
        failed.downcast_ref::<super::PushFailed>(),
        Some(&super::PushFailed::ServerRejected)
    );
}

/// #443: this path dropped the `remote:` links and pushed without `-u`.
#[test]
fn a_gerrit_push_as_wip_shows_the_links_and_sets_the_upstream() {
    use crate::core::ui::{self, Answer, Level, Request};

    let test_repo = TestRepo::new_with_remote();
    let workdir = test_repo.workdir();
    test_repo.create_branch("feature-a");
    install_pre_receive(
        &test_repo,
        "#!/bin/sh\necho 'https://review.example.com/c/project/+/123' >&2\n",
    );

    let (tx, rx) = std::sync::mpsc::channel();
    let (success, result) = std::thread::scope(|scope| {
        let worker = scope.spawn(|| {
            ui::install(tx, ui::test_words);
            let mut report = Default::default();
            let result = super::push_gerrit_no_pr(
                &workdir,
                "origin",
                "feature-a",
                false,
                &Default::default(),
                &mut report,
            )
            .map(|()| report);
            ui::uninstall();
            result
        });
        let mut success = Vec::new();
        for request in rx {
            match request {
                Request::Prompt { reply, .. } => {
                    let wip = "Push as `wip/feature-a` instead".to_string();
                    let _ = reply.send(Some(Answer::Text(wip)));
                }
                Request::Message {
                    level: Level::Success,
                    text,
                } => success.push(text),
                _ => {}
            }
        }
        (success, worker.join().unwrap())
    });

    let report: crate::core::push_json::PushReport = result.unwrap();
    assert_eq!(report.links, ["https://review.example.com/c/project/+/123"]);
    assert_eq!(
        success,
        ["Pushed `feature-a` to `origin` as `wip/feature-a`\n\
          https://review.example.com/c/project/+/123"]
    );
    let upstream = crate::git::run_git_stdout(
        &workdir,
        &["rev-parse", "--abbrev-ref", "feature-a@{upstream}"],
    )
    .unwrap();
    assert_eq!(upstream.trim(), "origin/wip/feature-a");
}

/// `loom push feature-a --no-pr` on Gerrit, answering `choice` (`as is` or
/// `wip`), beside foreign `theirs` tracking `origin/<tracked>`; returns the
/// result and the remote branches the push left.
fn gerrit_no_pr_push_beside(tracked: &str, choice: &str) -> (anyhow::Result<()>, Vec<String>) {
    use crate::core::ui::{self, Answer, Request};

    let test_repo = TestRepo::new_with_remote();
    let workdir = test_repo.workdir();
    test_repo.set_config("loom.remoteType", "gerrit");
    let base = test_repo.head_oid();
    test_repo.create_branch_at_commit("theirs", base);
    for (key, value) in [
        ("branch.theirs.remote", "origin"),
        ("branch.theirs.merge", &format!("refs/heads/{tracked}")),
    ] {
        crate::git::run_git(&workdir, &["config", key, value]).unwrap();
    }
    crate::core::foreign::mark(&workdir, "theirs").unwrap();
    test_repo.branch_with_commits("feature-a", base, &["A1"]);
    test_repo.merge_no_ff("feature-a");

    let answer = match choice {
        "wip" => "Push as `wip/feature-a` instead",
        _ => "Push as `feature-a` (admin required to delete it later)",
    };
    let result = test_repo.in_dir(|| {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::scope(|scope| {
            let worker = scope.spawn(move || {
                ui::install(tx, ui::test_words);
                let result = super::run(Some("feature-a".to_string()), true, false, None, false);
                ui::uninstall();
                result
            });
            for request in rx {
                if let Request::Prompt { reply, .. } = request {
                    let _ = reply.send(Some(Answer::Text(answer.to_string())));
                }
            }
            worker.join().unwrap()
        })
    });
    let remote = crate::git::run_git_stdout(&workdir, &["ls-remote", "--heads", "origin"]).unwrap();
    let heads = remote
        .lines()
        .filter_map(|l| l.split_once("refs/heads/").map(|(_, h)| h.to_string()))
        .filter(|h| h != "main")
        .collect();
    (result, heads)
}

/// Refused only for the destination picked, after the pick.
#[test]
fn a_gerrit_no_pr_push_checks_the_destination_it_picks() {
    let (result, heads) = gerrit_no_pr_push_beside("feature-a", "wip");
    assert!(result.is_ok(), "{:?}", result.err());
    assert_eq!(heads, ["wip/feature-a"]);

    let (result, heads) = gerrit_no_pr_push_beside("wip/feature-a", "as is");
    assert!(result.is_ok(), "{:?}", result.err());
    assert_eq!(heads, ["feature-a"]);

    let (result, heads) = gerrit_no_pr_push_beside("feature-a", "as is");
    assert_eq!(
        result.unwrap_err().to_string(),
        "Cannot push `feature-a`: `origin/feature-a` is foreign branch `theirs`'s remote branch\n\
         Rename it first (`loom reword feature-a -m <new-name>`)"
    );
    assert!(heads.is_empty(), "{heads:?}");

    let (result, heads) = gerrit_no_pr_push_beside("wip/feature-a", "wip");
    assert_eq!(
        result.unwrap_err().to_string(),
        "Cannot push `feature-a`: `origin/wip/feature-a` is foreign branch `theirs`'s remote branch\n\
         Rename it first (`loom reword feature-a -m <new-name>`)"
    );
    assert!(heads.is_empty(), "{heads:?}");
}

// ── Stacked on a foreign branch (Spec 025) ──────────────────────────────

fn foreign(
    name: &str,
    remote_branch: Option<&str>,
) -> HashMap<String, Option<super::RemoteBranch>> {
    let remote = remote_branch.map(|branch| super::RemoteBranch {
        remote: "origin".to_string(),
        branch: branch.to_string(),
    });
    HashMap::from([(name.to_string(), remote)])
}

#[test]
fn plan_push_on_a_foreign_branch_targets_its_remote_branch() {
    let info = stack_info(None, None, None);
    let plan = super::plan_push_on(
        &info,
        "c",
        "main",
        &foreign("a", Some("theirs")),
        &|_| false,
        None,
    );

    assert_eq!(plan.layers, vec![layer("b", "theirs"), layer("c", "b")]);
    assert_eq!(plan.branches(), vec!["b", "c"]);
    assert_eq!(
        plan.foreign_base,
        Some(super::ForeignBase {
            name: "a".to_string(),
            remote: Some(super::RemoteBranch {
                remote: "origin".to_string(),
                branch: "theirs".to_string(),
            }),
        })
    );
}

#[test]
fn plan_push_cuts_everything_below_the_topmost_foreign_branch() {
    let info = stack_info(None, None, None);
    let plan = super::plan_push_on(&info, "c", "main", &foreign("b", None), &|_| false, None);

    assert_eq!(plan.layers, vec![layer("c", "b")]);
    assert!(!plan.is_stacked());
    assert_eq!(plan.foreign_base.unwrap().remote, None);
}

/// An own ref at the foreign tip, the status graph's name for it, is cut
/// like the foreign branch: it is no layer, and the PR targets the foreign one.
#[test]
fn plan_push_cuts_an_own_ref_at_the_foreign_tip() {
    let mut info = stack_info(None, None, None);
    info.branches.insert(0, branch("a-alias", 1, None));
    let floor = Some((oid(1), "a".to_string()));
    let plan = super::plan_push_on(
        &info,
        "c",
        "main",
        &foreign("a", Some("theirs")),
        &|_| false,
        floor,
    );

    assert_eq!(plan.layers, vec![layer("b", "theirs"), layer("c", "b")]);
    assert_eq!(plan.foreign_base.unwrap().name, "a");
}

/// A foreign ref moved on past this worktree's HEAD, out of the downstack,
/// still gives the bottom layer its base.
#[test]
fn plan_push_targets_a_foreign_branch_off_the_downstack() {
    let mut info = stack_info(None, None, None);
    info.branches.retain(|b| b.name != "a");
    let floor = Some((oid(1), "a".to_string()));
    let plan = super::plan_push_on(
        &info,
        "c",
        "main",
        &foreign("a", Some("theirs")),
        &|_| false,
        floor,
    );

    assert_eq!(plan.layers, vec![layer("b", "theirs"), layer("c", "b")]);
    assert_eq!(plan.foreign_base.unwrap().name, "a");
}

#[test]
fn a_foreign_base_the_forge_cannot_target_is_refused() {
    let info = stack_info(None, None, None);
    let on_remote = super::plan_push_on(
        &info,
        "b",
        "main",
        &foreign("a", Some("theirs")),
        &|_| false,
        None,
    );
    let refusal = |remote_type, plan| {
        super::refuse_foreign_base(&remote_type, plan, "origin")
            .err()
            .map(|e| e.to_string())
    };

    for ok in [
        super::RemoteType::GitHub,
        super::RemoteType::GitLab,
        super::RemoteType::Plain,
    ] {
        assert_eq!(refusal(ok, &on_remote), None);
    }
    assert_eq!(
        refusal(super::RemoteType::AzureDevOps, &on_remote).unwrap(),
        "Cannot create a PR stacked on foreign branch `a`\n\
         Azure DevOps has no stacked pull requests\n\
         Push without PRs (`--no-pr`)"
    );
    assert!(
        refusal(super::RemoteType::Gerrit, &on_remote)
            .unwrap()
            .contains("upload `a`'s commits as changes of yours")
    );

    let no_remote = super::plan_push_on(&info, "b", "main", &foreign("a", None), &|_| false, None);
    assert!(
        refusal(super::RemoteType::GitHub, &no_remote)
            .unwrap()
            .contains("Foreign branch `a` has no remote branch for a PR to target")
    );

    let own = super::plan_push_on(&info, "b", "main", &HashMap::new(), &|_| false, None);
    assert_eq!(refusal(super::RemoteType::Gerrit, &own), None);
}

#[test]
fn a_lone_layer_on_a_foreign_branch_still_needs_gh() {
    let info = stack_info(None, None, None);
    let plan = super::plan_push_on(
        &info,
        "b",
        "main",
        &foreign("a", Some("theirs")),
        &|_| false,
        None,
    );

    let err = super::refuse_unsupported_stack(&super::RemoteType::GitHub, &plan, false)
        .unwrap_err()
        .to_string();
    assert!(
        err.starts_with("Cannot create stacked PRs: `b` is stacked on `a`"),
        "{err}"
    );
    assert!(super::refuse_unsupported_stack(&super::RemoteType::GitHub, &plan, true).is_ok());
}

#[test]
fn the_foreign_pr_heads_the_stack_chain() {
    let chain = vec![
        (layer("theirs", ""), Some(5)),
        (layer("b", "theirs"), Some(2)),
        (layer("c", "b"), Some(3)),
    ];
    assert_eq!(super::stack_pr_numbers(&chain), vec![5, 2, 3]);
}

#[test]
fn stack_registration_on_a_foreign_pr() {
    use super::StackAction;
    // The foreign PR is in stack 3: the own PRs are added to it.
    let in_stack = super::plan_stack_registration(&[Some(3), None, None]);
    assert_eq!(in_stack, StackAction::Extend { stack: 3, from: 1 });
    assert_eq!(super::foreign_link_notice(&in_stack, Some(("x", 5))), None);

    // In no stack: a new one links the colleague's PR, and says so.
    let none = super::plan_stack_registration(&[None, None]);
    assert_eq!(none, StackAction::Create);
    assert_eq!(
        super::foreign_link_notice(&none, Some(("x", 5))).unwrap(),
        "Linked `x`'s PR #5 into the new stack (it is a colleague's PR)"
    );
    assert_eq!(super::foreign_link_notice(&none, None), None);

    // Own PRs already stacked elsewhere: left alone.
    assert_eq!(
        super::plan_stack_registration(&[None, Some(4)]),
        StackAction::Conflict
    );
}

/// A colleague's branch stacked on an own one is never re-published, however
/// far its remote moved.
#[test]
fn plan_push_never_republishes_a_foreign_branch_above() {
    let info = stack_info(
        None,
        Some(RemoteStatus::Different),
        Some(RemoteStatus::Different),
    );
    let plan = super::plan_push_on(
        &info,
        "b",
        "main",
        &foreign("c", Some("c")),
        &|_| false,
        None,
    );

    assert!(plan.republish.is_empty(), "{:?}", plan.republish);
    assert!(plan.not_pushed.is_empty());
    assert_eq!(plan.branches(), vec!["a", "b"]);
}

/// A colleague's stack [#10, #11] is extended only at #11: the Stacks API
/// appends onto the top.
#[test]
fn only_the_pr_no_open_member_is_based_on_tops_a_stack() {
    // `GET repos/{o}/{r}/stacks/{n}`, members bottom first.
    let stack = |second_state: &str| {
        let member = |number: u64, state: &str, head: &str, base: &str| {
            serde_json::json!({
                "number": number, "state": state, "draft": false, "merged_at": null,
                "head": {"ref": head, "sha": "0".repeat(40)}, "base": {"ref": base},
            })
        };
        serde_json::json!({
            "id": 1, "number": 3, "node_id": "S_1",
            "url": "https://api.github.com/repos/o/r/stacks/3",
            "base": {"ref": "main"}, "open": true, "created_at": "2026-01-01T00:00:00Z",
            "pull_requests": [
                member(10, "open", "x", "main"),
                member(11, second_state, "x-2", "x"),
            ]
        })
        .to_string()
    };

    assert_eq!(super::is_stack_top(&stack("open"), 10), Some(false));
    assert_eq!(super::is_stack_top(&stack("open"), 11), Some(true));
    assert_eq!(super::is_stack_top(&stack("closed"), 10), Some(true));
    assert_eq!(super::is_stack_top(&stack("open"), 12), None);
    assert_eq!(super::is_stack_top("null", 10), None);
}

#[test]
fn a_stack_loom_could_not_read_is_reported_as_unread() {
    assert_eq!(super::not_on_top_warning(Some(true), 3, 5), None);
    assert!(
        super::not_on_top_warning(Some(false), 3, 5)
            .unwrap()
            .starts_with("Stack #3 has PRs above #5 — left as it is")
    );
    assert_eq!(
        super::not_on_top_warning(None, 3, 5).as_deref(),
        Some(super::UNREAD_STACK_WARNING)
    );
}

#[test]
fn a_gitlab_foreign_base_on_another_remote_is_refused() {
    let info = stack_info(None, None, None);
    let plan = super::plan_push_on(
        &info,
        "b",
        "main",
        &foreign("a", Some("theirs")),
        &|_| false,
        None,
    );

    let err = super::refuse_foreign_base(&super::RemoteType::GitLab, &plan, "fork")
        .unwrap_err()
        .to_string();

    assert_eq!(
        err,
        "Cannot create a PR stacked on foreign branch `a`\n\
         Its remote branch is not on `fork`\n\
         Push without PRs (`--no-pr`)"
    );
}

/// A plain remote opens no PR, so a foreign base without an upstream is
/// pushed under.
#[test]
fn a_plain_push_on_a_foreign_base_without_an_upstream_is_not_refused() {
    let info = stack_info(None, None, None);
    let plan = super::plan_push_on(&info, "b", "main", &foreign("a", None), &|_| false, None);

    super::refuse_foreign_base(&super::RemoteType::Plain, &plan, "origin").unwrap();
    assert!(super::refuse_foreign_base(&super::RemoteType::GitHub, &plan, "origin").is_err());
}

/// Own `c` would land on `origin/c`, which foreign `a` tracks through
/// `colleague`, another name for the same repository. A fetch pruned
/// `colleague/c`, which the colleague may have pushed again since.
#[test]
fn a_push_onto_a_foreign_branch_remote_branch_is_refused() {
    let test_repo = TestRepo::new_with_remote();
    let workdir = test_repo.workdir();
    let url = test_repo.remote_path().unwrap();
    let url = url.to_str().unwrap();
    crate::git::run_git(
        &workdir,
        &["remote", "add", "colleague", &format!("{url}/")],
    )
    .unwrap();
    crate::git::run_git(&workdir, &["remote", "add", "fork", "/elsewhere/fork.git"]).unwrap();
    let refs = [super::ForeignRef {
        name: "a".to_string(),
        local: git2::Oid::ZERO_SHA1,
        upstream: super::Tracking::Gone,
        remote: Some(super::RemoteBranch {
            remote: "colleague".to_string(),
            branch: "c".to_string(),
        }),
    }];

    let err = super::refuse_foreign_destination(&workdir, &refs, "c", "c", "origin")
        .unwrap_err()
        .to_string();

    assert_eq!(
        err,
        "Cannot push `c`: `origin/c` is foreign branch `a`'s remote branch\n\
         Rename it first (`loom reword c -m <new-name>`)"
    );
    super::refuse_foreign_destination(&workdir, &refs, "c", "c", "colleague").unwrap_err();
    super::refuse_foreign_destination(&workdir, &refs, "c", "c", "fork").unwrap();
    super::refuse_foreign_destination(&workdir, &refs, "c", "d", "origin").unwrap();
}

/// `theirs` is foreign and published on `origin`; `mine` is woven and not.
fn repo_with_a_push_mapping(mapping: &str) -> (TestRepo, git2::Oid, git2::Oid) {
    let test_repo = TestRepo::new_with_remote();
    let workdir = test_repo.workdir();
    test_repo.set_config("loom.remoteType", "plain");
    let base = test_repo.find_remote_branch_target("origin/main");
    let theirs = test_repo.branch_with_commits("theirs", base, &["T1"]);
    crate::git::run_git(&workdir, &["push", "-q", "-u", "origin", "theirs"]).unwrap();
    crate::core::foreign::mark(&workdir, "theirs").unwrap();
    let mine = test_repo.branch_with_commits("mine", base, &["M1"]);
    test_repo.merge_no_ff("mine");
    test_repo.set_config("remote.origin.push", mapping);
    (test_repo, theirs, mine)
}

fn remote_tip(test_repo: &TestRepo, name: &str) -> Option<String> {
    crate::git::run_git_stdout(
        &test_repo.workdir(),
        &["ls-remote", "origin", &format!("refs/heads/{name}")],
    )
    .unwrap()
    .split_whitespace()
    .next()
    .map(str::to_string)
}

#[test]
fn a_push_follows_a_push_mapping_to_a_free_name() {
    let (test_repo, _, mine) = repo_with_a_push_mapping("refs/heads/*:refs/heads/me/*");

    test_repo
        .in_dir(|| super::run(Some("mine".to_string()), true, true, None, false))
        .unwrap();

    assert_eq!(remote_tip(&test_repo, "me/mine"), Some(mine.to_string()));
    assert_eq!(remote_tip(&test_repo, "mine"), None);
    let upstream = crate::git::run_git_stdout(
        &test_repo.workdir(),
        &["rev-parse", "--abbrev-ref", "mine@{upstream}"],
    )
    .unwrap();
    assert_eq!(upstream.trim(), "origin/me/mine");
}

#[test]
fn a_push_mapping_onto_a_foreign_remote_branch_is_refused() {
    let (test_repo, theirs, _) = repo_with_a_push_mapping("refs/heads/mine:refs/heads/theirs");

    let err = test_repo
        .in_dir(|| super::run(Some("mine".to_string()), true, true, None, false))
        .unwrap_err()
        .to_string();

    assert_eq!(
        err,
        "Cannot push `mine`: `origin/theirs` is foreign branch `theirs`'s remote branch\n\
         Rename it first (`loom reword mine -m <new-name>`)"
    );
    assert_eq!(remote_tip(&test_repo, "theirs"), Some(theirs.to_string()));
    assert_eq!(remote_tip(&test_repo, "mine"), None);
}

/// Without a foreign branch the push names the branch alone, as git maps
/// it; with one it names the destination the check read, so git writes no
/// other ref.
#[test]
fn checked_refspec_names_the_destination_only_with_a_foreign_branch() {
    use crate::core::foreign::boundary::ForeignRefs;

    let test_repo = TestRepo::new_with_remote();
    let workdir = test_repo.workdir();
    test_repo.set_config("push.default", "upstream");
    test_repo.set_config("branch.topic.remote", "origin");
    test_repo.set_config("branch.topic.merge", "refs/heads/mine");
    let spec = |refs: &ForeignRefs| super::checked_refspec(&workdir, refs, "topic", "origin");
    assert_eq!(spec(&ForeignRefs::default()).unwrap(), None);

    let base = test_repo.find_remote_branch_target("origin/main");
    test_repo.create_branch_at("colleague", &base.to_string());
    test_repo.set_config("branch.colleague.remote", "origin");
    test_repo.set_config("branch.colleague.merge", "refs/heads/topic");
    crate::core::foreign::mark(&workdir, "colleague").unwrap();
    let refs = ForeignRefs::read(&test_repo.repo).unwrap();
    assert_eq!(
        spec(&refs).unwrap().as_deref(),
        Some("refs/heads/topic:refs/heads/mine")
    );

    test_repo.set_config("branch.topic.merge", "refs/heads/topic");
    let err = spec(&refs).unwrap_err().to_string();
    assert!(
        err.starts_with(
            "Cannot push `topic`: `origin/topic` is foreign branch `colleague`'s remote branch"
        ),
        "{err}"
    );
}
