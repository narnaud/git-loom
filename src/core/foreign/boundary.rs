//! The foreign boundary of one integration branch (Spec 025): which woven
//! commits are pinned foreign history and which are own. Derived from the
//! woven history and the local foreign refs on every command, never stored;
//! remote-tracking tips only name a merge parent no local ref accounts for.

use std::collections::{BTreeMap, HashMap, HashSet};

use anyhow::{Result, anyhow, bail};
use git2::{BranchType, Oid, Repository};

use crate::core::repo;
use crate::core::weave;
use crate::git;

/// Where a foreign branch's remote-tracking ref stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tracking {
    NotConfigured,
    /// Pruned by a fetch.
    Gone,
    At(Oid),
}

/// The branch a foreign branch tracks: `branch.<name>.remote` and `.merge`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteBranch {
    pub remote: String,
    /// Without `refs/heads/`.
    pub branch: String,
}

/// A marked branch with a local ref.
#[derive(Debug, Clone)]
pub struct ForeignRef {
    pub name: String,
    pub local: Oid,
    pub upstream: Tracking,
    pub remote: Option<RemoteBranch>,
}

/// Every marked branch with a local ref, by name.
#[derive(Debug, Clone, Default)]
pub struct ForeignRefs(BTreeMap<String, ForeignRef>);

impl ForeignRefs {
    pub fn read(repo: &Repository) -> Result<Self> {
        let mut refs = BTreeMap::new();
        for name in super::foreign_branches(repo) {
            let Ok(branch) = repo.find_branch(&name, BranchType::Local) else {
                continue;
            };
            let Some(local) = branch.get().target() else {
                continue;
            };
            let upstream = tracking(repo, &branch);
            let remote = repo::upstream_remote_and_branch(repo, &format!("refs/heads/{name}"))
                .ok()
                .map(|(remote, branch)| RemoteBranch { remote, branch });
            refs.insert(
                name.clone(),
                ForeignRef {
                    name,
                    local,
                    upstream,
                    remote,
                },
            );
        }
        Ok(Self(refs))
    }

    pub fn is_foreign(&self, name: &str) -> bool {
        self.0.contains_key(name)
    }

    pub fn get(&self, name: &str) -> Option<&ForeignRef> {
        self.0.get(name)
    }

    pub fn iter(&self) -> impl Iterator<Item = &ForeignRef> {
        self.0.values()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The refs woven into the integration branch whose first-parent line
    /// is `entries` and whose history above the base is `woven`: a local or
    /// remote-tracking tip it holds, or one holding a merge parent (the ref
    /// moved on past it). Another integration branch's foreign branch claims
    /// none of this one's commits (Spec 025).
    fn woven_into(
        self,
        repo: &Repository,
        entries: &[weave::FirstParentEntry],
        woven: &HashSet<Oid>,
    ) -> Self {
        let parents: Vec<Oid> = entries
            .iter()
            .filter(|e| e.is_merge)
            .filter_map(|e| e.merge_parent)
            .filter(|p| woven.contains(p))
            .collect();
        let refs = self
            .0
            .into_iter()
            .filter(|(_, r)| {
                let remote = match r.upstream {
                    Tracking::At(tip) => Some(tip),
                    _ => None,
                };
                let tips: Vec<Oid> = [r.local].into_iter().chain(remote).collect();
                tips.iter().any(|t| woven.contains(t))
                    || parents.iter().any(|p| {
                        tips.iter()
                            .any(|t| repo::contains(repo, *t, *p).unwrap_or(false))
                    })
            })
            .collect();
        Self(refs)
    }
}

fn tracking(repo: &Repository, branch: &git2::Branch) -> Tracking {
    match repo::resolve_upstream(repo, branch) {
        Some(repo::Upstream::Present(Some(tip))) => Tracking::At(tip),
        Some(repo::Upstream::Gone) => Tracking::Gone,
        _ => Tracking::NotConfigured,
    }
}

/// An integration branch: a checkout with an upstream.
#[derive(Debug, Clone)]
pub struct Integration {
    pub branch: String,
    pub tip: Oid,
    /// The weave's base (`weave::base_oid`).
    pub base: Oid,
    /// Its upstream's tip. What it holds is never foreign, even above the
    /// base: a foreign branch built on a newer upstream holds it too.
    pub upstream: Oid,
}

/// The empty boundary of a weave built by hand.
impl Default for Integration {
    fn default() -> Self {
        Self {
            branch: String::new(),
            tip: Oid::ZERO_SHA1,
            base: Oid::ZERO_SHA1,
            upstream: Oid::ZERO_SHA1,
        }
    }
}

impl Integration {
    /// HEAD's branch; None when detached or without an upstream.
    pub fn current(repo: &Repository) -> Result<Option<Self>> {
        let Ok(head) = repo.head() else {
            return Ok(None);
        };
        match head.shorthand() {
            Ok(name) if head.is_branch() => Self::of(repo, name),
            _ => Ok(None),
        }
    }

