use std::collections::HashMap;
use std::io::Write as _;
use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;
use std::time::Instant;

use anyhow::{Context, Result, anyhow, bail};
use git2::Repository;

use crate::core::agent_mode;
use crate::core::changeid;
use crate::core::foreign;
use crate::core::foreign::boundary::{
    Boundary, ForeignRef, ForeignRefs, RemoteBranch, Scope, Tracking,
};
use crate::core::gerrit;
use crate::core::graph;
use crate::core::hidden;
use crate::core::msg;
use crate::core::process;
use crate::core::push_json::{PrReport, PrState, PushReport};
use crate::core::remote::{
    Gh, RemoteType, extract_gh_repo, integration_remote, on_github_com, resolve_push_remote,
    resolve_remote_type, run_gh,
};
use crate::core::repo;
use crate::core::repo::RemoteStatus;
use crate::core::trace_log;
use crate::git;

/// One pushed branch and the branch its PR targets: the branch below it in
/// the stack, or the upstream target branch for the bottom layer.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Layer {
    branch: String,
    base: String,
}

/// Everything one `loom push` touches.
///
/// A stacked branch cannot be reviewed without the branches it is built on,
/// so the requested branch is pushed together with its downstack. Published
/// branches above it whose remote is stale were rewritten by the same rebase
/// and are re-pushed too, otherwise the stack breaks on the server. Branches
/// above it that were never pushed are only reported.
#[derive(Debug, Default, PartialEq, Eq)]
struct PushPlan {
    /// Base of the bottom layer: the upstream branch (e.g. `main`).
    target_branch: String,
    /// Bottom-to-top chain ending with the requested branch.
    layers: Vec<Layer>,
    /// Published upstack branches whose remote is stale, nearest first.
    republish: Vec<Layer>,
    /// Upstack branches that were never pushed, nearest first: this push
    /// leaves them alone and only reports them.
    not_pushed: Vec<String>,
    /// The foreign branch the bottom layer is stacked on (Spec 025): never
    /// pushed, its remote branch is the bottom layer's base.
    foreign_base: Option<ForeignBase>,
    /// The refspec a branch is pushed with when not its name: the
    /// destination the foreign check read ([`checked_refspec`]).
    refspecs: HashMap<String, String>,
}

/// A foreign branch below the pushed layers.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ForeignBase {
    name: String,
    /// Its branch on the remote; `None` without an upstream or once gone.
    remote: Option<RemoteBranch>,
}

impl PushPlan {
    /// A plan for one branch with no PR bookkeeping (Gerrit `--no-pr`, tests).
    fn single(branch: &str) -> Self {
        PushPlan {
            layers: vec![Layer {
                branch: branch.to_string(),
                base: String::new(),
            }],
            ..Default::default()
        }
    }

    /// The branch the user asked to push.
    fn requested(&self) -> &str {
        &self
            .layers
            .last()
            .expect("a plan has at least one layer")
            .branch
    }

    /// True when the requested branch depends on other feature branches.
    fn is_stacked(&self) -> bool {
        self.layers.len() > 1
    }

    /// True when this push looks after more than one branch's PR, so those
    /// PRs form a chain. A re-published upstack layer makes a chain of a
    /// branch that is not itself stacked: its PR targets the one below.
    fn is_chain(&self) -> bool {
        self.layers.len() + self.republish.len() > 1
    }

    /// Every branch to push, downstack first, then re-published upstack.
    fn branches(&self) -> Vec<&str> {
        self.layers
            .iter()
            .chain(&self.republish)
            .map(|l| l.branch.as_str())
            .collect()
    }

    /// What `git push` is given for `branch`.
    fn refspec<'a>(&'a self, branch: &'a str) -> &'a str {
        self.refspecs.get(branch).map_or(branch, String::as_str)
    }

    /// [`Self::branches`] as `git push` is given them.
    fn refspecs(&self) -> Vec<&str> {
        self.branches()
            .into_iter()
            .map(|branch| self.refspec(branch))
            .collect()
    }

    /// Layers whose PRs are looked after, downstack first; the flag marks the
    /// re-published upstack ones, which never get a PR created.
    fn pr_layers(&self) -> impl Iterator<Item = (&Layer, bool)> {
        self.layers
            .iter()
            .map(|l| (l, false))
            .chain(self.republish.iter().map(|l| (l, true)))
    }
}

impl PushReport {
    fn new(remote: &str, remote_type: &RemoteType) -> Self {
        PushReport {
            remote: remote.to_string(),
            forge: remote_type.config_value(),
            ..Default::default()
        }
    }

    /// Record the plan's branches as pushed, with the links shown for them.
    fn pushed(&mut self, plan: &PushPlan, links: impl IntoIterator<Item = String>) {
        self.pushed = plan.layers.iter().map(|l| l.branch.clone()).collect();
        self.republished = plan.republish.iter().map(|l| l.branch.clone()).collect();
        self.not_pushed = plan.not_pushed.clone();
        self.links = links.into_iter().collect();
    }

    /// Print and record a PR this push created or found; `retargeted` when
    /// its base was moved to `layer.base`, `draft` when `--draft` just made it
    /// one (a PR that already was gets no word, like one whose base fits).
    fn pr(
        &mut self,
        layer: &Layer,
        state: PrState,
        url: Option<&str>,
        retargeted: bool,
        draft: bool,
    ) {
        let what = match (state, draft) {
            (PrState::Created, true) => "Draft PR created",
            (PrState::Created, false) => "PR created",
            _ => "PR updated",
        };
        let mut line = match url {
            Some(url) => format!("{}: {}", what, url),
            None => format!("{} for `{}`", what, layer.branch),
        };
        if retargeted {
            line.push_str(&format!("\nRetargeted to `{}`", layer.base));
        }
        if draft && state != PrState::Created {
            line.push_str("\nMarked as draft");
        }
        msg::success(&line);
        self.prs.push(PrReport {
            branch: layer.branch.clone(),
            base: layer.base.clone(),
            state,
            url: url.map(str::to_string),
            retargeted,
            draft,
            reason: None,
            create_url: None,
            hint: None,
        });
    }

    /// Warn about, and record, a pushed branch left without a PR.
    fn pr_not_created(
        &mut self,
        layer: &Layer,
        reason: &str,
        create_url: Option<&str>,
        hint: Option<&str>,
    ) {
        msg::warn(&pr_not_created_message(
            &layer.branch,
            reason,
            create_url,
            hint,
        ));
        self.prs.push(PrReport {
            branch: layer.branch.clone(),
            base: layer.base.clone(),
            state: PrState::NotCreated,
            url: None,
            retargeted: false,
            draft: false,
            reason: Some(reason.to_string()),
            create_url: create_url.map(str::to_string),
            hint: hint.map(str::to_string),
        });
    }
}

/// Remote tracking status of a feature branch by name, `None` when it was
/// never pushed or the name is not a feature branch.
fn remote_status<'a>(info: &'a repo::RepoInfo, name: &str) -> Option<&'a RemoteStatus> {
    info.branches
        .iter()
        .find(|b| b.name == name)
        .and_then(|b| b.remote.as_ref())
}

/// Work out which branches `loom push <branch>` pushes and what each PR
/// targets, from the stack shape the status graph sees. `foreign` maps each
/// foreign branch to its remote branch, `held` tells a foreign commit, and
/// `floor` is the pin tip and owner `branch` is stacked on: the downstack is
/// cut at the topmost foreign branch or ref at a foreign commit, the bottom
/// layer targets that foreign branch instead of `target_branch`, and the
/// upstack stops below one (Spec 025).
fn plan_push_on(
    info: &repo::RepoInfo,
    branch: &str,
    target_branch: &str,
    foreign: &HashMap<String, Option<RemoteBranch>>,
    held: &dyn Fn(git2::Oid) -> bool,
    floor: Option<(git2::Oid, String)>,
) -> PushPlan {
    let tip_of = |name: &str| {
        info.branches
            .iter()
            .find(|b| b.name == name)
            .map(|b| b.tip_oid)
    };
    let mut downstack = graph::downstack(info, branch);
    let at_floor = |name: &String| {
        foreign.contains_key(name)
            || tip_of(name)
                .is_some_and(|tip| held(tip) || floor.as_ref().is_some_and(|(oid, _)| tip == *oid))
    };
    // The requested branch is pushed whatever it is (`foreign::refuse_branch` ran).
    let cut = downstack[..downstack.len() - 1].iter().rposition(at_floor);
    let foreign_name = match cut {
        Some(i) => {
            let name = downstack.drain(..=i).next_back().expect("i is in range");
            Some(match &floor {
                Some((_, owner)) if !foreign.contains_key(&name) => owner.clone(),
                _ => name,
            })
        }
        // A foreign ref moved on past this integration branch is in no
        // downstack, nor is a ref the status graph names otherwise.
        None => floor.map(|(_, owner)| owner),
    };
    let foreign_base = foreign_name.map(|name| ForeignBase {
        remote: foreign.get(&name).cloned().flatten(),
        name,
    });
    let bottom_base = foreign_base
        .as_ref()
        .map_or(target_branch.to_string(), |f| {
            f.remote
                .as_ref()
                .map_or_else(|| f.name.clone(), |r| r.branch.clone())
        });
    // A lower branch whose remote ref is gone had its PR merged or closed and
    // the branch deleted: pushing it would resurrect it on the server and aim
    // the layer above at a dead base. Drop it and let the layer above take its
    // place. The requested branch is pushed whatever its remote status.
    let chain: Vec<String> = downstack
        .into_iter()
        .filter(|name| {
            name == branch || !matches!(remote_status(info, name), Some(RemoteStatus::Gone))
        })
        .collect();
    let layers: Vec<Layer> = chain
        .iter()
        .enumerate()
        .map(|(i, b)| Layer {
            branch: b.clone(),
            base: if i == 0 {
                bottom_base.clone()
            } else {
                chain[i - 1].clone()
            },
        })
        .collect();

    let mut republish = Vec::new();
    let mut not_pushed = Vec::new();
    // Walking up the stack: the nearest branch below that this push leaves on
    // the remote, which is what a re-published layer's PR targets.
    let mut base = chain
        .last()
        .cloned()
        .unwrap_or_else(|| target_branch.to_string());
    for name in graph::upstack(info, branch) {
        // A foreign branch is never pushed, nor anything above it (Spec 025).
        if foreign.contains_key(&name) || tip_of(&name).is_some_and(held) {
            break;
        }
        match remote_status(info, &name) {
            // Published and out of step with the remote: re-push it, or what
            // is on the server stops matching the stack it belongs to.
            Some(RemoteStatus::Different) => {
                republish.push(Layer {
                    base: base.clone(),
                    branch: name.clone(),
                });
                base = name;
            }
            // Never pushed: publishing it is the user's call, not this push's.
            None => not_pushed.push(name),
            // On the remote unchanged: nothing to push, but a layer above can
            // still target it.
            Some(RemoteStatus::Synced) => base = name,
            // Its PR was merged or closed and the ref is off the remote.
            Some(RemoteStatus::Gone) => {}
        }
    }

    debug_assert!(
        layers
            .iter()
            .chain(&republish)
            .all(|l| !foreign.contains_key(&l.branch)),
        "a plan never pushes a foreign branch"
    );
    PushPlan {
        target_branch: target_branch.to_string(),
        layers,
        republish,
        not_pushed,
        foreign_base,
        refspecs: HashMap::new(),
    }
}

