//! Remotes and the forges behind them: remote-type detection, push-remote
//! resolution, GitHub remote URLs and the `gh` CLI (Spec 011).

use std::io::Write as _;
use std::path::Path;
use std::time::Instant;

use anyhow::{Result, anyhow, bail};
use git2::Repository;

use crate::core::{msg, process, trace_log};
use crate::git;

/// Remote type detected for the push operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteType {
    Plain,
    GitHub,
    GitLab,
    AzureDevOps,
    Gerrit,
}

/// Every remote type with the `loom.remoteType` value naming it and the name
/// the menu shows for it, in the menu's order.
const REMOTE_TYPES: [(RemoteType, &str, &str); 5] = [
    (RemoteType::GitHub, "github", "GitHub"),
    (RemoteType::GitLab, "gitlab", "GitLab"),
    (RemoteType::AzureDevOps, "azure", "Azure DevOps"),
    (RemoteType::Gerrit, "gerrit", "Gerrit"),
    (RemoteType::Plain, "plain", "Plain Git"),
];

impl RemoteType {
    /// The `loom.remoteType` value naming this type.
    pub fn config_value(self) -> &'static str {
        REMOTE_TYPES
            .iter()
            .find(|(remote_type, ..)| *remote_type == self)
            .map(|(_, value, _)| *value)
            .expect("REMOTE_TYPES lists every remote type")
    }

    /// The type a `loom.remoteType` value names.
    fn parse(value: &str) -> Option<Self> {
        REMOTE_TYPES
            .iter()
            .find(|(_, known, _)| *known == value)
            .map(|(remote_type, ..)| *remote_type)
    }
}

/// `key`, else `legacy_key`, its pre-1.0 dashed spelling, read but deliberately
/// never documented or named in messages.
///
/// Asks `git config`: libgit2 skips `git -c` and `GIT_CONFIG_*` overrides and
/// `hasconfig:` includes.
fn loom_setting(repo: &Repository, key: &str, legacy_key: &str) -> Option<String> {
    let dir = repo.workdir().unwrap_or(repo.path());
    [key, legacy_key].into_iter().find_map(|name| {
        let value = git::run_git_stdout(dir, &["config", "--get", name]).ok()?;
        Some(value.trim().to_string())
    })
}

/// The remote type `loom.remoteType` names; an unknown value is warned about
/// and treated as unset.
fn configured_remote_type(repo: &Repository) -> Option<RemoteType> {
    let value = loom_setting(repo, "loom.remoteType", "loom.remote-type")?;
    let remote_type = RemoteType::parse(&value.to_lowercase());
    if remote_type.is_none() {
        msg::warn(&format!(
            "Unknown loom.remoteType '{}' — falling back to auto-detection.\n\
             Valid values: github, gitlab, azure, gerrit, plain",
            value
        ));
    }
    remote_type
}

/// Guess the remote type from `remote`'s URL, then from a Gerrit
/// `commit-msg` hook; `None` when neither tells.
fn auto_detect_remote_type(repo: &Repository, remote: &str) -> Option<RemoteType> {
    if let Ok(remote) = repo.find_remote(remote)
        && let Ok(url) = remote.url()
    {
        if url.contains("github.com") {
            return Some(RemoteType::GitHub);
        }
        if url.contains("gitlab") {
            return Some(RemoteType::GitLab);
        }
        if url.contains("dev.azure.com") {
            return Some(RemoteType::AzureDevOps);
        }
        if on_gerrit_ssh_port(url) {
            return Some(RemoteType::Gerrit);
        }
    }

    // Use repo.commondir() so this works in worktrees (where hooks are shared)
    let hook_path = repo.commondir().join("hooks").join("commit-msg");
    if let Ok(content) = std::fs::read_to_string(&hook_path)
        && content.to_lowercase().contains("gerrit")
    {
        return Some(RemoteType::Gerrit);
    }
    None
}

/// The remote type without asking or saving anything: config, then
/// auto-detection, then Plain. For callers that cannot prompt.
pub fn detect_remote_type(repo: &Repository, remote: &str) -> RemoteType {
    configured_remote_type(repo)
        .or_else(|| auto_detect_remote_type(repo, remote))
        .unwrap_or(RemoteType::Plain)
}

/// The remote type `loom push` uses: `loom.remoteType`, else what
/// auto-detection finds, else the user's pick from every type. A detected or
/// picked type is saved as `loom.remoteType`, so it is settled once per
/// repository.
pub fn resolve_remote_type(repo: &Repository, workdir: &Path, remote: &str) -> Result<RemoteType> {
    if let Some(remote_type) = configured_remote_type(repo) {
        return Ok(remote_type);
    }
    let remote_type = match auto_detect_remote_type(repo, remote) {
        Some(remote_type) => remote_type,
        None => ask_remote_type(remote)?,
    };
    git::run_git(
        workdir,
        &["config", "loom.remoteType", remote_type.config_value()],
    )?;
    Ok(remote_type)
}