    fn of(repo: &Repository, name: &str) -> Result<Option<Self>> {
        let Ok(branch) = repo.find_branch(name, BranchType::Local) else {
            return Ok(None);
        };
        let (Some(tip), Some(upstream)) = (
            branch.get().target(),
            branch.upstream().ok().and_then(|u| u.get().target()),
        ) else {
            return Ok(None);
        };
        let Ok(merge_base) = repo.merge_base(tip, upstream) else {
            return Ok(None);
        };
        Self::new(repo, name, tip, upstream, merge_base).map(Some)
    }

    /// `branch` at `tip`, its upstream at `upstream`, `merge_base` theirs.
    pub fn new(
        repo: &Repository,
        branch: &str,
        tip: Oid,
        upstream: Oid,
        merge_base: Oid,
    ) -> Result<Self> {
        Ok(Self {
            branch: branch.to_string(),
            tip,
            base: weave::integration_base(repo, tip, upstream, merge_base)?,
            upstream,
        })
    }

    /// The weave's integration branch, as `info` reads it.
    pub fn of_info(repo: &Repository, info: &repo::RepoInfo) -> Result<Self> {
        Self::new(
            repo,
            &info.branch_name,
            repo::head_oid(repo)?,
            info.upstream.tip_oid,
            info.upstream.merge_base_oid,
        )
    }

    /// The commits of `tip` above the base that the upstream lacks.
    fn above<'r>(&self, repo: &'r Repository, tip: Oid) -> Result<git2::Revwalk<'r>> {
        let mut walk = repo.revwalk()?;
        walk.push(tip)?;
        walk.hide(self.base)?;
        walk.hide(self.upstream)?;
        Ok(walk)
    }
}

/// A foreign tip the weave merges as is.
#[derive(Debug, Clone)]
pub struct Pin {
    /// Its identity: never rewritten.
    pub tip: Oid,
    pub owner: String,
    /// Non-merge commits of `base..tip`, oldest first.
    pub commits: Vec<Oid>,
    /// Foreign refs at the tip, owner first. The pin a ref moved on past is
    /// named after it, so the owner is listed there too (Spec 025).
    pub foreign_at_tip: Vec<String>,
    /// Own refs at the tip (co-located).
    pub own_at_tip: Vec<String>,
    /// Foreign refs strictly inside `base..tip`.
    pub inner_foreign: Vec<String>,
    /// Integration merges of this tip; empty when only own sections reach it.
    pub merges: Vec<Oid>,
    /// Tips of the own sections whose floor this is.
    pub stacked: Vec<Oid>,
    /// The owner's one pin that follows its remote branch.
    pub refresh: bool,
    /// Every commit of `base..tip`, merges included.
    members: HashSet<Oid>,
    /// Index on the first-parent line of the newest merge reaching it.
    line: usize,
}

/// What a ref is to the pin [`Boundary::pin_of_ref`] finds it in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefRole {
    AtTip,
    OwnAtTip,
    Inner,
}