/// Refuse a PR push whose bottom layer is stacked on a foreign branch the
/// forge cannot base a PR on, before anything reaches the remote (Spec 025).
/// A plain remote opens no PR.
fn refuse_foreign_base(remote_type: &RemoteType, plan: &PushPlan, remote: &str) -> Result<()> {
    let Some(base) = &plan.foreign_base else {
        return Ok(());
    };
    let why = match (remote_type, &base.remote) {
        (RemoteType::Plain, _) => return Ok(()),
        (_, None) => {
            format!(
                "Foreign branch `{}` has no remote branch for a PR to target",
                base.name
            )
        }
        (RemoteType::GitLab, Some(theirs)) if theirs.remote != remote => {
            format!("Its remote branch is not on `{remote}`")
        }
        (RemoteType::AzureDevOps, _) => "Azure DevOps has no stacked pull requests".to_string(),
        (RemoteType::Gerrit, _) => format!(
            "A Gerrit review would upload `{}`'s commits as changes of yours",
            base.name
        ),
        _ => return Ok(()),
    };
    bail!(
        "Cannot create a PR stacked on foreign branch `{}`\n{}\nPush without PRs (`--no-pr`)",
        base.name,
        why
    )
}

/// Refuse pushing `branch` to `dest` on `remote` when a foreign branch
/// tracks that branch of the repository the push lands in, which the push
/// would overwrite. Its remote-tracking ref is not asked: a pruned one may
/// be back (Spec 025).
fn refuse_foreign_destination<'a>(
    workdir: &Path,
    refs: impl IntoIterator<Item = &'a ForeignRef>,
    branch: &str,
    dest: &str,
    remote: &str,
) -> Result<()> {
    let theirs = refs.into_iter().find(|r| {
        r.remote.as_ref().is_some_and(|t| {
            t.branch == dest && crate::core::remote::same_repository(workdir, &t.remote, remote)
        })
    });
    if let Some(theirs) = theirs {
        bail!(
            "Cannot push `{branch}`: `{remote}/{dest}` is foreign branch `{}`'s remote branch\n\
             Rename it first (`loom reword {branch} -m <new-name>`)",
            theirs.name
        );
    }
    Ok(())
}

/// [`refuse_foreign_destination`] for a plain push of `branch` to where git
/// maps it (`remote::push_destination_ref`), and the refspec that sends it
/// there: with no foreign branch the branch itself, as without the check;
/// with one `refs/heads/<branch>:<destination>`, so git writes no other ref
/// than the one checked (Spec 025).
fn checked_refspec(
    workdir: &Path,
    refs: &ForeignRefs,
    branch: &str,
    remote: &str,
) -> Result<Option<String>> {
    if refs.is_empty() {
        return Ok(None);
    }
    let repo = Repository::discover(workdir)?;
    let dest = crate::core::remote::push_destination_ref(&repo, remote, branch);
    if let Some(name) = dest.strip_prefix("refs/heads/") {
        refuse_foreign_destination(workdir, refs.iter(), branch, name, remote)?;
    }
    Ok(Some(format!("refs/heads/{branch}:{dest}")))
}

/// [`PushPlan::single`] for `branch`, pushed with its [`checked_refspec`].
fn checked_single(
    workdir: &Path,
    refs: &ForeignRefs,
    branch: &str,
    remote: &str,
) -> Result<PushPlan> {
    let mut plan = PushPlan::single(branch);
    if let Some(spec) = checked_refspec(workdir, refs, branch, remote)? {
        plan.refspecs.insert(branch.to_string(), spec);
    }
    Ok(plan)
}

fn backticked(names: impl IntoIterator<Item = impl AsRef<str>>) -> String {
    names
        .into_iter()
        .map(|n| format!("`{}`", n.as_ref()))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Success line for a completed `git push` of the plan's branches.
fn pushed_message(remote: &str, plan: &PushPlan) -> String {
    let mut message = format!(
        "Pushed {} to `{}`",
        backticked(plan.layers.iter().map(|l| &l.branch)),
        remote
    );
    if !plan.republish.is_empty() {
        message.push_str(&format!(
            "\nRe-pushed above `{}`: {}",
            plan.requested(),
            backticked(plan.republish.iter().map(|l| &l.branch))
        ));
    }
    message
}

/// Point out upstack branches this push does not touch.
fn report_not_pushed(plan: &PushPlan) {
    // The stack is linear, so the topmost one publishes every branch below it.
    if let Some(top) = plan.not_pushed.last() {
        msg::warn(&format!(
            "Not pushed above `{}`: {}\nRun `loom push {}` to publish them",
            plan.requested(),
            backticked(&plan.not_pushed),
            top
        ));
    }
}

const GH_INSTALL_URL: &str = "https://cli.github.com";
const AZ_INSTALL_URL: &str = "https://learn.microsoft.com/cli/azure/install-azure-cli";

/// Refuse, before anything reaches the remote, a stacked branch whose PRs the
/// forge cannot chain; `has_cli` is whether the forge's CLI answered.
///
/// Azure has no stacked pull requests, and `az repos pr update` cannot even
/// retarget an existing one, so a stack would land as PRs whose base says
/// nothing a reviewer can rely on. GitHub chains them only through `gh`
/// (`--base`, retargeting, stack registration), which no link can carry.
fn refuse_unsupported_stack(
    remote_type: &RemoteType,
    plan: &PushPlan,
    has_cli: bool,
) -> Result<()> {
    if !plan.is_stacked() && plan.foreign_base.is_none() {
        return Ok(());
    }
    let below = backticked(
        plan.layers
            .iter()
            .rev()
            .skip(1)
            .map(|l| &l.branch)
            .chain(plan.foreign_base.as_ref().map(|f| &f.name)),
    );
    let (why, remedy) = match remote_type {
        RemoteType::AzureDevOps => (
            "Azure DevOps has no stacked pull requests".to_string(),
            format!("Land {} first", below),
        ),
        RemoteType::GitHub if !has_cli => (
            format!("Stacked pull requests need `gh`: {}", GH_INSTALL_URL),
            "Install it".to_string(),
        ),
        _ => return Ok(()),
    };
    bail!(
        "Cannot create stacked PRs: `{}` is stacked on {}\n{}\n{}, or push without PRs (`--no-pr`)",
        plan.requested(),
        below,
        why,
        remedy
    )
}

/// The warning for a branch loom pushed but opened no PR for, every forge
/// alike: the reason, then the forge's own new-PR form when one could be
/// built, then `hint`.
fn pr_not_created_message(
    branch: &str,
    reason: &str,
    create_url: Option<&str>,
    hint: Option<&str>,
) -> String {
    let mut message = format!("PR not created for `{}`: {}", branch, reason);
    if let Some(url) = create_url {
        message.push_str(&format!("\nCreate it at {}", url));
    }
    if let Some(hint) = hint {
        message.push_str(&format!("\n{}", hint));
    }
    message
}

fn missing_cli_reason(cli: &str) -> String {
    format!("`{}` is not installed", cli)
}

fn install_hint(cli: &str, url: &str) -> String {
    format!("Install `{}` to have loom create it: {}", cli, url)
}

/// Why agent mode leaves a branch of several commits without a PR.
const UNTITLED_REASON: &str = "it has several commits and no `--title`";

fn title_hint(branch: &str) -> String {
    format!("Re-run with `loom push {} --title <title>`", branch)
}

/// Push a feature branch to remote, dispatching on the detected remote type
/// (plain, GitHub, GitLab, Azure, Gerrit). Without a branch argument, shows
/// an interactive picker.
///
/// `no_pr` skips PR/review creation; for Gerrit it prompts unless the branch
/// is `wip/`-prefixed. `force` pushes with `--force` instead of the default
/// `--force-with-lease --force-if-includes`. `draft` makes the named branch's
/// PR a draft, or its Gerrit review work-in-progress.
pub fn run(
    branch: Option<String>,
    no_pr: bool,
    force: bool,
    title: Option<String>,
    draft: bool,
) -> Result<()> {
    let repo = repo::open_repo()?;
    let workdir = repo::require_workdir(&repo, "push")?.to_path_buf();
    let mut info = repo::gather_commit_graph(&repo)?;
    let hide_pattern = hidden::hide_pattern(&repo);

    if info.branches.is_empty() {
        bail!("No woven branches to push\nCreate a branch with `git loom branch` first");
    }
    if info
        .branches
        .iter()
        .all(|b| hidden::is_hidden(&b.name, &hide_pattern))
    {
        bail!(
            "Every woven branch is hidden by `loom.hideBranchPattern` (`{}`)\n\
             Rename one, or change the pattern to publish it",
            hide_pattern
        );
    }

    // Before the picker: a local upstream without a push remote is refused
    // without asking anything.
    let integration = integration_remote(&repo, &info.upstream.remote)?;

    let branch_name = match branch {
        Some(b) => repo::resolve_woven_branch(&repo, &info, &b)?,
        None => pick_branch(&repo, &info, &hide_pattern)?,
    };
    refuse_hidden(&info, &branch_name, &hide_pattern)?;
    foreign::refuse_branch(&repo, &branch_name)?;
    // Hidden branches leave the graph here, as they do in `loom status`. A
    // visible branch stacked above one goes with it: its parent link is gone,
    // so it is neither re-pushed nor hinted — and `refuse_hidden` above turns
    // down a direct push of it too, that being a push of the hidden commits.
    hidden::apply_hidden_branches(&repo, &mut info);

    let target_branch = &info.upstream.branch;
    let remote_type = resolve_remote_type(&repo, &workdir, &integration)?;
    let remote_name = resolve_push_remote(&repo, &integration, &remote_type);

    // One partition for the whole plan: a foreign ref moved on past HEAD
    // still names what the stack is built on.
    let boundary = match Boundary::scope(&repo)? {
        Scope::Integration(boundary) => *boundary,
        _ => Boundary::default(),
    };
    let foreign: HashMap<String, Option<RemoteBranch>> = boundary
        .refs
        .iter()
        .map(|r| {
            let remote = (r.upstream != Tracking::Gone)
                .then(|| r.remote.clone())
                .flatten();
            (r.name.clone(), remote)
        })
        .collect();
    let floor = match info.branches.iter().find(|b| b.name == branch_name) {
        Some(b) => boundary
            .floor_of(&repo, b.tip_oid)?
            .map(|pin| (pin.tip, pin.owner.clone())),
        None => None,
    };
    let held = |oid| boundary.is_held(oid) || boundary.is_pinned(oid);
    let mut plan = plan_push_on(&info, &branch_name, target_branch, &foreign, &held, floor);

    // Probed before the push, so an unsupported stack or draft is refused untouched.
    let has_cli = !no_pr
        && match remote_type {
            RemoteType::GitHub => cli_available("gh", process::command("gh")),
            RemoteType::AzureDevOps => cli_available("az", az_command()),
            _ => true,
        };
    // A Gerrit review push writes no branch, and a Gerrit `--no-pr` push
    // checks the destination it picks.
    // Every foreign branch counts, woven here or not: the push may land on
    // any one's remote branch.
    let all_foreign = ForeignRefs::read(&repo)?;
    if remote_type != RemoteType::Gerrit {
        let branches: Vec<String> = plan.branches().into_iter().map(str::to_string).collect();
        for branch in branches {
            if let Some(spec) = checked_refspec(&workdir, &all_foreign, &branch, &remote_name)? {
                plan.refspecs.insert(branch, spec);
            }
        }
    }
    if !no_pr {
        refuse_foreign_base(&remote_type, &plan, &remote_name)?;
        refuse_unsupported_stack(&remote_type, &plan, has_cli)?;
        refuse_unused_title(&remote_type, title.as_deref())?;
        refuse_unused_draft(&remote_type, draft, has_cli)?;
    }
    if force && crate::core::ui::active() {
        confirm_force(&remote_type, no_pr, &remote_name, &plan)?;
    }

    let mut report = PushReport::new(&remote_name, &remote_type);
    let pushed = if no_pr {
        match remote_type {
            RemoteType::Gerrit => push_gerrit_no_pr(
                &workdir,
                &remote_name,
                &branch_name,
                force,
                &all_foreign,
                &mut report,
            ),
            _ => push_plain(&workdir, &remote_name, &plan, force, &mut report),
        }
    } else {
        let ctx = PrContext {
            repo: &repo,
            workdir: &workdir,
            remote: &remote_name,
            plan: &plan,
            info: &info,
            title: title.as_deref(),
            draft,
            force,
        };
        match remote_type {
            RemoteType::Plain => push_plain(&workdir, &remote_name, &plan, force, &mut report),
            RemoteType::GitHub => push_github(&ctx, has_cli, &mut report),
            RemoteType::GitLab => push_gitlab(&ctx, &mut report),
            RemoteType::AzureDevOps => push_azure(&ctx, has_cli, &mut report),
            // Gerrit uploads the whole ancestry as a relation chain by itself.
            RemoteType::Gerrit => push_gerrit(
                &workdir,
                &remote_name,
                &plan,
                &info,
                target_branch,
                draft,
                &mut report,
            ),
        }
    };
    let rerun = rerun_command(&branch_name, no_pr, draft);
    pushed.map_err(|err| push_hint(err, &branch_name, &rerun, force))?;
    agent_mode::set_push(&report);
    Ok(())
}

/// What a forge's push needs to look after its PRs. `title` and `draft` are
/// `--title` and `--draft`, for the PR of the branch the user named.
struct PrContext<'a> {
    repo: &'a Repository,
    workdir: &'a Path,
    remote: &'a str,
    plan: &'a PushPlan,
    info: &'a repo::RepoInfo,
    title: Option<&'a str>,
    draft: bool,
    force: bool,
}