/// Ask which kind of server `remote` is, offering every type.
fn ask_remote_type(remote: &str) -> Result<RemoteType> {
    let picked = msg::select(
        &format!(
            "Which kind of remote is `{}`? (saved as `loom.remoteType`)",
            remote
        ),
        REMOTE_TYPES
            .iter()
            .map(|(.., name)| name.to_string())
            .collect(),
        "set `git config loom.remoteType <github|gitlab|azure|gerrit|plain>`, then re-run",
    )?;
    REMOTE_TYPES
        .iter()
        .find(|(.., name)| *name == picked)
        .map(|(remote_type, ..)| *remote_type)
        .ok_or_else(|| anyhow!("Unknown remote type `{}`", picked))
}

/// Extract `owner/repo` from a git remote URL for `gh --repo`, or `None` when
/// the remote is missing or the URL is unrecognised.
pub fn extract_gh_repo(repo: &Repository, remote: &str) -> Option<String> {
    let remote = repo.find_remote(remote).ok()?;
    let url = remote.url().ok()?;

    // SCP-style SSH URLs: [git@]<host>:owner/repo[.git], including bare aliases
    // like `github-work:owner/repo`. Told from real URLs by having no '://' and
    // no '/' before the ':'.
    let scp_url = url.strip_prefix("git@").unwrap_or(url);
    if !scp_url.contains("://")
        && let Some(colon_idx) = scp_url.find(':')
    {
        let host = &scp_url[..colon_idx];
        if !host.contains('/') {
            let path = &scp_url[colon_idx + 1..];
            return Some(path.trim_end_matches(".git").to_string());
        }
    }

    // Any scheme on github.com, with or without a user or port:
    // https://github.com/owner/repo.git, ssh://git@github.com:22/owner/repo
    let (_, rest) = url.split_once("://")?;
    let (_, path) = rest.split_once('/')?;
    let host = host_port(url).split(':').next()?;
    host.eq_ignore_ascii_case("github.com")
        .then(|| path.trim_end_matches(".git").to_string())
}

/// Whether `remote`'s URL points at github.com itself.
pub fn on_github_com(repo: &Repository, remote: &str) -> bool {
    let Some(url) = repo
        .find_remote(remote)
        .ok()
        .and_then(|r| r.url().ok().map(str::to_string))
    else {
        return false;
    };
    let host = host_port(&url).split(':').next().unwrap_or("");
    host.eq_ignore_ascii_case("github.com")
}

/// Whether `url` is an `ssh://` URL on 29418, the port Gerrit serves SSH on.
fn on_gerrit_ssh_port(url: &str) -> bool {
    url.starts_with("ssh://")
        && host_port(url)
            .rsplit_once(':')
            .is_some_and(|(_, port)| port == "29418")
}

/// The `host[:port]` of a remote URL, without scheme, user or path; for an
/// scp-style `[user@]host:path`, `host:` and the path's first segment.
fn host_port(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let authority = rest.split('/').next().unwrap_or("");
    authority.rsplit_once('@').map_or(authority, |(_, h)| h)
}

/// Whether a push to remote `pushed` lands in the repository remote
/// `fetched` fetches from: the same remote, or one of its push URLs (a
/// push goes to every one) once normalized.
pub fn same_repository(workdir: &Path, fetched: &str, pushed: &str) -> bool {
    if fetched == pushed {
        return true;
    }
    let urls = |args: &[&str]| {
        git::run_git_stdout(workdir, args)
            .map(|out| out.lines().map(|url| normalized_url(url.trim())).collect())
            .unwrap_or_else(|_| Vec::new())
    };
    let fetched = urls(&["remote", "get-url", fetched]);
    urls(&["remote", "get-url", "--push", "--all", pushed])
        .iter()
        .any(|url| fetched.contains(url))
}

