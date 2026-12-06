use crate::core::test_helpers::TestRepo;

// ── detect_remote_type tests ─────────────────────────────────────────────

#[test]
fn detect_remote_type_plain_by_default() {
    let test_repo = TestRepo::new_with_remote();
    test_repo.commit("C1", "c1.txt");

    let result = super::detect_remote_type(&test_repo.repo, "origin");
    assert_eq!(result, super::RemoteType::Plain);
}

#[test]
fn detect_remote_type_gerrit_by_config() {
    let test_repo = TestRepo::new_with_remote();
    test_repo.commit("C1", "c1.txt");

    test_repo.set_config("loom.remoteType", "gerrit");

    let result = super::detect_remote_type(&test_repo.repo, "origin");
    assert_eq!(result, super::RemoteType::Gerrit);
}

#[test]
fn detect_remote_type_github_by_config() {
    let test_repo = TestRepo::new_with_remote();
    test_repo.commit("C1", "c1.txt");

    test_repo.set_config("loom.remoteType", "github");

    let result = super::detect_remote_type(&test_repo.repo, "origin");
    assert_eq!(result, super::RemoteType::GitHub);
}

#[test]
fn detect_remote_type_config_overrides_url() {
    let test_repo = TestRepo::new_with_remote();
    test_repo.commit("C1", "c1.txt");

    // Even though remote URL is a local path (not github.com),
    // explicit config should take priority
    test_repo.set_config("loom.remoteType", "gerrit");

    let result = super::detect_remote_type(&test_repo.repo, "origin");
    assert_eq!(result, super::RemoteType::Gerrit);
}

#[test]
fn detect_remote_type_gerrit_by_hook() {
    let test_repo = TestRepo::new_with_remote();
    let workdir = test_repo.workdir();
    test_repo.commit("C1", "c1.txt");

    // Create a fake commit-msg hook containing "gerrit"
    let hooks_dir = workdir.join(".git").join("hooks");
    std::fs::create_dir_all(&hooks_dir).unwrap();
    std::fs::write(
        hooks_dir.join("commit-msg"),
        "#!/bin/sh\n# Gerrit Change-Id hook\n",
    )
    .unwrap();

    let result = super::detect_remote_type(&test_repo.repo, "origin");
    assert_eq!(result, super::RemoteType::Gerrit);
}

#[test]
fn detect_remote_type_gerrit_by_ssh_port() {
    let test_repo = TestRepo::new_with_remote();
    for (url, gerrit) in [
        ("ssh://jane@review.example.com:29418/proj", true),
        ("ssh://review.example.com:29418/proj", true),
        ("ssh://git@example.com:22/proj", false),
        ("git@example.com:29418/proj", false),
    ] {
        test_repo.repo.remote_set_url("origin", url).unwrap();
        let detected = super::detect_remote_type(&test_repo.repo, "origin");
        assert_eq!(
            matches!(detected, super::RemoteType::Gerrit),
            gerrit,
            "{}",
            url
        );
    }
}

#[test]
fn detect_remote_type_plain_by_config() {
    let test_repo = TestRepo::new_with_remote();
    test_repo.commit("C1", "c1.txt");

    // A saved "plain" answer (from the remote type menu) must be honored
    // without warning about an unknown value
    test_repo.set_config("loom.remoteType", "plain");

    let result = super::detect_remote_type(&test_repo.repo, "origin");
    assert_eq!(result, super::RemoteType::Plain);
}

#[test]
fn remote_types_round_trip_through_their_config_value() {
    for (remote_type, value, _) in super::REMOTE_TYPES {
        assert_eq!(super::RemoteType::parse(value), Some(remote_type));
        assert_eq!(remote_type.config_value(), value);
    }
}

/// `config_value` expects a row for every type; the match stops compiling
/// when a type is added, until it is listed here.
#[test]
fn every_remote_type_has_a_row() {
    use super::RemoteType::*;
    for remote_type in [Plain, GitHub, GitLab, AzureDevOps, Gerrit] {
        match remote_type {
            Plain | GitHub | GitLab | AzureDevOps | Gerrit => {}
        }
        assert!(
            super::REMOTE_TYPES
                .iter()
                .any(|(listed, ..)| *listed == remote_type),
            "{remote_type:?}"
        );
    }
}