impl PrContext<'_> {
    /// Whether `--draft` applies to `layer`: the branch the user named.
    fn draft_for(&self, layer: &Layer) -> bool {
        self.draft && layer.branch == self.plan.requested()
    }

    /// The PR title and description for `layer`: `--title` on the branch the
    /// user named; otherwise a lone commit gives both; several prompt for a
    /// title, or, in agent mode, give `None` so the PR is reported not created.
    fn title_and_description(&self, layer: &Layer) -> Result<Option<(String, String)>> {
        let title = self.title.filter(|_| layer.branch == self.plan.requested());
        pr_title_and_description(
            self.repo,
            self.info,
            &layer.branch,
            &layer.base,
            title,
            !agent_mode::enabled(),
        )
    }
}

/// Refuse `--title` before the push when the forge has no PR to give it to.
fn refuse_unused_title(remote_type: &RemoteType, title: Option<&str>) -> Result<()> {
    let (forge, hint) = match remote_type {
        RemoteType::Plain => (
            "a plain remote",
            "Push without `--title`, or set `loom.remoteType` to the forge",
        ),
        RemoteType::Gerrit => (
            "Gerrit",
            "Push without `--title`: a review takes its commit's subject",
        ),
        _ => return Ok(()),
    };
    if title.is_some() {
        bail!(
            "`--title` names a pull request, which {} does not have\n{}",
            forge,
            hint
        );
    }
    Ok(())
}

/// Refuse `--draft` before the push when nothing can mark the PR: a plain
/// remote has none, and GitHub and Azure DevOps mark it through their CLI,
/// without which the push would leave an existing PR ready for review and say
/// nothing. Gerrit and GitLab mark it on the push itself.
fn refuse_unused_draft(remote_type: &RemoteType, draft: bool, has_cli: bool) -> Result<()> {
    if !draft {
        return Ok(());
    }
    let (cli, url) = match remote_type {
        RemoteType::Plain => bail!(
            "`--draft` marks a pull request, which a plain remote does not have\n\
             Push without `--draft`, or set `loom.remoteType` to the forge"
        ),
        RemoteType::GitHub if !has_cli => ("gh", GH_INSTALL_URL),
        RemoteType::AzureDevOps if !has_cli => ("az", AZ_INSTALL_URL),
        _ => return Ok(()),
    };
    bail!(
        "`--draft` needs `{}` to mark the pull request: {}\n\
         Install it, or push without `--draft` and mark the draft on the forge",
        cli,
        url
    )
}

/// Refuse to publish a hidden branch (`loom.hideBranchPattern`, spec 001):
/// the requested branch itself, or one it is stacked on and would push along.
fn refuse_hidden(info: &repo::RepoInfo, branch: &str, hide_pattern: &str) -> Result<()> {
    let hidden = hidden_downstack(info, branch, hide_pattern);
    if hidden.is_empty() {
        return Ok(());
    }
    let hint = "Rename it, or change `loom.hideBranchPattern` to publish it";
    if hidden.iter().any(|h| h == branch) {
        bail!(
            "Branch `{}` is hidden and is never pushed\n{}",
            branch,
            hint
        );
    }
    bail!(
        "Branch `{}` is stacked on hidden branch {}, which is never pushed\n{}",
        branch,
        backticked(&hidden),
        hint
    );
}

/// The hidden branches in `branch`'s downstack, itself included, bottom first.
fn hidden_downstack(info: &repo::RepoInfo, branch: &str, hide_pattern: &str) -> Vec<String> {
    graph::downstack(info, branch)
        .into_iter()
        .filter(|b| hidden::is_hidden(b, hide_pattern))
        .collect()
}

fn pick_branch(repo: &Repository, info: &repo::RepoInfo, hide_pattern: &str) -> Result<String> {
    let foreign = foreign::foreign_branches(repo);
    let items: Vec<String> = info
        .branches
        .iter()
        .filter(|b| !hidden::is_hidden(&b.name, hide_pattern) && !foreign.contains(&b.name))
        .map(|b| b.name.clone())
        .collect();
    msg::select(
        "Select branch to push",
        items,
        "re-run with: loom push <branch>",
    )
}

/// What a failed `git push` bails with.
const PUSH_FAILED: &str = "git push failed";

/// How a `git push` failed, read from git's per-ref status lines; each one
/// says [`PUSH_FAILED`]. Only a refused push is worth a force (Spec 011).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PushFailed {
    /// `[rejected]`: the lease, or a non-fast-forward.
    Refused,
    /// `[remote rejected]` or `[remote failure]`: the server took the push and
    /// declined it (a hook, a protected branch) or failed to report on it, so
    /// it was reached, credentials and all.
    ServerRejected,
    /// No ref status: git failed before any ref was settled — credentials or
    /// the network most often, but also a local `pre-push` hook.
    NoRefStatus,
}

impl std::fmt::Display for PushFailed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(PUSH_FAILED)
    }
}

impl std::error::Error for PushFailed {}

/// Classify a failed push by its stderr. The bracketed statuses are not
/// translated by git.
fn classify_push_failure(stderr: &str) -> PushFailed {
    let statuses: Vec<&str> = stderr
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix("! "))
        .collect();
    if statuses.iter().any(|s| s.starts_with("[rejected]")) {
        PushFailed::Refused
    } else if statuses
        .iter()
        .any(|s| s.starts_with("[remote rejected]") || s.starts_with("[remote failure]"))
    {
        PushFailed::ServerRejected
    } else {
        PushFailed::NoRefStatus
    }
}