/// The ref `git push <remote> <branch>` writes, read from config as git
/// maps a source without a destination: the first `remote.<remote>.push`
/// refspec with a destination whose source matches, else
/// `branch.<branch>.merge` under `push.default = upstream`, else the same
/// name. A destination not under `refs/` is read as a branch, as git does
/// when the remote has no such ref.
pub fn push_destination_ref(repo: &Repository, remote: &str, branch: &str) -> String {
    let source = format!("refs/heads/{branch}");
    let mapped = repo.find_remote(remote).ok().and_then(|remote| {
        let specs: Vec<git2::Refspec> = remote
            .refspecs()
            .filter(|spec| spec.direction() == git2::Direction::Push)
            .collect();
        let text = |spec: &git2::Refspec| {
            spec.str()
                .unwrap_or_default()
                .trim_start_matches('+')
                .to_string()
        };
        // A negative refspec has no destination: git maps past it.
        specs
            .iter()
            .filter(|spec| {
                text(spec)
                    .split_once(':')
                    .is_some_and(|(_, dst)| !dst.is_empty())
            })
            .find(|spec| spec.src_matches(&source))
            .and_then(|spec| spec.transform(&source).ok())
            .and_then(|dst| dst.as_str().ok().map(str::to_string))
    });
    let upstream = || {
        let config = repo.config().ok()?.snapshot().ok()?;
        let default = config.get_string("push.default").ok()?;
        if !matches!(default.as_str(), "upstream" | "tracking") {
            return None;
        }
        let mut merges = Vec::new();
        config
            .multivar(&format!("branch.{branch}.merge"), None)
            .ok()?
            .for_each(|entry| merges.extend(entry.value().map(str::to_string)))
            .ok()?;
        match merges.as_slice() {
            [merge] => Some(merge.clone()),
            _ => None,
        }
    };
    let dest = mapped.or_else(upstream).unwrap_or(source);
    if dest.starts_with("refs/") {
        dest
    } else {
        format!("refs/heads/{dest}")
    }
}

/// A remote URL as host and path: the scheme, user, port, a trailing `/`
/// and `.git` dropped, the host lowercased, an scp-style `host:path` read
/// as `host/path`. A local path stays a path.
fn normalized_url(url: &str) -> String {
    let rest = match url.split_once("://") {
        Some((_, rest)) => rest.to_string(),
        None => match url.split_once(':') {
            // Not a Windows drive letter, nor a path holding a colon.
            Some((host, path)) if host.len() > 1 && !host.contains(['/', '\\']) => {
                format!("{host}/{path}")
            }
            _ => {
                return url
                    .trim_end_matches('/')
                    .trim_end_matches(".git")
                    .to_string();
            }
        },
    };
    let (authority, path) = rest.split_once('/').unwrap_or((&rest, ""));
    let host = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    let host = host.split(':').next().unwrap_or(host).to_ascii_lowercase();
    let path = path.trim_end_matches('/').trim_end_matches(".git");
    format!("{host}/{path}")
}

/// The repository `origin_repo` (`owner/repo` on github.com) is a fork of,
/// as `(owner/repo, default branch)`; `None` when it is none or `gh` cannot
/// tell.
pub fn github_fork_parent(workdir: &Path, origin_repo: &str) -> Option<(String, String)> {
    let gh = Gh::new(workdir, Some(origin_repo));
    let parent = run_gh(
        &gh,
        &[
            "api",
            "--hostname",
            "github.com",
            &format!("repos/{}", origin_repo),
            "--jq",
            r#".parent | select(.) | "\(.full_name) \(.default_branch)""#,
        ],
        None,
    )?;
    let (name, branch) = parent.trim().split_once(' ')?;
    Some((name.to_string(), branch.to_string()))
}

/// `loom.pushRemote`, when set.
fn push_remote_setting(repo: &Repository) -> Option<String> {
    loom_setting(repo, "loom.pushRemote", "loom.push-remote").filter(|value| !value.is_empty())
}

/// `loom.pushRemote`, when it names an existing remote.
fn configured_push_remote(repo: &Repository) -> Option<String> {
    push_remote_setting(repo).filter(|remote| repo.find_remote(remote).is_ok())
}

/// The remote standing for `remote`, the one the integration branch tracks:
/// itself, or `loom.pushRemote` when that is `.`, a local branch being on no
/// remote at all.
pub fn integration_remote(repo: &Repository, remote: &str) -> Result<String> {
    if remote != "." {
        return Ok(remote.to_string());
    }
    match push_remote_setting(repo) {
        Some(push_remote) if repo.find_remote(&push_remote).is_ok() => Ok(push_remote),
        Some(push_remote) => bail!(
            "`loom.pushRemote` is `{}`, which names no remote\n\
             The integration branch tracks a local branch, so it needs one: \
             `git config loom.pushRemote <remote>`",
            push_remote
        ),
        None => bail!(
            "The integration branch tracks a local branch, so there is no remote to push to\n\
             Set one with: `git config loom.pushRemote <remote>`"
        ),
    }
}

/// The remote `loom push` sends to: `loom.pushRemote` if set, else `origin`
/// when `remote`, the integration remote, is `upstream` (GitHub fork
/// convention), else `remote`.
pub fn resolve_push_remote(repo: &Repository, remote: &str, remote_type: &RemoteType) -> String {
    if let Some(push_remote) = configured_push_remote(repo) {
        return push_remote;
    }
    if *remote_type == RemoteType::GitHub
        && remote == "upstream"
        && repo.find_remote("origin").is_ok()
    {
        "origin".to_string()
    } else {
        remote.to_string()
    }
}