// ── resolve_remote_type tests ────────────────────────────────────────────

fn remote_type_config(test_repo: &TestRepo) -> Option<String> {
    crate::git::run_git_stdout(
        &test_repo.workdir(),
        &["config", "--get", "loom.remoteType"],
    )
    .ok()
    .map(|v| v.trim().to_string())
}

/// Resolve the remote type under the TUI, answering a menu with `pick`;
/// returns the prompts shown, with their items, and the result.
fn resolve_remote_type_under_tui(
    test_repo: &TestRepo,
    pick: &str,
) -> (
    Vec<(String, Vec<String>)>,
    anyhow::Result<super::RemoteType>,
) {
    use crate::core::ui::{self, Answer, PromptKind, Request};

    let workdir = test_repo.workdir();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::scope(|scope| {
        let worker = scope.spawn(|| {
            ui::install(tx, ui::test_words);
            let repo = git2::Repository::open(&workdir).unwrap();
            let result = super::resolve_remote_type(&repo, &workdir, "origin");
            ui::uninstall();
            result
        });
        let mut prompts = Vec::new();
        for request in rx {
            if let Request::Prompt {
                kind,
                prompt,
                reply,
                ..
            } = request
            {
                let items = match kind {
                    PromptKind::Select { items, .. } => items,
                    _ => vec![],
                };
                prompts.push((prompt, items));
                let _ = reply.send(Some(Answer::Text(pick.to_string())));
            }
        }
        (prompts, worker.join().unwrap())
    })
}

#[test]
fn resolve_remote_type_saves_a_detected_type() {
    let test_repo = TestRepo::new_with_remote();
    test_repo
        .repo
        .remote_set_url("origin", "https://github.com/owner/repo.git")
        .unwrap();

    let (prompts, result) = resolve_remote_type_under_tui(&test_repo, "Plain Git");
    assert!(prompts.is_empty(), "{:?}", prompts);
    assert_eq!(result.unwrap(), super::RemoteType::GitHub);
    assert_eq!(remote_type_config(&test_repo).as_deref(), Some("github"));
}

#[test]
fn resolve_remote_type_keeps_the_configured_type() {
    let test_repo = TestRepo::new_with_remote();
    test_repo
        .repo
        .remote_set_url("origin", "https://github.com/owner/repo.git")
        .unwrap();
    test_repo.set_config("loom.remoteType", "plain");

    let (prompts, result) = resolve_remote_type_under_tui(&test_repo, "GitHub");
    assert!(prompts.is_empty(), "{:?}", prompts);
    assert_eq!(result.unwrap(), super::RemoteType::Plain);
    assert_eq!(remote_type_config(&test_repo).as_deref(), Some("plain"));
}

#[test]
fn resolve_remote_type_asks_with_every_type_and_saves_the_pick() {
    let test_repo = TestRepo::new_with_remote();

    let (prompts, result) = resolve_remote_type_under_tui(&test_repo, "Gerrit");
    assert_eq!(
        prompts,
        [(
            "Which kind of remote is `origin`? (saved as `loom.remoteType`)".to_string(),
            ["GitHub", "GitLab", "Azure DevOps", "Gerrit", "Plain Git"]
                .map(String::from)
                .to_vec()
        )]
    );
    assert_eq!(result.unwrap(), super::RemoteType::Gerrit);
    assert_eq!(remote_type_config(&test_repo).as_deref(), Some("gerrit"));
}