/// Ask before a force push under `loom tui`, naming every branch it
/// overwrites: there `-f` is one key, while on the command line typing it is
/// the decision. A Gerrit review push never forces, so it is not asked about.
fn confirm_force(
    remote_type: &RemoteType,
    no_pr: bool,
    remote: &str,
    plan: &PushPlan,
) -> Result<()> {
    let branches = match remote_type {
        RemoteType::Gerrit if !no_pr => return Ok(()),
        RemoteType::Gerrit => vec![plan.requested()],
        _ => plan.branches(),
    };
    let prompt = format!(
        "Force-push {} to `{}`?\nOverwrites whatever the remote holds for {}",
        backticked(&branches),
        remote,
        if branches.len() == 1 { "it" } else { "them" }
    );
    if msg::confirm(&prompt, "")? {
        Ok(())
    } else {
        Err(msg::cancelled())
    }
}

/// The command that was run, for the hint to force: `--no-pr` and `--draft`
/// survive it (Spec 011), `--title` is left to the user to retype.
fn rerun_command(branch: &str, no_pr: bool, draft: bool) -> String {
    format!(
        "loom push {}{}{}",
        branch,
        if no_pr { " --no-pr" } else { "" },
        if draft { " --draft" } else { "" }
    )
}

/// Add the flag that gets past a refused push, or under `loom tui` the likely
/// cause of a push that failed outright. `rerun` is the command that was run.
///
/// A forge rebases a stacked branch for us when the pull request below it
/// lands, after which `--force-with-lease`/`--force-if-includes` refuse every
/// later push and nothing done locally helps; git's own "pull first" hint
/// only merges back content the branch already carries. Whether the force is
/// warranted is the user's call, so they have to type it, or under `loom tui`
/// ask for it the way the TUI says (`Hint::ForcePush`) and confirm it.
fn push_hint(err: anyhow::Error, branch: &str, rerun: &str, force: bool) -> anyhow::Error {
    use crate::core::ui;
    let failed = err.downcast_ref::<PushFailed>().copied();
    if failed == Some(PushFailed::Refused) && !force {
        let way = match ui::hint(ui::Hint::ForcePush) {
            Some(words) => words.to_string(),
            None => format!("push again with `{} -f`", rerun),
        };
        return anyhow!(
            "{}\nIf `{}` has diverged on the remote, {}",
            err,
            branch,
            way
        );
    }
    // Git may not prompt under the TUI (Spec 020).
    if ui::active() && failed == Some(PushFailed::NoRefStatus) {
        return anyhow!(
            "{}\nIf the remote needs credentials, run `loom push` in a terminal, \
             or set up a credential helper or ssh-agent",
            err
        );
    }
    err
}

/// Run a `git push …`, trace-log it, bail on failure, and return its stderr.
///
/// stderr carries the server's `remote:` messages — GitLab MR links, Gerrit
/// review URLs, GitHub "create a pull request" hints — so callers surface them
/// to the user via [`append_remote_urls`].
fn run_push_capture(workdir: &Path, args: &[&str]) -> Result<String> {
    let start = Instant::now();
    let mut command = process::command("git");
    command.current_dir(workdir).args(args);
    git::no_terminal_prompt_under_tui(&mut command);
    let output = command.output()?;

    let duration_ms = start.elapsed().as_millis();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    trace_log::log_command(
        "git",
        &args.join(" "),
        duration_ms,
        output.status.success(),
        &stderr,
    );

    if !output.status.success() {
        return Err(classify_push_failure(&stderr).into());
    }

    Ok(stderr)
}

/// The `http(s)` URLs on the server's `remote:` lines of a push's stderr.
fn remote_urls(stderr: &str) -> impl Iterator<Item = &str> {
    stderr.lines().filter_map(|line| {
        let url = line.strip_prefix("remote:")?.trim();
        (url.starts_with("http://") || url.starts_with("https://")).then_some(url)
    })
}

/// Append `remote:` URLs found in git push stderr to `message` as indented
/// continuation lines, leaving out those containing `skip`. A trailing `[tag]`
/// (Gerrit) is wrapped in backticks. Returns the URLs appended, tags dropped.
fn append_remote_urls(message: &mut String, stderr: &str, skip: Option<&str>) -> Vec<String> {
    let mut appended = Vec::new();
    for url in remote_urls(stderr).filter(|url| skip.is_none_or(|skip| !url.contains(skip))) {
        message.push('\n');
        match url.rfind('[').filter(|_| url.ends_with(']')) {
            Some(pos) => {
                let (before, tag) = url.split_at(pos);
                message.push_str(&format!("{}`{}`", before, tag));
                appended.push(before.trim_end().to_string());
            }
            None => {
                message.push_str(url);
                appended.push(url.to_string());
            }
        }
    }
    appended
}

/// Whether a forge CLI answers `--version`; traced like any command.
fn cli_available(name: &str, mut cmd: Command) -> bool {
    let start = Instant::now();
    let available = cmd
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success());
    trace_log::log_command(
        name,
        "--version",
        start.elapsed().as_millis(),
        available,
        "",
    );
    available
}

/// Percent-encode a name for a URL, keeping `/` and the fork `owner:` prefix
/// so GitHub's `compare/<base>...<head>` path reads as written.
fn url_encode(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for byte in name.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' | b':' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{:02X}", byte)),
        }
    }
    out
}

/// GitHub's new-PR form for `head` (`owner:branch` in a fork) onto `base`.
/// It shows the open PR instead when there is one.
fn github_compare_url(repo: &str, base: &str, head: &str) -> String {
    format!(
        "https://github.com/{}/compare/{}...{}?expand=1",
        repo,
        url_encode(base),
        url_encode(head)
    )
}

/// Azure DevOps' new-PR form, or `None` when the remote URL did not give the
/// project and repository; those two are copied as the URL encodes them.
fn azure_create_pr_url(azure: Option<&AzureRemote>, source: &str, target: &str) -> Option<String> {
    let azure = azure?;
    Some(format!(
        "{}/{}/_git/{}/pullrequestcreate?sourceRef={}&targetRef={}",
        azure.org_url,
        azure.project.as_ref()?,
        azure.repository.as_ref()?,
        url_encode(source),
        url_encode(target)
    ))
}

/// The merge request links GitLab prints on a push: the branch's MR, or the
/// form to create one when it has none.
#[derive(Debug, Default, PartialEq, Eq)]
struct GitlabMrLinks {
    view: Option<String>,
    create: Option<String>,
}

fn gitlab_mr_links(stderr: &str) -> GitlabMrLinks {
    let mut links = GitlabMrLinks::default();
    for url in remote_urls(stderr) {
        if url.contains("/merge_requests/new") {
            links.create.get_or_insert_with(|| url.to_string());
        } else if url.contains("/merge_requests/") {
            links.view.get_or_insert_with(|| url.to_string());
        }
    }
    links
}

/// Flags that let a push overwrite the remote branch.
///
/// `--force` is what the user asked for explicitly; otherwise use the safe
/// pair that refuses to overwrite commits we haven't seen.
fn force_args(force: bool) -> &'static [&'static str] {
    if force {
        &["--force"]
    } else {
        &["--force-with-lease", "--force-if-includes"]
    }
}

/// Push `branches` to `remote` in one go (one lease check, one round trip)
/// and return the server's stderr for [`append_remote_urls`]. A stack goes
/// out atomically: a lease refused on one branch leaves the others untouched.
fn git_push(workdir: &Path, remote: &str, branches: &[&str], force: bool) -> Result<String> {
    run_push_capture(workdir, &push_args(remote, branches, force))
}

/// The `git push` argv for the plan's branches. A stack carries `--atomic`,
/// which is what makes a refused lease leave every branch untouched.
fn push_args<'a>(remote: &'a str, branches: &[&'a str], force: bool) -> Vec<&'a str> {
    let mut args = vec!["push"];
    args.extend_from_slice(force_args(force));
    if branches.len() > 1 {
        args.push("--atomic");
    }
    args.extend_from_slice(&["-u", remote]);
    args.extend_from_slice(branches);
    args
}

/// The commits a PR from `branch` onto `base` contains, oldest first.
///
/// Usually the branch's own commits; when the base is further down — a fork's
/// trunk-targeted PR, or a layer dropped because its remote branch is gone —
/// the range spans the branches in between, and so must the description.
fn commits_in_pr(info: &repo::RepoInfo, branch: &str, base: &str) -> Vec<git2::Oid> {
    let chain = graph::downstack(info, branch);
    let from = chain
        .iter()
        .position(|name| name == base)
        .map_or(0, |i| i + 1);
    chain[from..]
        .iter()
        .flat_map(|name| {
            let mut oids = graph::commits_in_branch(info, name);
            oids.reverse();
            oids
        })
        .collect()
}

/// Collect the commits a PR contains, oldest first, as `(subject, body)`
/// pairs where `body` is everything after the subject paragraph, without
/// Change-Id trailers (may be empty).
fn gather_branch_commits(
    repo: &Repository,
    info: &repo::RepoInfo,
    branch_name: &str,
    base: &str,
) -> Result<Vec<(String, String)>> {
    let oids = commits_in_pr(info, branch_name, base);
    oids.iter()
        .map(|oid| {
            let commit = repo.find_commit(*oid)?;
            let subject = repo::commit_subject(&commit);
            // Strip the whole message: git never reads the first paragraph as
            // trailers, so `commit.body()` alone would keep a Change-Id that
            // directly follows the subject.
            let message = changeid::strip(&String::from_utf8_lossy(commit.message_bytes()));
            let body = message
                .split_once("\n\n")
                .map_or("", |(_, body)| body.trim())
                .to_string();
            Ok((subject, body))
        })
        .collect()
}

/// Build a PR title and description from the commits the PR contains: a lone
/// commit gives subject and body; several, or a `title` given, get their
/// messages concatenated oldest first, under `title` or one asked for. `None`
/// when a title is needed and `can_ask` is false (agent mode: the push is
/// already done, so this is no `needs_input`, Spec 019).
fn pr_title_and_description(
    repo: &Repository,
    info: &repo::RepoInfo,
    branch_name: &str,
    base: &str,
    title: Option<&str>,
    can_ask: bool,
) -> Result<Option<(String, String)>> {
    let commits = gather_branch_commits(repo, info, branch_name, base)?;

    if commits.is_empty() {
        let title = title.unwrap_or(branch_name);
        return Ok(Some((title.to_string(), String::new())));
    }

    if commits.len() == 1 && title.is_none() {
        let (subject, body) = &commits[0];
        return Ok(Some((subject.clone(), body.clone())));
    }

    let title = match title {
        Some(title) => title.to_string(),
        None if !can_ask => return Ok(None),
        None => msg::input(
            &format!("PR title for `{}`", branch_name),
            "unreachable: agent mode never asks for a PR title",
            |s| {
                if s.is_empty() {
                    Err("Title cannot be empty")
                } else {
                    Ok(())
                }
            },
        )?,
    };

    let description = commits
        .iter()
        .map(|(subject, body)| {
            if body.is_empty() {
                subject.clone()
            } else {
                format!("{}\n\n{}", subject, body)
            }
        })
        .collect::<Vec<_>>()
        .join("\n\n---\n\n");

    Ok(Some((title, description)))
}

/// Push every branch in the plan and report what went out, with the links the
/// server printed.
fn push_plain(
    workdir: &Path,
    remote: &str,
    plan: &PushPlan,
    force: bool,
    report: &mut PushReport,
) -> Result<()> {
    push_plan(workdir, remote, plan, force, None, report)
}

/// Push every branch in the plan and report what went out, with the links the
/// server printed except those containing `pr_form`: a forge that reports its
/// own `PR created`/`PR updated` lines drops its new-PR hint that way, when it
/// can build that form itself.
fn push_plan(
    workdir: &Path,
    remote: &str,
    plan: &PushPlan,
    force: bool,
    pr_form: Option<&str>,
    report: &mut PushReport,
) -> Result<()> {
    let stderr = git_push(workdir, remote, &plan.refspecs(), force)?;
    let mut message = pushed_message(remote, plan);
    let links = append_remote_urls(&mut message, &stderr, pr_form);
    msg::success(&message);
    report_not_pushed(plan);
    report.pushed(plan, links);
    Ok(())
}

/// A pull request as `gh` reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct GhPr {
    number: u64,
    url: String,
    /// The branch the PR merges into.
    base: String,
    draft: bool,
}