/// A merge parent replayed as an own section, and the pin tip it is
/// stacked on.
#[derive(Debug, Clone)]
struct OwnSection {
    tip: Oid,
    floor: Option<Oid>,
}

/// The foreign partition of one integration branch.
#[derive(Debug, Clone, Default)]
pub struct Boundary {
    pub integration: Integration,
    pub refs: ForeignRefs,
    /// In the order the first-parent line first reaches them.
    pub pins: Vec<Pin>,
    own_sections: Vec<OwnSection>,
    /// Each foreign ref's commits above the base.
    held: BTreeMap<String, HashSet<Oid>>,
    held_local: HashSet<Oid>,
    pinned: HashSet<Oid>,
    /// The owner of every pinned commit.
    owners: HashMap<Oid, String>,
}

/// What a guard checks a commit against.
pub enum Scope {
    Integration(Box<Boundary>),
    /// HEAD is a foreign branch: every commit its remote branch lacks is
    /// guarded as the colleague's.
    ForeignCheckout {
        name: String,
        upstream: Option<Oid>,
    },
    Other,
}

impl Boundary {
    /// Partition `integration`'s woven history. Errs on a topology loom
    /// refuses (Spec 025). Without foreign refs, nothing is walked.
    pub fn compute(repo: &Repository, integration: Integration, refs: ForeignRefs) -> Result<Self> {
        let mut b = Boundary {
            integration,
            refs,
            ..Default::default()
        };
        if b.refs.is_empty() {
            return Ok(b);
        }
        let base = b.integration.base;
        let entries = weave::walk_first_parent_line(repo, b.integration.tip, base)?;
        // Above the base, the upstream included: a foreign tip that landed
        // is still a section, and an own ref there still at it.
        let woven = walk_set(repo, b.integration.tip, base)?;
        b.refs = std::mem::take(&mut b.refs).woven_into(repo, &entries, &woven);
        if b.refs.is_empty() {
            return Ok(b);
        }
        let own_refs = own_refs(repo, &b.integration, &b.refs, &woven)?;
        for r in b.refs.iter() {
            let set: HashSet<Oid> = b
                .integration
                .above(repo, r.local)?
                .collect::<Result<_, _>>()?;
            b.held_local.extend(&set);
            b.held.insert(r.name.clone(), set);
        }

        // Merge parents a foreign ref accounts for become pins: one at the
        // tip, moved on past it, moved back inside it, or only a remote
        // branch holding it. The rest are own sections.
        let mut own_parents: Vec<(usize, Oid, Oid)> = Vec::new();
        for (line, entry) in entries.iter().enumerate() {
            let Some(p) = entry.merge_parent.filter(|_| entry.is_merge) else {
                continue;
            };
            if !woven.contains(&p) {
                continue;
            }
            let at = b.refs.iter().find(|r| r.local == p).map(|r| r.name.clone());
            let found = match at {
                Some(owner) => Some(owner),
                None if own_refs.contains_key(&p) => None,
                None if b.held_local.contains(&p) => Some(b.nearest_holder(repo, p)),
                None => b
                    .ref_inside(repo, p)
                    .or_else(|| b.tip_holder(repo, p, base)),
            };
            match found {
                Some(owner) => b.add_pin(p, owner, Some(entry.oid), line, &own_refs),
                None => own_parents.push((line, p, entry.oid)),
            }
        }

        for (line, q, merge) in own_parents {
            let floor = first_parent_floor(repo, q, base, |c| {
                b.held_local.contains(&c) || b.pin_index(c).is_some()
            })?;
            if let Some(f) = floor {
                if b.pin_index(f).is_none() {
                    let owner = b.nearest_holder(repo, f);
                    b.add_pin(f, owner, None, line, &own_refs);
                }
                let i = b.pin_index(f).expect("added above");
                // An own ref at a foreign commit, with none of its own: the
                // merge is the pin's.
                if f == q {
                    b.pins[i].merges.push(merge);
                } else {
                    b.pins[i].stacked.push(q);
                }
                b.pins[i].line = b.pins[i].line.max(line);
            }
            b.own_sections.push(OwnSection { tip: q, floor });
        }

        for i in 0..b.pins.len() {
            let tip = b.pins[i].tip;
            let members: HashSet<Oid> =
                b.integration.above(repo, tip)?.collect::<Result<_, _>>()?;
            let mut walk = b.integration.above(repo, tip)?;
            walk.set_sorting(git2::Sort::TOPOLOGICAL | git2::Sort::REVERSE)?;
            let mut commits = Vec::new();
            for oid in walk {
                let oid = oid?;
                if repo.find_commit(oid)?.parent_count() <= 1 {
                    commits.push(oid);
                }
            }
            let pin = &mut b.pins[i];
            pin.inner_foreign = b
                .refs
                .iter()
                .filter(|r| r.local != tip && members.contains(&r.local))
                .map(|r| r.name.clone())
                .collect();
            pin.commits = commits;
            b.pinned.extend(&members);
            pin.members = members;
        }
        let pinned: Vec<Oid> = b.pinned.iter().copied().collect();
        for oid in pinned {
            if let Some(owner) = b.compute_owner(repo, oid) {
                b.owners.insert(oid, owner);
            }
        }

        b.refuse(repo, &entries, &own_refs)?;

        let owners: HashSet<String> = b.pins.iter().map(|p| p.owner.clone()).collect();
        for owner in owners {
            let local = b.refs.get(&owner).map(|r| r.local);
            let refresh = b
                .pins
                .iter()
                .position(|p| p.owner == owner && Some(p.tip) == local)
                .or_else(|| {
                    b.pins
                        .iter()
                        .enumerate()
                        .filter(|(_, p)| p.owner == owner)
                        .max_by_key(|(_, p)| p.line)
                        .map(|(i, _)| i)
                });
            if let Some(i) = refresh {
                b.pins[i].refresh = true;
                if local.is_some_and(|l| !woven.contains(&l)) {
                    b.pins[i].foreign_at_tip.insert(0, owner);
                }
            }
        }
        Ok(b)
    }