#[test]
fn resolve_remote_type_saves_nothing_when_the_menu_is_cancelled() {
    use crate::core::ui::{self, Request};

    let test_repo = TestRepo::new_with_remote();
    let workdir = test_repo.workdir();
    let (tx, rx) = std::sync::mpsc::channel();
    let result = std::thread::scope(|scope| {
        let worker = scope.spawn(|| {
            ui::install(tx, ui::test_words);
            let repo = git2::Repository::open(&workdir).unwrap();
            let result = super::resolve_remote_type(&repo, &workdir, "origin");
            ui::uninstall();
            result
        });
        for request in rx {
            if let Request::Prompt { reply, .. } = request {
                let _ = reply.send(None);
            }
        }
        worker.join().unwrap()
    });
    assert!(result.is_err());
    assert_eq!(remote_type_config(&test_repo), None);
}

// ── resolve_push_remote tests ────────────────────────────────────────────

#[test]
fn resolve_push_remote_github_fork_uses_origin() {
    let test_repo = TestRepo::new_with_remote();

    test_repo
        .repo
        .remote_set_url("origin", "https://github.com/user/fork.git")
        .unwrap();
    let remote_path = test_repo.remote_path().unwrap();
    test_repo
        .repo
        .remote("upstream", remote_path.to_str().unwrap())
        .unwrap();

    let result =
        super::resolve_push_remote(&test_repo.repo, "upstream", &super::RemoteType::GitHub);
    assert_eq!(result, "origin");
}

#[test]
fn resolve_push_remote_github_origin_stays_origin() {
    let test_repo = TestRepo::new_with_remote();

    let result = super::resolve_push_remote(&test_repo.repo, "origin", &super::RemoteType::GitHub);
    assert_eq!(result, "origin");
}

#[test]
fn resolve_push_remote_plain_upstream_stays_upstream() {
    let test_repo = TestRepo::new_with_remote();

    let remote_path = test_repo.remote_path().unwrap();
    test_repo
        .repo
        .remote("upstream", remote_path.to_str().unwrap())
        .unwrap();

    let result = super::resolve_push_remote(&test_repo.repo, "upstream", &super::RemoteType::Plain);
    assert_eq!(result, "upstream");
}

/// A local upstream's `.` was taken for a remote and handed to `git push`
/// (#442).
#[test]
fn a_local_upstream_without_a_push_remote_is_refused() {
    let test_repo = TestRepo::new_with_remote();
    let err = super::integration_remote(&test_repo.repo, ".").unwrap_err();
    assert!(err.to_string().contains("loom.pushRemote"), "{err}");
}

#[test]
fn a_push_remote_naming_no_remote_is_named_in_the_refusal() {
    let test_repo = TestRepo::new_with_remote();
    test_repo.set_config("loom.pushRemote", "missing");
    let err = super::integration_remote(&test_repo.repo, ".").unwrap_err();
    assert!(
        err.to_string().contains("`missing`, which names no remote"),
        "{err}"
    );
}

#[test]
fn the_push_remote_stands_for_a_local_upstream() {
    let test_repo = TestRepo::new_with_remote();
    test_repo.set_config("loom.pushRemote", "origin");

    assert_eq!(
        super::integration_remote(&test_repo.repo, ".").unwrap(),
        "origin"
    );
    assert_eq!(
        super::fork_push_remote(&test_repo.repo, ".").as_deref(),
        Some("origin")
    );
    assert_eq!(super::fork_push_remote(&test_repo.repo, "origin"), None);
}

/// libgit2 does not resolve a `hasconfig:` include; `git config` does.
#[test]
fn a_push_remote_from_a_hasconfig_include_is_read() {
    let test_repo = TestRepo::new_with_remote();
    std::fs::write(
        test_repo.repo.path().join("loom-extra.cfg"),
        "[loom]\n\tpushRemote = origin\n",
    )
    .unwrap();
    test_repo.set_config("includeIf.hasconfig:remote.*.url:**.path", "loom-extra.cfg");

    assert_eq!(
        super::integration_remote(&test_repo.repo, ".").unwrap(),
        "origin"
    );
}

/// The dashed spellings predate the camelCase ones and stay readable.
#[test]
fn the_dashed_spellings_are_still_read() {
    let test_repo = TestRepo::new_with_remote();
    test_repo.set_config("loom.remote-type", "gerrit");
    test_repo.set_config("loom.push-remote", "missing");

    assert!(matches!(
        super::detect_remote_type(&test_repo.repo, "origin"),
        super::RemoteType::Gerrit
    ));
    let err = super::integration_remote(&test_repo.repo, ".").unwrap_err();
    assert!(
        err.to_string().contains("`missing`, which names no remote"),
        "{err}"
    );
}