/// The PR number at the end of a GitHub PR URL.
fn pr_number_from_url(url: &str) -> Option<u64> {
    url.trim().rsplit('/').next()?.parse().ok()
}

/// Pick our PR out of the `gh pr list --json
/// number,url,baseRefName,isDraft,headRepositoryOwner` output.
///
/// `gh pr list --head` matches the branch name across every fork of the
/// repository, so the PR whose head lives in `head_owner`'s repository is the
/// one; with no known owner the first match is taken.
fn parse_gh_pr_list(json: &str, head_owner: Option<&str>) -> Option<GhPr> {
    let prs: serde_json::Value = serde_json::from_str(json.trim()).ok()?;
    let pr = prs.as_array()?.iter().find(|pr| {
        let Some(owner) = head_owner else {
            return true;
        };
        pr.get("headRepositoryOwner")
            .and_then(|o| o.get("login"))
            .and_then(|l| l.as_str())
            .is_some_and(|login| login.eq_ignore_ascii_case(owner))
    })?;
    Some(GhPr {
        number: pr.get("number")?.as_u64()?,
        url: pr.get("url")?.as_str()?.to_string(),
        base: pr.get("baseRefName")?.as_str()?.to_string(),
        draft: pr.get("isDraft").and_then(|d| d.as_bool()).unwrap_or(false),
    })
}

/// Find the open GitHub PR for `branch` whose head is in `head_owner`'s
/// repository, if any.
fn find_existing_github_pr(
    gh: &Gh,
    gh_repo: &str,
    branch: &str,
    head_owner: Option<&str>,
) -> Option<GhPr> {
    let stdout = run_gh(
        gh,
        &[
            "pr",
            "list",
            "--head",
            branch,
            "--repo",
            gh_repo,
            "--json",
            "number,url,baseRefName,isDraft,headRepositoryOwner",
            "--limit",
            "30",
        ],
        None,
    )?;
    parse_gh_pr_list(&stdout, head_owner)
}

/// Create a PR without opening the browser; returns it when `gh` succeeded.
fn create_github_pr(
    gh: &Gh,
    gh_repo: &str,
    head: &str,
    base: &str,
    title: &str,
    body: &str,
    draft: bool,
) -> Option<GhPr> {
    let mut args = vec![
        "pr", "create", "--head", head, "--base", base, "--repo", gh_repo, "--title", title,
        "--body", body,
    ];
    if draft {
        args.push("--draft");
    }
    let stdout = run_gh(gh, &args, None)?;
    let url = stdout.lines().rev().find(|l| l.contains("/pull/"))?.trim();
    Some(GhPr {
        number: pr_number_from_url(url)?,
        url: url.to_string(),
        base: base.to_string(),
        draft,
    })
}

/// Point an existing PR at a different base branch.
fn retarget_github_pr(gh: &Gh, gh_repo: &str, number: u64, base: &str) -> bool {
    let number = number.to_string();
    run_gh(
        gh,
        &["pr", "edit", &number, "--repo", gh_repo, "--base", base],
        None,
    )
    .is_some()
}

/// Convert an existing PR to a draft for `--draft`, unless it is one already;
/// true when it is a draft now because of this call. A failure is warned
/// about: the push is done and the PR is in place.
fn mark_github_pr_draft(gh: &Gh, gh_repo: &str, pr: &GhPr) -> bool {
    if pr.draft {
        return false;
    }
    let number = pr.number.to_string();
    let marked = run_gh(
        gh,
        &["pr", "ready", "--undo", &number, "--repo", gh_repo],
        None,
    )
    .is_some();
    if !marked {
        msg::warn(&draft_failed_message(&pr.url));
    }
    marked
}

fn draft_failed_message(url: &str) -> String {
    format!("Could not mark {} as draft — see `loom trace`", url)
}

/// How the chain of PRs relates to GitHub's Stack objects.
#[derive(Debug, PartialEq, Eq)]
enum StackAction {
    /// No PR is in a stack yet: create one from the whole chain.
    Create,
    /// The bottom PRs are already in `stack`; append the rest, from index `from`.
    Extend { stack: u64, from: usize },
    /// Every PR is already in `stack`.
    Complete { stack: u64 },
    /// The chain spans several stacks, or a lower PR was unstacked: leave it.
    Conflict,
}

/// Decide what to do from each PR's stack membership, bottom to top.
fn plan_stack_registration(memberships: &[Option<u64>]) -> StackAction {
    let Some(Some(stack)) = memberships.first() else {
        return if memberships.iter().all(Option::is_none) {
            StackAction::Create
        } else {
            StackAction::Conflict
        };
    };
    let from = memberships
        .iter()
        .position(|m| *m != Some(*stack))
        .unwrap_or(memberships.len());
    if from == memberships.len() {
        StackAction::Complete { stack: *stack }
    } else if memberships[from..].iter().all(Option::is_none) {
        StackAction::Extend {
            stack: *stack,
            from,
        }
    } else {
        StackAction::Conflict
    }
}

/// The `stack.number` of a PR resource, `Some(None)` when it is in no stack,
/// `None` when the lookup failed.
fn github_pr_stack(gh: &Gh, gh_repo: &str, number: u64) -> Option<Option<u64>> {
    let path = format!("repos/{}/pulls/{}", gh_repo, number);
    let stdout = run_gh(gh, &["api", &path, "--jq", ".stack"], None)?;
    Some(parse_stack_number(&stdout))
}

/// Parse the `.stack` object of a PR resource into its stack number.
fn parse_stack_number(json: &str) -> Option<u64> {
    let value: serde_json::Value = serde_json::from_str(json.trim()).ok()?;
    value.get("number")?.as_u64()
}

/// Whether PR `number` tops the stack resource `json` (`GET
/// repos/{repo}/stacks/{n}`): no other open member is based on its head
/// branch. `None` when the resource does not list it.
fn is_stack_top(json: &str, number: u64) -> Option<bool> {
    let value: serde_json::Value = serde_json::from_str(json.trim()).ok()?;
    let prs = value.get("pull_requests")?.as_array()?;
    let number_of = |pr: &serde_json::Value| pr.get("number").and_then(|n| n.as_u64());
    let head = prs
        .iter()
        .find(|pr| number_of(pr) == Some(number))?
        .pointer("/head/ref")?
        .as_str()?;
    Some(!prs.iter().any(|pr| {
        number_of(pr) != Some(number)
            && pr.get("state").and_then(|s| s.as_str()) != Some("closed")
            && pr.pointer("/base/ref").and_then(|r| r.as_str()) == Some(head)
    }))
}

/// Why a stack whose top is to be foreign PR `number` is left alone: `top`
/// is [`is_stack_top`] of stack `stack`, `None` when it could not be read.
fn not_on_top_warning(top: Option<bool>, stack: u64, number: u64) -> Option<String> {
    match top {
        Some(true) => None,
        Some(false) => Some(format!(
            "Stack #{stack} has PRs above #{number} — left as it is\n\
             Fix the stack on GitHub or with `gh stack`"
        )),
        None => Some(UNREAD_STACK_WARNING.to_string()),
    }
}

/// A stack membership or shape loom could not read: never taken for one (Spec 011).
const UNREAD_STACK_WARNING: &str = "Could not read the GitHub stack of these PRs — left as they are\n\
     Stacked pull requests may be unavailable on this host — see `loom trace`\n\
     Link them on GitHub, or with `gh extension install github/gh-stack`";

/// Body for the Stacks API: PR numbers ordered bottom to top.
fn stack_request_body(numbers: &[u64]) -> String {
    serde_json::json!({ "pull_requests": numbers }).to_string()
}

/// The PR numbers a GitHub Stack can link, bottom to top: the run of layers
/// from the bottom that all have a PR and each target the layer below. The
/// Stacks API requires every PR's base to be the previous PR's head, so a
/// layer skipped in between (an upstack branch that was already in sync)
/// ends the run.
fn stack_pr_numbers(chain: &[(Layer, Option<u64>)]) -> Vec<u64> {
    let mut numbers = Vec::new();
    for (i, (layer, number)) in chain.iter().enumerate() {
        let Some(number) = number else { break };
        if i > 0 && layer.base != chain[i - 1].0.branch {
            break;
        }
        numbers.push(*number);
    }
    numbers
}