    /// HEAD's scope: its integration branch's boundary, a foreign
    /// checkout, or neither.
    pub fn scope(repo: &Repository) -> Result<Scope> {
        if let Ok(head) = repo.head()
            && head.is_branch()
            && let Ok(name) = head.shorthand()
            && super::is_foreign(repo, name)
        {
            let upstream = repo
                .find_branch(name, BranchType::Local)
                .ok()
                .and_then(|b| b.upstream().ok())
                .and_then(|u| u.get().target());
            return Ok(Scope::ForeignCheckout {
                name: name.to_string(),
                upstream,
            });
        }
        Ok(match Integration::current(repo)? {
            Some(integration) => Scope::Integration(Box::new(Self::compute(
                repo,
                integration,
                ForeignRefs::read(repo)?,
            )?)),
            None => Scope::Other,
        })
    }

    /// The foreign branch `oid` belongs to: of several, the one whose tip it
    /// is, else the nearest; ties by name.
    pub fn owner_of(&self, repo: &Repository, oid: Oid) -> Option<String> {
        self.owners
            .get(&oid)
            .cloned()
            .or_else(|| self.compute_owner(repo, oid))
    }

    /// The owner of a pinned commit, as [`Self::owner_of`] finds it.
    pub fn pinned_owner(&self, oid: Oid) -> Option<&str> {
        self.owners.get(&oid).map(String::as_str)
    }

    pub fn pin_at(&self, tip: Oid) -> Option<&Pin> {
        self.pins.iter().find(|p| p.tip == tip)
    }

    pub fn pins_of<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Pin> {
        self.pins.iter().filter(move |p| p.owner == name)
    }

    /// The pin holding ref `name`: at its tip before co-located before inside.
    pub fn pin_of_ref(&self, name: &str) -> Option<(&Pin, RefRole)> {
        let find = |role, names: fn(&Pin) -> &Vec<String>| {
            self.pins
                .iter()
                .find(|p| names(p).iter().any(|n| n == name))
                .map(|p| (p, role))
        };
        find(RefRole::AtTip, |p| &p.foreign_at_tip)
            .or_else(|| find(RefRole::OwnAtTip, |p| &p.own_at_tip))
            .or_else(|| find(RefRole::Inner, |p| &p.inner_foreign))
    }