#[test]
fn the_camel_case_spellings_win_over_the_dashed_ones() {
    let test_repo = TestRepo::new_with_remote();
    test_repo.set_config("loom.remote-type", "gerrit");
    test_repo.set_config("loom.remoteType", "github");
    test_repo.set_config("loom.push-remote", "missing");
    test_repo.set_config("loom.pushRemote", "origin");

    assert_eq!(
        super::detect_remote_type(&test_repo.repo, "origin"),
        super::RemoteType::GitHub
    );
    assert_eq!(
        super::integration_remote(&test_repo.repo, ".").unwrap(),
        "origin"
    );
}

#[test]
fn detect_remote_type_azure_by_config() {
    let test_repo = TestRepo::new_with_remote();
    test_repo.commit("C1", "c1.txt");

    test_repo.set_config("loom.remoteType", "azure");

    let result = super::detect_remote_type(&test_repo.repo, "origin");
    assert_eq!(result, super::RemoteType::AzureDevOps);
}

#[test]
fn detect_remote_type_gerrit_in_worktree() {
    let test_repo = TestRepo::new_with_remote();
    let workdir = test_repo.workdir();
    test_repo.commit("C1", "c1.txt");

    // Install a Gerrit hook in the main repo's hooks dir
    let hooks_dir = workdir.join(".git").join("hooks");
    std::fs::create_dir_all(&hooks_dir).unwrap();
    std::fs::write(
        hooks_dir.join("commit-msg"),
        "#!/bin/sh\n# Gerrit Change-Id hook\n",
    )
    .unwrap();

    // Create a worktree — .git is a file there, not a directory
    let wt_path = workdir.parent().unwrap().join("worktree-test");
    std::process::Command::new("git")
        .current_dir(&workdir)
        .args(["worktree", "add", wt_path.to_str().unwrap(), "HEAD"])
        .output()
        .unwrap();

    let wt_repo = git2::Repository::open(&wt_path).unwrap();

    // .git should be a file in the worktree, not a directory
    assert!(
        !wt_path.join(".git").is_dir(),
        ".git in worktree should not be a directory"
    );

    // detect_remote_type should still find the Gerrit hook via repo.path()
    let result = super::detect_remote_type(&wt_repo, "origin");
    assert_eq!(
        result,
        super::RemoteType::Gerrit,
        "Should detect Gerrit via hook even in a worktree"
    );
}

#[test]
fn detect_remote_type_gitlab_by_config() {
    let test_repo = TestRepo::new_with_remote();
    test_repo.commit("C1", "c1.txt");

    test_repo.set_config("loom.remoteType", "gitlab");

    let result = super::detect_remote_type(&test_repo.repo, "origin");
    assert_eq!(result, super::RemoteType::GitLab);
}

#[test]
fn detect_remote_type_gitlab_by_url() {
    let test_repo = TestRepo::new_with_remote();
    test_repo.commit("C1", "c1.txt");

    test_repo
        .repo
        .remote_set_url("origin", "git@gitlab.com:group/repo.git")
        .unwrap();

    let result = super::detect_remote_type(&test_repo.repo, "origin");
    assert_eq!(result, super::RemoteType::GitLab);
}

#[test]
fn detect_remote_type_azure_by_url() {
    let test_repo = TestRepo::new_with_remote();
    test_repo.commit("C1", "c1.txt");

    test_repo
        .repo
        .remote_set_url(
            "origin",
            "https://dev.azure.com/myorg/myproject/_git/myrepo",
        )
        .unwrap();

    let result = super::detect_remote_type(&test_repo.repo, "origin");
    assert_eq!(result, super::RemoteType::AzureDevOps);
}