/// The notice for a new stack that links a colleague's PR: the foreign
/// branch's PR heads the chain and was in no stack (Spec 025).
fn foreign_link_notice(action: &StackAction, foreign: Option<(&str, u64)>) -> Option<String> {
    let (name, number) = foreign?;
    matches!(action, StackAction::Create).then(|| {
        format!(
            "Linked `{}`'s PR #{} into the new stack (it is a colleague's PR)",
            name, number
        )
    })
}

/// The open PR of the foreign branch the plan is stacked on, with its remote
/// branch: the base the bottom layer's PR targets. Refused in a fork setup,
/// where GitHub links no stack, and without an open PR.
fn foreign_base_pr(
    ctx: &PrContext,
    base: &ForeignBase,
    target: Option<&(&str, String)>,
) -> Result<(String, GhPr)> {
    let theirs = base
        .remote
        .as_ref()
        .expect("refuse_foreign_base checked the remote branch");
    let Some((target_remote, target_repo)) = target else {
        bail!(
            "Could not determine target repository for PR creation\n\
             Run `gh repo set-default` to select a default remote repository"
        );
    };
    if *target_remote != ctx.remote {
        bail!(
            "Cannot create a PR stacked on foreign branch `{}`\n\
             Stacked pull requests are not supported across forks\n\
             Push without PRs (`--no-pr`)",
            base.name
        );
    }
    // A PR of the same branch name in the PR repository is someone else's.
    if extract_gh_repo(ctx.repo, &theirs.remote).as_ref() != Some(target_repo) {
        bail!(
            "Cannot create a PR stacked on foreign branch `{}`\n\
             Its remote branch is not on `{}`\n\
             Push without PRs (`--no-pr`)",
            base.name,
            target_repo
        );
    }
    let gh = Gh::new(ctx.workdir, Some(target_repo));
    let owner = target_repo.split('/').next();
    match find_existing_github_pr(&gh, target_repo, &theirs.branch, owner) {
        Some(pr) => Ok((theirs.branch.clone(), pr)),
        None => bail!(
            "Foreign branch `{}` has no open PR on `{}`\n\
             A PR stacked on it needs one to target\n\
             Push without a PR (`--no-pr`)",
            base.name,
            target_repo
        ),
    }
}

/// Link the chain of PRs (bottom to top) into a GitHub Stack.
///
/// Nothing is remembered locally: the stack membership of each PR is read
/// back through the API on every push and reconciled.
fn register_github_stack(
    gh: &Gh,
    gh_repo: &str,
    numbers: &[u64],
    foreign: Option<(&str, u64)>,
    report: &mut PushReport,
) {
    let memberships: Option<Vec<Option<u64>>> = numbers
        .iter()
        .map(|n| github_pr_stack(gh, gh_repo, *n))
        .collect();
    let Some(memberships) = memberships else {
        msg::warn(UNREAD_STACK_WARNING);
        return;
    };

    let action = plan_stack_registration(&memberships);
    // The Stacks API appends onto the top: a colleague's stack with PRs above
    // theirs is theirs to arrange (Spec 025).
    if let StackAction::Extend { stack, from } = action
        && foreign.is_some()
    {
        let path = format!("repos/{}/stacks/{}", gh_repo, stack);
        let top = run_gh(gh, &["api", &path], None)
            .and_then(|json| is_stack_top(&json, numbers[from - 1]));
        if let Some(warning) = not_on_top_warning(top, stack, numbers[from - 1]) {
            msg::warn(&warning);
            return;
        }
    }
    let notice = foreign_link_notice(&action, foreign);
    // `added`: the PRs the request links, which the report counts.
    let (path, added, verb) = match action {
        StackAction::Create => (format!("repos/{}/stacks", gh_repo), numbers, "registered"),
        StackAction::Extend { stack, from } => (
            format!("repos/{}/stacks/{}/add", gh_repo, stack),
            &numbers[from..],
            "extended",
        ),
        StackAction::Complete { stack } => {
            report.stack = Some(stack);
            msg::success(&format!(
                "Stack #{} already links these {} PRs",
                stack,
                numbers.len()
            ));
            return;
        }
        StackAction::Conflict => {
            msg::warn(
                "These PRs belong to different GitHub stacks — left as they are\n\
                 Fix the stack on GitHub or with `gh stack`",
            );
            return;
        }
    };

    match run_gh(
        gh,
        &["api", "--method", "POST", &path, "--input", "-"],
        Some(&stack_request_body(added)),
    ) {
        Some(stdout) => {
            report.stack = parse_stack_number(&stdout);
            let stack = match report.stack {
                Some(n) => format!("Stack #{}", n),
                None => "Stack".to_string(),
            };
            msg::success(&format!(
                "{} {} with {} PR{}",
                stack,
                verb,
                added.len(),
                if added.len() == 1 { "" } else { "s" }
            ));
            if let Some(notice) = notice {
                msg::warn(&notice);
            }
        }
        None => msg::warn(
            "Could not register the GitHub stack (the PR bases are set)\n\
             Stacked pull requests may be unavailable on this host — see `loom trace`\n\
             Link them on GitHub, or with `gh extension install github/gh-stack`",
        ),
    }
}

/// Push to GitHub: push the plan's branches, then look after their PRs.
///
/// For each layer, bottom to top: an existing PR is retargeted if its base is
/// wrong and reported; a missing one is created directly, so a stack can be
/// registered in the same run. Re-published upstack branches never get a PR
/// created. Nothing opens a browser: the URLs are printed. Without `gh` the
/// lone branch gets GitHub's new-PR form instead; a stack never gets here
/// (`refuse_unsupported_stack`).
///
/// In a fork workflow the PR is based on the integration branch's remote with
/// its head on the push remote; GitHub cannot stack PRs across forks, so
/// there every PR targets the upstream branch. Pushing the upstream target
/// branch itself skips PRs and falls back to a plain push.
fn push_github(ctx: &PrContext, has_gh: bool, report: &mut PushReport) -> Result<()> {
    let PrContext {
        repo,
        workdir,
        remote,
        plan,
        info,
        force,
        ..
    } = *ctx;
    if plan.requested() == plan.target_branch {
        return push_plain(workdir, remote, plan, force, report);
    }

    // Fork workflow: the upstream branch's remote is the PR base, the push
    // remote holds the head. Non-fork: both are the same.
    let integration_remote = &info.upstream.remote;
    let target = extract_gh_repo(repo, integration_remote)
        .map(|r| (integration_remote.as_str(), r))
        // Integration remote missing, or `.` for a local upstream: fall back
        // to the push remote.
        .or_else(|| extract_gh_repo(repo, remote).map(|r| (remote, r)));
    // The form is built on github.com only; an Enterprise host or SSH alias
    // keeps the server's own links instead.
    let form_repo = target
        .as_ref()
        .filter(|(r, _)| on_github_com(repo, r))
        .map(|(_, r)| r);
    // Stacked on a foreign branch: its open PR is the base, looked up before
    // anything is pushed (Spec 025). `refuse_unsupported_stack` made sure of `gh`.
    let foreign_pr = match &plan.foreign_base {
        Some(base) if has_gh => Some(foreign_base_pr(ctx, base, target.as_ref())?),
        _ => None,
    };
    push_plan(
        workdir,
        remote,
        plan,
        force,
        form_repo.and(Some("/pull/new/")),
        report,
    )?;

    let is_fork = target.as_ref().is_some_and(|(r, _)| *r != remote);
    // Owner of the repository the branches land in; PR lookups are pinned to
    // it because `gh pr list --head` matches the branch name across forks.
    let head_owner =
        extract_gh_repo(repo, remote).and_then(|r| r.split('/').next().map(str::to_string));
    // In fork workflow, --head needs "fork-owner:branch" prefix
    let head_for = |branch: &str| match (&head_owner, is_fork) {
        (Some(owner), true) => format!("{}:{}", owner, branch),
        _ => branch.to_string(),
    };
    let create_url = |layer: &Layer| {
        form_repo.map(|r| github_compare_url(r, &layer.base, &head_for(&layer.branch)))
    };

    if !has_gh {
        let layer = plan.layers.last().expect("a plan has at least one layer");
        report.pr_not_created(
            layer,
            &missing_cli_reason("gh"),
            create_url(layer).as_deref(),
            Some(&install_hint("gh", GH_INSTALL_URL)),
        );
        return Ok(());
    }

    let pr_target_repo: &str = &target
        .as_ref()
        .ok_or_else(|| {
            anyhow!(
                "Could not determine target repository for PR creation\n\
                 Run `gh repo set-default` to select a default remote repository"
            )
        })?
        .1;
    let gh = Gh::new(workdir, extract_gh_repo(repo, remote).as_deref());

    let mut layers: Vec<(Layer, bool)> = plan
        .pr_layers()
        .map(|(l, republish)| (l.clone(), republish))
        .collect();
    if is_fork && layers.iter().any(|(l, _)| l.base != plan.target_branch) {
        msg::warn(&format!(
            "Stacked pull requests are not supported across forks — PRs target `{}`",
            plan.target_branch
        ));
        for (layer, _) in &mut layers {
            layer.base = plan.target_branch.clone();
        }
    }
    // Only a same-repo chain can be registered.
    let register = (plan.is_chain() || foreign_pr.is_some()) && !is_fork;

    // Each layer with its PR number, bottom to top, for the stack registration.
    // A foreign base heads it: its PR is the bottom of the stack.
    let mut chain: Vec<(Layer, Option<u64>)> = foreign_pr
        .iter()
        .map(|(base, pr)| {
            (
                Layer {
                    branch: base.clone(),
                    base: String::new(),
                },
                Some(pr.number),
            )
        })
        .collect();
    for (layer, republish) in &layers {
        let draft = ctx.draft_for(layer);
        let pr = match find_existing_github_pr(
            &gh,
            pr_target_repo,
            &layer.branch,
            head_owner.as_deref(),
        ) {
            Some(pr) => {
                let retargeted = pr.base != layer.base
                    && retarget_github_pr(&gh, pr_target_repo, pr.number, &layer.base);
                // A separate call: the draft is asked for whatever became of
                // the base.
                let marked = draft && mark_github_pr_draft(&gh, pr_target_repo, &pr);
                if retargeted || pr.base == layer.base {
                    report.pr(layer, PrState::Updated, Some(&pr.url), retargeted, marked);
                    Some(pr)
                } else {
                    let reason = format!(
                        "Could not retarget {} to `{}` — see `loom trace`",
                        pr.url, layer.base
                    );
                    msg::warn(&reason);
                    if marked {
                        msg::success("Marked as draft");
                    }
                    report.prs.push(PrReport {
                        branch: layer.branch.clone(),
                        base: pr.base.clone(),
                        state: PrState::Updated,
                        url: Some(pr.url.clone()),
                        retargeted: false,
                        draft: marked,
                        reason: Some(reason),
                        create_url: None,
                        hint: None,
                    });
                    // Its base on the server is not the layer below, so the
                    // stack run has to end here rather than be registered
                    // over a chain GitHub will reject.
                    None
                }
            }
            None if *republish => None,
            None => match ctx.title_and_description(layer)? {
                None => {
                    report.pr_not_created(
                        layer,
                        UNTITLED_REASON,
                        create_url(layer).as_deref(),
                        Some(&title_hint(&layer.branch)),
                    );
                    None
                }
                Some((title, body)) => {
                    let pr = create_github_pr(
                        &gh,
                        pr_target_repo,
                        &head_for(&layer.branch),
                        &layer.base,
                        &title,
                        &body,
                        draft,
                    );
                    match &pr {
                        Some(pr) => report.pr(layer, PrState::Created, Some(&pr.url), false, draft),
                        None => report.pr_not_created(
                            layer,
                            "`gh pr create` failed — see `loom trace`",
                            create_url(layer).as_deref(),
                            None,
                        ),
                    }
                    pr
                }
            },
        };
        chain.push((layer.clone(), pr.map(|pr| pr.number)));
    }

    let numbers = stack_pr_numbers(&chain);
    if register && numbers.len() >= 2 {
        let foreign = plan
            .foreign_base
            .as_ref()
            .zip(foreign_pr.as_ref())
            .map(|(base, (_, pr))| (base.name.as_str(), pr.number));
        register_github_stack(&gh, pr_target_repo, &numbers, foreign, report);
    }

    Ok(())
}