    /// The pin an own section with tip `tip` is stacked on.
    pub fn section_floor(&self, tip: Oid) -> Option<&Pin> {
        let floor = self.own_sections.iter().find(|s| s.tip == tip)?.floor?;
        self.pin_at(floor)
    }

    /// The pin holding the first foreign commit down `tip`'s first parents.
    pub fn floor_of(&self, repo: &Repository, tip: Oid) -> Result<Option<&Pin>> {
        let floor = first_parent_floor(repo, tip, self.integration.base, |c| {
            self.pinned.contains(&c) || self.held_local.contains(&c)
        })?;
        Ok(floor.and_then(|f| {
            self.pin_at(f).or_else(|| {
                let owner = self.pinned_owner(f);
                self.pins
                    .iter()
                    .find(|p| p.members.contains(&f) && Some(p.owner.as_str()) == owner)
            })
        }))
    }

    pub fn is_pinned(&self, oid: Oid) -> bool {
        self.pinned.contains(&oid)
    }

    /// Every commit of a pin, merges included.
    pub fn pinned_commits(&self) -> &HashSet<Oid> {
        &self.pinned
    }

    /// Whether a foreign ref's local tip holds `oid`.
    pub fn is_held(&self, oid: Oid) -> bool {
        self.held_local.contains(&oid)
    }

    /// Refuse pinning foreign branch `name` at `tip` when the commits it
    /// would add, past `hide`, hold a woven commit no pin holds: the pin
    /// would take own work over (Spec 025).
    pub fn check_new_tip(
        &self,
        repo: &Repository,
        name: &str,
        tip: Oid,
        hide: &[Oid],
    ) -> Result<()> {
        let integration = &self.integration;
        let woven = walk_set(repo, integration.tip, integration.base)?;
        let mut walk = integration.above(repo, tip)?;
        for oid in hide {
            walk.hide(*oid)?;
        }
        for oid in walk {
            let oid = oid?;
            if !woven.contains(&oid) || self.pinned.contains(&oid) {
                continue;
            }
            let own_refs = own_refs(repo, integration, &self.refs, &woven)?;
            let own = own_refs
                .iter()
                .filter(|(at, names)| {
                    !names.iter().any(|n| n == name)
                        && repo::contains(repo, **at, oid).unwrap_or(false)
                })
                .min_by_key(|(at, _)| commits_above(repo, **at, oid))
                .map_or(integration.branch.clone(), |(_, names)| names[0].clone());
            return Err(built_on(name, &own));
        }
        Ok(())
    }

    /// Refuse merging `tip` into the integration branch when the weave would
    /// refuse the result: the merge is made in memory, every marked branch
    /// read as the weave reads them after it. `marking`, a branch `merge
    /// --foreign` marks, is read as marked, and its refusal comes without
    /// its way out, as nothing is marked yet (Spec 025).
    pub fn check_merge(&self, repo: &Repository, marking: Option<&str>, tip: Oid) -> Result<()> {
        // A handle of its own, so the merge never reaches the object store.
        let scratch = Repository::open(repo.workdir().unwrap_or_else(|| repo.path()))?;
        let odb = scratch.odb()?;
        let _mempack = odb.add_new_mempack_backend(1000)?;
        let head = scratch.find_commit(self.integration.tip)?;
        let theirs = scratch.find_commit(tip)?;
        let signature = head.committer();
        let merge = scratch.commit(
            None,
            &signature,
            &signature,
            "",
            &head.tree()?,
            &[&head, &theirs],
        )?;
        // Every marked ref: the merge may weave one in.
        let mut refs = ForeignRefs::read(&scratch)?;
        if let Some(name) = marking {
            let upstream = match scratch.find_branch(name, BranchType::Local) {
                Ok(branch) => tracking(&scratch, &branch),
                // A remote pick's tracking branch is created at its remote tip.
                Err(_) => Tracking::At(tip),
            };
            refs.0.insert(
                name.to_string(),
                ForeignRef {
                    name: name.to_string(),
                    local: tip,
                    upstream,
                    remote: None,
                },
            );
        }
        let integration = Integration {
            tip: merge,
            ..self.integration.clone()
        };
        match Boundary::compute(&scratch, integration, refs) {
            Ok(_) => Ok(()),
            Err(e) if marking.is_some() => match e.downcast::<Refusal>() {
                Ok(refusal) => Err(anyhow!(refusal.cause)),
                Err(e) => Err(e),
            },
            Err(e) => Err(e),
        }
    }