#[test]
fn on_github_com_reads_the_host_of_every_url_form() {
    let test_repo = TestRepo::new_with_remote();
    for (url, expected) in [
        ("git@github.com:owner/repo.git", true),
        ("https://github.com/owner/repo.git", true),
        ("https://user:token@github.com/owner/repo.git", true),
        ("ssh://git@GitHub.com:22/owner/repo.git", true),
        ("git@ghe.corp:owner/repo.git", false),
        ("https://github.com.evil.example/owner/repo", false),
        ("https://ghe.corp/github.com/repo", false),
        ("github-work:owner/repo", false),
    ] {
        test_repo.repo.remote_set_url("origin", url).unwrap();
        assert_eq!(
            super::on_github_com(&test_repo.repo, "origin"),
            expected,
            "{}",
            url
        );
    }
}

// ── extract_gh_repo tests ─────────────────────────────────────────────────

#[test]
fn extract_gh_repo_scp_style() {
    let test_repo = TestRepo::new_with_remote();
    test_repo
        .repo
        .remote_set_url("origin", "git@github.com:owner/repo.git")
        .unwrap();
    let result = super::extract_gh_repo(&test_repo.repo, "origin");
    assert_eq!(result, Some("owner/repo".to_string()));
}

#[test]
fn extract_gh_repo_https() {
    let test_repo = TestRepo::new_with_remote();
    test_repo
        .repo
        .remote_set_url("origin", "https://github.com/owner/repo.git")
        .unwrap();
    let result = super::extract_gh_repo(&test_repo.repo, "origin");
    assert_eq!(result, Some("owner/repo".to_string()));
}

#[test]
fn extract_gh_repo_any_scheme_user_or_port_on_github_com() {
    let test_repo = TestRepo::new_with_remote();
    for (url, expected) in [
        ("ssh://git@github.com/owner/repo.git", Some("owner/repo")),
        ("ssh://git@GitHub.com:22/owner/repo", Some("owner/repo")),
        (
            "https://user:token@github.com/owner/repo.git",
            Some("owner/repo"),
        ),
        ("https://ghe.corp/owner/repo.git", None),
    ] {
        test_repo.repo.remote_set_url("origin", url).unwrap();
        assert_eq!(
            super::extract_gh_repo(&test_repo.repo, "origin").as_deref(),
            expected,
            "{}",
            url
        );
    }
}

#[test]
fn extract_gh_repo_bare_alias() {
    let test_repo = TestRepo::new_with_remote();
    test_repo
        .repo
        .remote_set_url("origin", "github-work:owner/repo")
        .unwrap();
    let result = super::extract_gh_repo(&test_repo.repo, "origin");
    assert_eq!(result, Some("owner/repo".to_string()));
}

#[test]
fn extract_gh_repo_nonexistent_remote() {
    let test_repo = TestRepo::new_with_remote();
    let result = super::extract_gh_repo(&test_repo.repo, "nonexistent");
    assert_eq!(result, None);
}

// ── github_tokens tests ──────────────────────────────────────────────────

#[test]
fn github_tokens_owner_then_active_first() {
    let json = r#"{"hosts":{
        "github.com":[
            {"state":"success","active":false,"login":"other","token":"t-other"},
            {"state":"success","active":true,"login":"me","token":"t-me"},
            {"state":"error","active":false,"login":"broken","token":"t-broken"},
            {"state":"success","active":false,"login":"notoken","token":""},
            {"state":"success","active":false,"login":"Forker","token":"t-forker"}],
        "ghe.example.com":[{"state":"success","active":true,"login":"work","token":"t-work"}]}}"#;
    assert_eq!(
        super::github_tokens(json, "forker"),
        ["t-forker", "t-me", "t-other"]
    );
}

#[test]
fn github_tokens_bad_json_is_empty() {
    assert!(super::github_tokens("not json", "me").is_empty());
}