/// One layer's GitLab push, done: what the server printed for it.
struct GitlabPush<'a> {
    layer: &'a Layer,
    republish: bool,
    /// `merge_request.draft` was passed, so its MR is a draft.
    draft: bool,
    stderr: String,
}

/// Push to GitLab: push each branch with `merge_request.create` push options
/// so GitLab creates or updates a merge request, then report each MR from the
/// link GitLab prints. Re-published upstack layers carry only the target
/// option, updating an existing MR without creating one. `--draft` adds
/// `merge_request.draft` to the named branch's push, which marks its MR a
/// draft whether the push creates it or not.
///
/// Push options apply to the whole push and each layer targets a different
/// branch, so layers go out one push at a time, bottom first. GitLab prints the
/// same link for a new MR and an existing one, so a branch that was not on the
/// remote before reads as created. A layer the push leaves unchanged gets no
/// line: the server prints nothing for it. Pushing the upstream target branch
/// itself falls back to a plain push.
fn push_gitlab(ctx: &PrContext, report: &mut PushReport) -> Result<()> {
    let PrContext {
        workdir,
        remote,
        plan,
        info,
        force,
        ..
    } = *ctx;
    if plan.requested() == plan.target_branch {
        return push_plain(workdir, remote, plan, force, report);
    }

    let mut pushed: Vec<GitlabPush> = Vec::new();
    for (layer, republish) in plan.pr_layers() {
        let target_opt = format!("merge_request.target={}", layer.base);
        let title_opt = ctx
            .title
            .filter(|_| layer.branch == plan.requested())
            .map(|title| format!("merge_request.title={}", title));
        let draft = ctx.draft_for(layer);
        let mut args = vec!["push"];
        args.extend_from_slice(force_args(force));
        if !republish {
            args.extend_from_slice(&["-o", "merge_request.create"]);
        }
        if let Some(title_opt) = &title_opt {
            args.extend_from_slice(&["-o", title_opt]);
        }
        if draft {
            args.extend_from_slice(&["-o", "merge_request.draft"]);
        }
        args.extend_from_slice(&["-o", &target_opt, "-u", remote, plan.refspec(&layer.branch)]);
        match run_push_capture(workdir, &args) {
            Ok(stderr) => pushed.push(GitlabPush {
                layer,
                republish,
                draft,
                stderr,
            }),
            Err(err) => {
                // The layers below are on the server already.
                if !pushed.is_empty() {
                    msg::success(&format!(
                        "Pushed {} to `{}`",
                        backticked(pushed.iter().map(|p| &p.layer.branch)),
                        remote
                    ));
                    report_gitlab_mrs(info, &pushed, report);
                }
                return Err(err);
            }
        }
    }
    msg::success(&pushed_message(remote, plan));
    report_not_pushed(plan);
    report.pushed(plan, []);
    report_gitlab_mrs(info, &pushed, report);
    Ok(())
}

/// Report the MR GitLab printed for each pushed layer; see [`push_gitlab`].
fn report_gitlab_mrs(info: &repo::RepoInfo, pushed: &[GitlabPush], report: &mut PushReport) {
    for push in pushed {
        let layer = push.layer;
        let links = gitlab_mr_links(&push.stderr);
        if let Some(url) = links.view {
            let existed = matches!(
                remote_status(info, &layer.branch),
                Some(RemoteStatus::Different | RemoteStatus::Synced)
            );
            let state = if existed {
                PrState::Updated
            } else {
                PrState::Created
            };
            report.pr(layer, state, Some(&url), false, push.draft);
        } else if let Some(url) = links.create.filter(|_| !push.republish) {
            report.pr_not_created(layer, "GitLab did not create it", Some(&url), None);
        }
    }
}

/// Azure DevOps coordinates parsed from a git remote URL.
struct AzureRemote {
    /// Organization URL, e.g. `https://dev.azure.com/<org>`.
    org_url: String,
    /// Team project name, when it can be read from the URL.
    project: Option<String>,
    /// Repository name, when it can be read from the URL.
    repository: Option<String>,
}

/// Extract the Azure DevOps organization URL, project, and repository from a
/// `dev.azure.com` HTTPS or SSH remote URL. `None` when the URL is
/// unrecognised.
///
/// The project matters because `az repos pr create` only auto-detects it for
/// the HTTPS form; an SSH remote needs it passed via `--project`.
fn extract_azure_remote(repo: &Repository, remote: &str) -> Option<AzureRemote> {
    let remote = repo.find_remote(remote).ok()?;
    let url = remote.url().ok()?;

    let opt = |s: &str| (!s.is_empty()).then(|| s.to_string());

    // Repository is the segment after `_git` (HTTPS form), or the last segment
    // when there is no `_git` marker (SSH form: `<org>/<project>/<repo>`).
    let repository = |parts: &[&str]| {
        parts
            .iter()
            .position(|p| *p == "_git")
            .and_then(|i| parts.get(i + 1))
            .or_else(|| parts.get(2))
            .and_then(|r| opt(r.trim_end_matches(".git")))
    };

    let split_org_project = |rest: &str| {
        let parts: Vec<&str> = rest.split('/').collect();
        let org = opt(parts.first()?)?;
        let project = parts.get(1).and_then(|p| opt(p));
        Some((org, project, repository(&parts)))
    };

    if let Some(rest) = url.strip_prefix("https://dev.azure.com/") {
        let (org, project, repository) = split_org_project(rest)?;
        return Some(AzureRemote {
            org_url: format!("https://dev.azure.com/{}", org),
            project,
            repository,
        });
    }

    if let Some(rest) = url.strip_prefix("git@ssh.dev.azure.com:v3/") {
        let (org, project, repository) = split_org_project(rest)?;
        return Some(AzureRemote {
            org_url: format!("https://dev.azure.com/{}", org),
            project,
            repository,
        });
    }

    None
}

/// `az` arguments locating the repository: `--org` (plus `--project` and
/// `--repository`, which az stops auto-detecting once the org is explicit)
/// when the remote URL could be parsed, `--detect` otherwise.
fn azure_location_args(azure: Option<&AzureRemote>) -> Vec<&str> {
    let Some(azure) = azure else {
        return vec!["--detect"];
    };
    let mut args = vec!["--org", azure.org_url.as_str()];
    if let Some(project) = &azure.project {
        args.extend(["--project", project.as_str()]);
    }
    if let Some(repository) = &azure.repository {
        args.extend(["--repository", repository.as_str()]);
    }
    args
}

/// Build a `Command` for the Azure CLI.
///
/// On Windows `az` usually ships as `az.cmd`/`az.bat`, which `CreateProcess`
/// cannot start directly. Naming the script explicitly lets std run it via
/// `cmd.exe` with every argument escaped, where a hand-rolled `cmd /C az`
/// would let cmd expand `%VAR%` and reparse quotes inside PR titles.
fn az_command() -> Command {
    process::command(az_program())
}

fn az_program() -> &'static str {
    static PROGRAM: OnceLock<&'static str> = OnceLock::new();
    PROGRAM.get_or_init(|| {
        if !cfg!(windows) {
            return "az";
        }
        ["az.cmd", "az.bat"]
            .into_iter()
            .find(|name| on_path(name))
            .unwrap_or("az")
    })
}

/// True when some `PATH` directory holds `file`.
fn on_path(file: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join(file).is_file()))
}