    fn pin_index(&self, tip: Oid) -> Option<usize> {
        self.pins.iter().position(|p| p.tip == tip)
    }

    fn add_pin(
        &mut self,
        tip: Oid,
        owner: String,
        merge: Option<Oid>,
        line: usize,
        own_refs: &BTreeMap<Oid, Vec<String>>,
    ) {
        if let Some(i) = self.pin_index(tip) {
            self.pins[i].merges.extend(merge);
            self.pins[i].line = self.pins[i].line.max(line);
            return;
        }
        let mut foreign_at_tip: Vec<String> = self
            .refs
            .iter()
            .filter(|r| r.local == tip)
            .map(|r| r.name.clone())
            .collect();
        foreign_at_tip.sort_by_key(|n| *n != owner);
        self.pins.push(Pin {
            tip,
            owner,
            commits: Vec::new(),
            foreign_at_tip,
            own_at_tip: own_refs.get(&tip).cloned().unwrap_or_default(),
            inner_foreign: Vec::new(),
            merges: merge.into_iter().collect(),
            stacked: Vec::new(),
            refresh: false,
            members: HashSet::new(),
            line,
        });
    }

    /// The foreign ref whose local tip holds `oid` with the fewest commits
    /// above it; ties by name.
    fn nearest_holder(&self, repo: &Repository, oid: Oid) -> String {
        self.refs
            .iter()
            .filter(|r| self.held.get(&r.name).is_some_and(|h| h.contains(&oid)))
            .min_by_key(|r| commits_above(repo, r.local, oid))
            .map(|r| r.name.clone())
            .expect("a foreign ref holds `oid`")
    }

    /// The foreign ref moved back inside `base..tip` nearest its tip.
    fn ref_inside(&self, repo: &Repository, tip: Oid) -> Option<String> {
        self.refs
            .iter()
            .filter(|r| {
                self.held.get(&r.name).is_some_and(|h| h.contains(&r.local))
                    && repo::contains(repo, tip, r.local).unwrap_or(false)
            })
            .min_by_key(|r| commits_above(repo, tip, r.local))
            .map(|r| r.name.clone())
    }

    /// The foreign branch whose remote-tracking tip, or local tip past
    /// `oid` the upstream holds too (its merged tip landed), holds `oid`
    /// nearest.
    fn tip_holder(&self, repo: &Repository, oid: Oid, base: Oid) -> Option<String> {
        if repo::contains(repo, base, oid).unwrap_or(true) {
            return None;
        }
        self.refs
            .iter()
            .flat_map(|r| {
                let remote = match r.upstream {
                    Tracking::At(remote) => Some(remote),
                    _ => None,
                };
                remote.into_iter().chain([r.local]).map(move |tip| (r, tip))
            })
            .filter(|(_, tip)| repo::contains(repo, *tip, oid).unwrap_or(false))
            .min_by_key(|(_, tip)| commits_above(repo, *tip, oid))
            .map(|(r, _)| r.name.clone())
    }