#[test]
fn normalized_urls_of_one_repository_match() {
    for url in [
        "git@github.com:owner/repo.git",
        "github-host:owner/repo",
        "https://github.com/owner/repo.git",
        "https://user@GitHub.com/owner/repo/",
        "ssh://git@github.com:22/owner/repo",
    ] {
        let expected = if url.starts_with("github-host") {
            "github-host/owner/repo"
        } else {
            "github.com/owner/repo"
        };
        assert_eq!(super::normalized_url(url), expected, "{url}");
    }
    assert_eq!(super::normalized_url("/srv/git/repo.git/"), "/srv/git/repo");
    assert_eq!(
        super::normalized_url("file:///srv/git/repo.git"),
        "/srv/git/repo"
    );
    assert_eq!(super::normalized_url(r"C:\git\repo.git"), r"C:\git\repo");
    assert_ne!(
        super::normalized_url("https://github.com/owner/repo"),
        super::normalized_url("https://github.com/owner/Repo")
    );
}

/// `colleague` and `origin` are two names for one repository; a push URL
/// set apart sends `mirror`'s pushes there too.
#[test]
fn same_repository_compares_push_and_fetch_urls() {
    let test_repo = TestRepo::new_with_remote();
    let workdir = test_repo.workdir();
    let url = test_repo.remote_path().unwrap();
    let url = url.to_str().unwrap();
    for (name, remote) in [
        ("colleague", format!("file://{url}")),
        ("mirror", "/elsewhere/mirror.git".to_string()),
        ("fork", "/elsewhere/fork.git".to_string()),
    ] {
        crate::git::run_git(&workdir, &["remote", "add", name, &remote]).unwrap();
    }
    crate::git::run_git(&workdir, &["remote", "set-url", "--push", "mirror", url]).unwrap();

    assert!(super::same_repository(&workdir, "colleague", "origin"));
    assert!(super::same_repository(&workdir, "origin", "mirror"));
    assert!(!super::same_repository(&workdir, "mirror", "origin"));
    assert!(!super::same_repository(&workdir, "fork", "origin"));
}

/// A remote pushing to two repositories lands in the second as well.
#[test]
fn same_repository_checks_every_push_url() {
    let test_repo = TestRepo::new_with_remote();
    let workdir = test_repo.workdir();
    let url = test_repo.remote_path().unwrap();
    let url = url.to_str().unwrap();
    let run = |args: &[&str]| crate::git::run_git(&workdir, args).unwrap();
    run(&["remote", "add", "both", "/elsewhere/first.git"]);
    run(&[
        "remote",
        "set-url",
        "--add",
        "--push",
        "both",
        "/elsewhere/first.git",
    ]);
    run(&["remote", "set-url", "--add", "--push", "both", url]);

    assert!(super::same_repository(&workdir, "origin", "both"));
}

#[test]
fn push_destination_maps_as_git_push_does() {
    let test_repo = TestRepo::new_with_remote();
    let repo = &test_repo.repo;
    let dest = |branch: &str| super::push_destination_ref(repo, "origin", branch);
    assert_eq!(dest("feat"), "refs/heads/feat");

    test_repo.set_config("branch.feat.merge", "refs/heads/elsewhere");
    assert_eq!(dest("feat"), "refs/heads/feat");
    test_repo.set_config("push.default", "upstream");
    assert_eq!(dest("feat"), "refs/heads/elsewhere");

    for (spec, expected) in [
        ("refs/heads/*:refs/heads/me/*", "refs/heads/me/feat"),
        ("+refs/heads/feat:refs/heads/other", "refs/heads/other"),
        ("refs/heads/*:mine/*", "refs/heads/mine/feat"),
        ("refs/heads/feat:refs/for/main", "refs/for/main"),
        // No destination: git goes on to `push.default`.
        ("refs/heads/feat", "refs/heads/elsewhere"),
    ] {
        test_repo.set_config("remote.origin.push", spec);
        assert_eq!(dest("feat"), expected, "{spec}");
    }
    test_repo.set_config("remote.origin.push", "^refs/heads/feat");
    crate::git::run_git(
        &test_repo.workdir(),
        &[
            "config",
            "--add",
            "remote.origin.push",
            "refs/heads/*:refs/heads/neg/*",
        ],
    )
    .unwrap();
    assert_eq!(dest("feat"), "refs/heads/neg/feat");
}