/// The remote `loom push` sends feature branches to, when it differs from
/// `remote`, the one the integration branch tracks — i.e. a fork workflow, or
/// a local upstream with `loom.pushRemote`.
///
/// Returns `None` for the common single-remote setup, where both are the same.
pub fn fork_push_remote(repo: &Repository, remote: &str) -> Option<String> {
    let integration = integration_remote(repo, remote).ok()?;
    let remote_type = detect_remote_type(repo, &integration);
    let push_remote = resolve_push_remote(repo, &integration, &remote_type);
    (push_remote != remote).then_some(push_remote)
}

/// The `gh` CLI in `workdir`, acting as a logged-in account that can push to
/// the head repository when `gh` has several, else as its active account.
pub struct Gh<'a> {
    workdir: &'a Path,
    /// Passed as `GH_TOKEN` to every call.
    token: Option<String>,
}

impl<'a> Gh<'a> {
    /// A `GH_TOKEN`/`GITHUB_TOKEN` set by the user wins (Spec 011, gh account).
    pub fn new(workdir: &'a Path, head_repo: Option<&str>) -> Self {
        let mut gh = Gh {
            workdir,
            token: None,
        };
        let user_token = ["GH_TOKEN", "GITHUB_TOKEN"]
            .iter()
            .any(|var| std::env::var_os(var).is_some());
        if let Some(head_repo) = head_repo.filter(|_| !user_token) {
            gh.token = pushing_account_token(&gh, head_repo);
        }
        gh
    }
}

/// The token of the first github.com account that can push to `head_repo`
/// (`owner/repo`); `None` with fewer than two accounts, as `gh` uses its only
/// one anyway.
fn pushing_account_token(gh: &Gh, head_repo: &str) -> Option<String> {
    // With `--json`, gh exits 0 even when an account fails to authenticate.
    let status = run_gh(
        gh,
        &[
            "auth",
            "status",
            "--hostname",
            "github.com",
            "--json",
            "hosts",
            "--show-token",
        ],
        None,
    )?;
    let owner = head_repo.split('/').next().unwrap_or("");
    let tokens = github_tokens(&status, owner);
    if tokens.len() < 2 {
        return None;
    }
    let path = format!("repos/{}", head_repo);
    tokens.into_iter().find(|token| {
        let account = Gh {
            workdir: gh.workdir,
            token: Some(token.clone()),
        };
        run_gh(
            &account,
            &[
                "api",
                "--hostname",
                "github.com",
                &path,
                "--jq",
                ".permissions.push",
            ],
            None,
        )
        .is_some_and(|can_push| can_push.trim() == "true")
    })
}

/// The github.com tokens in `gh auth status --json hosts --show-token`
/// output, ordered so the account named `owner` comes first, then the active
/// one: they are the likeliest to push.
fn github_tokens(json: &str, owner: &str) -> Vec<String> {
    let Ok(status) = serde_json::from_str::<serde_json::Value>(json) else {
        return Vec::new();
    };
    let Some(accounts) = status["hosts"]["github.com"].as_array() else {
        return Vec::new();
    };
    let mut accounts: Vec<(&str, bool, &str)> = accounts
        .iter()
        .filter(|a| a["state"] == "success")
        .filter_map(|a| {
            let token = a["token"].as_str().filter(|t| !t.is_empty())?;
            Some((a["login"].as_str()?, a["active"] == true, token))
        })
        .collect();
    accounts.sort_by_key(|(login, active, _)| (!login.eq_ignore_ascii_case(owner), !active));
    accounts
        .into_iter()
        .map(|(_, _, token)| token.to_string())
        .collect()
}

/// Run `gh` with `args`, trace-log it, and return stdout on
/// success. Failures are logged (stderr goes to the trace) and yield `None`.
pub fn run_gh(gh: &Gh, args: &[&str], stdin: Option<&str>) -> Option<String> {
    use std::process::Stdio;

    let start = Instant::now();
    let mut cmd = process::command("gh");
    cmd.current_dir(gh.workdir).args(args);
    if let Some(token) = &gh.token {
        cmd.env("GH_TOKEN", token);
    }
    // An inherited stdin would race `loom tui` for its keys.
    cmd.stdin(if stdin.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    });
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().ok()?;
    if let (Some(input), Some(mut pipe)) = (stdin, child.stdin.take()) {
        let _ = pipe.write_all(input.as_bytes());
    }
    let output = child.wait_with_output().ok()?;
    let duration_ms = start.elapsed().as_millis();
    let stderr = String::from_utf8_lossy(&output.stderr);
    trace_log::log_command(
        "gh",
        &args.join(" "),
        duration_ms,
        output.status.success(),
        &stderr,
    );
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
#[path = "remote_test.rs"]
mod tests;