    fn compute_owner(&self, repo: &Repository, oid: Oid) -> Option<String> {
        let mut candidates: Vec<(&str, Oid)> = self
            .pins
            .iter()
            .filter(|p| p.members.contains(&oid))
            .map(|p| (p.owner.as_str(), p.tip))
            .collect();
        candidates.extend(
            self.refs
                .iter()
                .filter(|r| self.held.get(&r.name).is_some_and(|h| h.contains(&oid)))
                .map(|r| (r.name.as_str(), r.local)),
        );
        candidates.sort();
        if let Some((name, _)) = candidates.iter().find(|(_, from)| *from == oid) {
            return Some(name.to_string());
        }
        let first = candidates.first()?.0;
        if candidates.iter().all(|(name, _)| *name == first) {
            return Some(first.to_string());
        }
        candidates
            .iter()
            .min_by_key(|(_, from)| commits_above(repo, *from, oid))
            .map(|(name, _)| name.to_string())
    }

    fn owner_or_unknown(&self, oid: Oid) -> &str {
        self.owners.get(&oid).map_or("?", String::as_str)
    }

    /// Refuse what the weave cannot replay without rewriting foreign
    /// history or taking own work for foreign (Spec 025).
    fn refuse(
        &self,
        repo: &Repository,
        entries: &[weave::FirstParentEntry],
        own_refs: &BTreeMap<Oid, Vec<String>>,
    ) -> Result<()> {
        let own_name = |tip: Oid| {
            own_refs.get(&tip).map_or_else(
                || git::short_hash(&tip.to_string()).to_string(),
                |n| n[0].clone(),
            )
        };
        let section_tips: HashSet<Oid> = self.own_sections.iter().map(|s| s.tip).collect();
        // A merged foreign tip holding an own section's tip.
        for pin in self.pins.iter().filter(|p| !p.merges.is_empty()) {
            for own in &self.own_sections {
                if own.tip != pin.tip && pin.members.contains(&own.tip) {
                    return Err(unmark_remedy(
                        built_on(&pin.owner, &own_name(own.tip)),
                        &pin.owner,
                    ));
                }
            }
        }
        // An own ref inside foreign history.
        for (at, names) in own_refs {
            if !section_tips.contains(at)
                && self.pin_index(*at).is_none()
                && self.pinned.contains(at)
            {
                let theirs = self.owner_or_unknown(*at);
                return Err(unmark_remedy(built_on(theirs, &names[0]), theirs));
            }
        }
        // Foreign history merged into an own section.
        for own in &self.own_sections {
            let mut walk = self.integration.above(repo, own.tip)?;
            if let Some(floor) = own.floor {
                walk.hide(floor)?;
            }
            for oid in walk {
                let oid = oid?;
                if self.pinned.contains(&oid) || self.held_local.contains(&oid) {
                    let theirs = self.owner_of(repo, oid).unwrap_or_else(|| "?".to_string());
                    let refusal = anyhow!(
                        "Branch `{}` has foreign branch `{}` merged in, which loom does not support",
                        own_name(own.tip),
                        theirs
                    );
                    return Err(unmark_remedy(refusal, &theirs));
                }
            }
        }
        // Foreign history on the integration line itself.
        for entry in entries {
            if self.pinned.contains(&entry.oid) || self.held_local.contains(&entry.oid) {
                let theirs = self
                    .owner_of(repo, entry.oid)
                    .unwrap_or_else(|| "?".to_string());
                let refusal = anyhow!(
                    "Commit `{}` on `{}` belongs to foreign branch `{}`, which loom does not support",
                    git::short_hash(&entry.oid.to_string()),
                    self.integration.branch,
                    theirs
                );
                return Err(unmark_remedy(refusal, &theirs));
            }
        }
        Ok(())
    }
}

/// A topology the weave refuses (Spec 025). Every weave-building command
/// refuses it until `theirs` is no longer foreign, its way out.
#[derive(Debug)]
pub struct Refusal {
    pub cause: String,
    theirs: String,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}\nClear its mark: `git config --unset {}`",
            self.cause,
            super::key(&self.theirs)
        )
    }
}

impl std::error::Error for Refusal {}

fn unmark_remedy(refusal: anyhow::Error, theirs: &str) -> anyhow::Error {
    Refusal {
        cause: refusal.to_string(),
        theirs: theirs.to_string(),
    }
    .into()
}