/// Push to Azure DevOps: push the plan's branches, then look after their PRs.
///
/// An existing PR is reported as is (`az repos pr update` cannot change its
/// target); a missing one is created with `az repos pr create` and its URL
/// printed. Without `az` the branch gets Azure's new-PR form instead. A stacked
/// branch never reaches here — see [`refuse_unsupported_stack`].
fn push_azure(ctx: &PrContext, has_az: bool, report: &mut PushReport) -> Result<()> {
    let PrContext {
        repo,
        workdir,
        remote,
        plan,
        force,
        ..
    } = *ctx;
    // Extract the org URL so we can pass --org explicitly rather than relying
    // on --detect, which produces a misleading "need to login" error when it
    // fails to infer the organisation from the remote URL.
    let azure = extract_azure_remote(repo, remote);
    let create_url =
        |layer: &Layer| azure_create_pr_url(azure.as_ref(), &layer.branch, &layer.base);
    let own_form = create_url(plan.layers.last().expect("a plan has at least one layer")).is_some();
    push_plan(
        workdir,
        remote,
        plan,
        force,
        own_form.then_some("pullrequestcreate"),
        report,
    )?;

    if !has_az {
        let layer = plan.layers.last().expect("a plan has at least one layer");
        report.pr_not_created(
            layer,
            &missing_cli_reason("az"),
            create_url(layer).as_deref(),
            Some(&install_hint("az", AZ_INSTALL_URL)),
        );
        return Ok(());
    }

    for (layer, republish) in plan.pr_layers() {
        let draft = ctx.draft_for(layer);
        if let Some(pr) = find_existing_azure_pr(workdir, &layer.branch, azure.as_ref()) {
            let marked = draft && mark_azure_pr_draft(workdir, &pr, azure.as_ref());
            report.pr(layer, PrState::Updated, Some(&pr.url), false, marked);
            continue;
        }
        if republish {
            continue;
        }

        let Some((title, description)) = ctx.title_and_description(layer)? else {
            report.pr_not_created(
                layer,
                UNTITLED_REASON,
                create_url(layer).as_deref(),
                Some(&title_hint(&layer.branch)),
            );
            continue;
        };
        create_azure_pr(
            workdir,
            layer,
            &title,
            &description,
            draft,
            azure.as_ref(),
            report,
        )?;
    }

    Ok(())
}

/// Run `az` with `args` in `workdir`, trace-log it, and return stdout on
/// success; a failure yields `None`, its stderr in the trace.
fn run_az(workdir: &Path, args: &[&str]) -> Option<String> {
    let start = Instant::now();
    let output = az_command().current_dir(workdir).args(args).output().ok()?;
    trace_log::log_command(
        "az",
        &args.join(" "),
        start.elapsed().as_millis(),
        output.status.success(),
        &String::from_utf8_lossy(&output.stderr),
    );
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Run `az repos pr create` for one layer and print the new PR's URL.
fn create_azure_pr(
    workdir: &Path,
    layer: &Layer,
    title: &str,
    description: &str,
    draft: bool,
    azure: Option<&AzureRemote>,
    report: &mut PushReport,
) -> Result<()> {
    // Write description to a temp file and pass `--description @<path>` to az,
    // so lines that start with `-` (e.g. `---` separators) are never taken
    // for options.
    let mut desc_file = tempfile::Builder::new()
        .suffix(".txt")
        .tempfile()
        .context("Failed to create temp file for PR description")?;
    write!(desc_file, "{}", description).context("Failed to write PR description")?;
    let desc_path = desc_file.path().to_string_lossy().into_owned();
    let desc_arg = format!("@{}", desc_path);

    let mut args: Vec<&str> = vec![
        "repos",
        "pr",
        "create",
        "--output",
        "json",
        "--source-branch",
        &layer.branch,
        "--target-branch",
        &layer.base,
        "--title",
        title,
    ];

    args.extend(azure_location_args(azure));

    if !description.is_empty() {
        args.push("--description");
        args.push(&desc_arg);
    }
    if draft {
        args.extend(["--draft", "true"]);
    }

    let Some(stdout) = run_az(workdir, &args) else {
        report.pr_not_created(
            layer,
            "`az repos pr create` failed — see `loom trace`",
            azure_create_pr_url(azure, &layer.branch, &layer.base).as_deref(),
            None,
        );
        return Ok(());
    };

    let url = serde_json::from_str::<serde_json::Value>(stdout.trim())
        .ok()
        .and_then(|pr| azure_pr_url(&pr));
    report.pr(layer, PrState::Created, url.as_deref(), false, draft);
    Ok(())
}

/// An existing Azure DevOps PR, as `az repos pr list` reports it.
#[derive(Debug, PartialEq, Eq)]
struct AzurePr {
    id: u64,
    url: String,
    draft: bool,
}

/// Read a PR from an `az repos pr list` entry, `None` when its URL cannot
/// be built.
fn parse_azure_pr(pr: &serde_json::Value) -> Option<AzurePr> {
    Some(AzurePr {
        id: pr["pullRequestId"].as_u64()?,
        url: azure_pr_url(pr)?,
        draft: pr["isDraft"].as_bool().unwrap_or(false),
    })
}

/// `az repos pr update` finds a PR by id alone: `--org` when the remote URL
/// gave it, `--detect` otherwise; it takes no project or repository.
fn azure_org_args(azure: Option<&AzureRemote>) -> Vec<&str> {
    match azure {
        Some(azure) => vec!["--org", azure.org_url.as_str()],
        None => vec!["--detect"],
    }
}

/// Convert an existing PR to a draft for `--draft`, unless it is one already;
/// true when it is a draft now because of this call. A failure is warned
/// about: the push is done and the PR is in place.
fn mark_azure_pr_draft(workdir: &Path, pr: &AzurePr, azure: Option<&AzureRemote>) -> bool {
    if pr.draft {
        return false;
    }
    let id = pr.id.to_string();
    let mut args = vec!["repos", "pr", "update", "--id", &id, "--draft", "true"];
    args.extend(azure_org_args(azure));
    let marked = run_az(workdir, &args).is_some();
    if !marked {
        msg::warn(&draft_failed_message(&pr.url));
    }
    marked
}

/// Browser URL of an Azure DevOps PR, built from its structured fields since
/// the API URL uses GUIDs and lacks the `/pullrequest/` path.
fn azure_pr_url(pr: &serde_json::Value) -> Option<String> {
    let repo_url = pr["repository"]["url"].as_str()?;
    let org = repo_url
        .strip_prefix("https://dev.azure.com/")?
        .split('/')
        .next()?;
    let project = pr["repository"]["project"]["name"].as_str()?;
    let repo = pr["repository"]["name"].as_str()?;
    let pr_id = pr["pullRequestId"].as_u64()?;

    Some(format!(
        "https://dev.azure.com/{org}/{project}/_git/{repo}/pullrequest/{pr_id}"
    ))
}

/// The existing Azure DevOps PR for the source branch, or `None` when there
/// is none or the check fails.
fn find_existing_azure_pr(
    workdir: &Path,
    branch: &str,
    azure: Option<&AzureRemote>,
) -> Option<AzurePr> {
    let mut args = vec![
        "repos",
        "pr",
        "list",
        "--source-branch",
        branch,
        "--output",
        "json",
    ];
    args.extend(azure_location_args(azure));
    let stdout = run_az(workdir, &args)?;
    let prs: serde_json::Value = serde_json::from_str(stdout.trim()).ok()?;
    parse_azure_pr(prs.get(0)?)
}

/// Push to Gerrit without creating a review (plain force push). A branch not
/// already `wip/`-prefixed prompts first, since deleting a non-wip remote
/// branch later needs a Gerrit admin: push as-is, push as `wip/<branch>`, or
/// cancel.
fn push_gerrit_no_pr(
    workdir: &Path,
    remote: &str,
    branch: &str,
    force: bool,
    foreign: &ForeignRefs,
    report: &mut PushReport,
) -> Result<()> {
    if branch.starts_with("wip/") {
        let plan = checked_single(workdir, foreign, branch, remote)?;
        return push_plain(workdir, remote, &plan, force, report);
    }

    let opt_as_is = format!("Push as `{}` (admin required to delete it later)", branch);
    let opt_wip = format!("Push as `wip/{}` instead", branch);

    let choice = msg::select(
        &format!(
            "Branch `{}` is not prefixed with `wip/` — a Gerrit admin will be needed to delete the remote branch later",
            branch
        ),
        vec![opt_as_is.clone(), opt_wip.clone(), "Cancel".to_string()],
        "no flag answers this — ask the user; rename with `loom reword <branch> -m wip/<branch>` or re-run interactively",
    )?;

    if choice == opt_as_is {
        let plan = checked_single(workdir, foreign, branch, remote)?;
        push_plain(workdir, remote, &plan, force, report)
    } else if choice == opt_wip {
        let wip_name = format!("wip/{}", branch);
        refuse_foreign_destination(workdir, foreign.iter(), branch, &wip_name, remote)?;
        let refspec = if foreign.is_empty() {
            format!("{}:{}", branch, wip_name)
        } else {
            format!("refs/heads/{branch}:refs/heads/{wip_name}")
        };
        let mut args = vec!["push"];
        args.extend_from_slice(force_args(force));
        args.extend_from_slice(&["-u", remote, &refspec]);
        let stderr = run_push_capture(workdir, &args)?;
        let mut message = format!("Pushed `{}` to `{}` as `{}`", branch, remote, wip_name);
        report.links = append_remote_urls(&mut message, &stderr, None);
        msg::success(&message);
        report.pushed = vec![wip_name];
        Ok(())
    } else {
        Err(msg::cancelled())
    }
}

/// Push to Gerrit with the `refs/for/` refspec, surfacing the review URLs
/// Gerrit prints in the push output. `wip` appends `%wip`, which marks every
/// change the push uploads work-in-progress: Gerrit has no per-change option.
fn push_gerrit(
    workdir: &Path,
    remote: &str,
    plan: &PushPlan,
    info: &repo::RepoInfo,
    target_branch: &str,
    wip: bool,
    report: &mut PushReport,
) -> Result<()> {
    let branch = plan.requested();
    let target = format!(
        "refs/for/{}{}",
        target_branch,
        if wip { "%wip" } else { "" }
    );
    let refspec = format!("{}:{}", branch, target);

    let stderr = run_push_capture(workdir, &["push", remote, &refspec])?;

    let mut message = format!("Pushed `{}` to `{}` (Gerrit: `{}`)", branch, remote, target);
    report.links = append_remote_urls(&mut message, &stderr, None);
    report.pushed = vec![branch.to_string()];
    msg::success(&message);

    // The push made these tips the current patch sets, the layers below
    // included as a relation chain. Branches sharing a layer's tip too.
    let tips: Vec<git2::Oid> = plan
        .layers
        .iter()
        .filter_map(|layer| info.branches.iter().find(|b| b.name == layer.branch))
        .map(|b| b.tip_oid)
        .collect();
    for b in info.branches.iter().filter(|b| tips.contains(&b.tip_oid)) {
        // Only the status display depends on it; the push itself succeeded.
        let _ = gerrit::save(workdir, &b.name, &b.tip_oid.to_string());
    }

    Ok(())
}

#[cfg(test)]
#[path = "push_test.rs"]
mod tests;