/// A foreign branch's commits at `tip` that none of `stops` holds, oldest
/// first, as a pinned section holds them: every non-merge commit, since a
/// foreign branch may carry merges a first-parent walk would follow past them.
pub fn pinned_section_commits(
    repo: &Repository,
    tip: Oid,
    stops: &[Oid],
) -> Result<Vec<weave::CommitEntry>> {
    let mut walk = repo.revwalk()?;
    walk.push(tip)?;
    for stop in stops {
        walk.hide(*stop)?;
    }
    walk.set_sorting(git2::Sort::TOPOLOGICAL | git2::Sort::REVERSE)?;
    let mut entries = Vec::new();
    for oid in walk {
        let commit = repo.find_commit(oid?)?;
        if commit.parent_count() <= 1 {
            entries.push(weave::CommitEntry {
                oid: commit.id(),
                message: repo::commit_subject(&commit),
                command: weave::Command::Pick,
                update_refs: Vec::new(),
            });
        }
    }
    Ok(entries)
}

fn built_on(theirs: &str, own: &str) -> anyhow::Error {
    anyhow!("Foreign branch `{theirs}` is built on branch `{own}`, which loom does not support")
}

/// Every commit of `base..tip`, merges included.
fn walk_set(repo: &Repository, tip: Oid, base: Oid) -> Result<HashSet<Oid>> {
    let mut walk = repo.revwalk()?;
    walk.push(tip)?;
    walk.hide(base)?;
    Ok(walk.collect::<Result<_, _>>()?)
}

/// How many commits `from` holds that `oid` does not; a failed walk counts
/// as far.
fn commits_above(repo: &Repository, from: Oid, oid: Oid) -> usize {
    let Ok(mut walk) = repo.revwalk() else {
        return usize::MAX;
    };
    if walk.push(from).and_then(|()| walk.hide(oid)).is_err() {
        return usize::MAX;
    }
    walk.count()
}

/// Unmarked local branches whose tip `woven` holds, by tip: the feature
/// branches `gather` lists, so neither `integration` nor a local counterpart
/// of its upstream (Spec 001).
fn own_refs(
    repo: &Repository,
    integration: &Integration,
    refs: &ForeignRefs,
    woven: &HashSet<Oid>,
) -> Result<BTreeMap<Oid, Vec<String>>> {
    let counterpart = repo::UpstreamCounterpart::of(repo, &integration.branch, integration.tip);
    let mut own: BTreeMap<Oid, Vec<String>> = BTreeMap::new();
    for branch in repo.branches(Some(BranchType::Local))? {
        let (branch, _) = branch?;
        let (Some(name), Some(tip)) = (branch.name()?, branch.get().target()) else {
            continue;
        };
        if name != integration.branch
            && !refs.is_foreign(name)
            && woven.contains(&tip)
            && !counterpart
                .as_ref()
                .is_some_and(|c| c.is(&branch, name, tip))
        {
            own.entry(tip).or_default().push(name.to_string());
        }
    }
    for names in own.values_mut() {
        names.sort();
    }
    Ok(own)
}

/// The first commit down `tip`'s first parents that `stop_at` accepts,
/// before `base` (or where `tip` forked from it).
fn first_parent_floor(
    repo: &Repository,
    tip: Oid,
    base: Oid,
    stop_at: impl Fn(Oid) -> bool,
) -> Result<Option<Oid>> {
    let end = if tip == base {
        base
    } else {
        repo.merge_base(tip, base).unwrap_or(base)
    };
    let mut current = tip;
    let mut visited = HashSet::new();
    while current != end {
        if stop_at(current) {
            return Ok(Some(current));
        }
        if !visited.insert(current) {
            bail!("cycle detected in commit graph at {}", current);
        }
        match repo.find_commit(current)?.parent_id(0) {
            Ok(parent) => current = parent,
            Err(_) => break,
        }
    }
    Ok(None)
}

#[cfg(test)]
#[path = "boundary_test.rs"]
mod tests;
