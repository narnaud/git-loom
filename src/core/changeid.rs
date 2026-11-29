//! Persistent commit identity: Gerrit `Change-Id` trailers and their
//! letter form (Spec 002).

use std::path::Path;

use anyhow::{Context, Result};
use git2::Repository;

const TRAILER: &str = "Change-Id";
/// Shortest displayed persistent commit ID.
pub const MIN_LEN: usize = 3;
/// Consonants of persistent IDs, the radix-13 digits at even positions
/// (Spec 002).
pub const CONSONANTS: &str = "cdfghmnprstwy";
/// Vowels of persistent IDs, the radix-5 digits at odd positions.
pub const VOWELS: &str = "aeiou";
/// Letters in a full persistent ID: the fewest whose alternating radices
/// hold 160 bits (13^27 · 5^26 ≥ 2^160; one letter fewer falls short).
pub const LETTERS_LEN: usize = 53;
const HEX_LEN: usize = 40;
/// `git hash-object -t tree /dev/null`, what Gerrit's hook uses as `refhash`
/// on an unborn branch.
const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

/// Canonical form of a Change-Id: `I` plus 40 lowercase hex digits.
pub fn normalize(value: &str) -> Option<String> {
    let value = value.trim();
    let hex = value.strip_prefix(['I', 'i'])?;
    if hex.len() != HEX_LEN || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(format!("I{}", hex.to_ascii_lowercase()))
}

/// The Change-Id a commit message carries, from its trailer block: the last
/// `Change-Id:` trailer, or the last `Link:` trailer ending in `/id/I<hex>`
/// (the form Gerrit's hook writes when `gerrit.reviewUrl` is set).
pub fn from_message(message: &str) -> Option<String> {
    let trailers = message_trailers(message)?;
    trailers
        .iter()
        .filter_map(|(key, value)| trailer_id(key, value))
        .next_back()
}

/// The Change-Id of one `key: value` trailer, in either form.
fn trailer_id(key: &str, value: &str) -> Option<String> {
    let key = key.trim();
    if key.eq_ignore_ascii_case(TRAILER) {
        normalize(value)
    } else if key.eq_ignore_ascii_case("Link") {
        normalize(value.trim().rsplit_once("/id/")?.1)
    } else {
        None
    }
}

/// `message` without the Change-Id trailers [`from_message`] reads, for text
/// shown to reviewers (PR descriptions); everything else is kept.
pub fn strip(message: &str) -> String {
    if from_message(message).is_none() {
        return message.to_string();
    }
    let lines: Vec<&str> = message.trim_end().lines().collect();
    // A line starting with whitespace continues the trailer above it.
    let is_id = |line: &&str| {
        !line.starts_with(char::is_whitespace)
            && line
                .split_once(':')
                .is_some_and(|(key, value)| trailer_id(key, value).is_some())
    };
    let blank = |line: &&str| line.trim().is_empty();
    // The block is the paragraph holding the last id line, not the last
    // paragraph: libgit2 skips a trailing `#` or `Conflicts:` run.
    let Some(last) = lines.iter().rposition(is_id) else {
        return message.to_string();
    };
    let start = lines[..last].iter().rposition(blank).map_or(0, |i| i + 1);
    let end = lines[last..]
        .iter()
        .position(blank)
        .map_or(lines.len(), |i| last + i);
    let kept: Vec<&str> = lines[start..end]
        .iter()
        .copied()
        .filter(|line| !is_id(line))
        .collect();
    let mut head = &lines[..start];
    if kept.is_empty() {
        while let Some((line, rest)) = head.split_last()
            && blank(line)
        {
            head = rest;
        }
    }
    let mut out = head
        .iter()
        .chain(&kept)
        .chain(&lines[end..])
        .copied()
        .collect::<Vec<_>>()
        .join("\n");
    out.push('\n');
    out
}

/// The trailers of a commit message. libgit2, like `git interpret-trailers`,
/// stops at a `---<space>` line as if a patch followed; a commit message has
/// none, so such lines (e.g. `--- Notes ---`) are kept as plain text, as
/// Gerrit's server-side footer parser does.
fn message_trailers(message: &str) -> Option<git2::MessageTrailersStrs> {
    let text: String = message
        .split_inclusive('\n')
        .map(|line| match line.strip_prefix("---") {
            Some(rest) => format!("-{rest}"),
            None => line.to_string(),
        })
        .collect();
    git2::message_trailers_strs(&text).ok()
}

/// The alphabet of letter position `i`: consonants at even positions,
/// vowels at odd ones.
pub fn alphabet_at(i: usize) -> &'static str {
    if i.is_multiple_of(2) {
        CONSONANTS
    } else {
        VOWELS
    }
}

/// `change_id` as letters (Spec 002): its value written least significant
/// digit first in the alternating radices of [`alphabet_at`], always
/// [`LETTERS_LEN`] letters. A leading `I` is skipped; non-hex characters are
/// ignored.
pub fn to_letters(change_id: &str) -> String {
    let mut digits: Vec<u8> = change_id
        .strip_prefix('I')
        .unwrap_or(change_id)
        .chars()
        .filter_map(|c| c.to_digit(16))
        .map(|d| d as u8)
        .collect();
    (0..LETTERS_LEN)
        .map(|i| {
            let alphabet = alphabet_at(i);
            let rem = divide_hex_in_place(&mut digits, alphabet.len() as u32);
            alphabet.as_bytes()[rem as usize] as char
        })
        .collect()
}

/// Divides the hex number `digits` (most significant first) by `radix` in
/// place and returns the remainder.
fn divide_hex_in_place(digits: &mut [u8], radix: u32) -> u32 {
    let mut rem = 0;
    for d in digits.iter_mut() {
        let cur = rem * 16 + u32::from(*d);
        *d = (cur / radix) as u8;
        rem = cur % radix;
    }
    rem
}

/// Whether `s` is shaped like a persistent ID or a prefix of one: consonants
/// and vowels alternating from a consonant. Shape does not make an ID
/// persistent: a hash prefix such as `da` or `dace` passes too, so whether a
/// displayed ID is persistent is the allocator's to say
/// (`IdAllocator::persistent_commit`).
pub fn is_letters(s: &str) -> bool {
    !s.is_empty() && s.char_indices().all(|(i, c)| alphabet_at(i).contains(c))
}

/// Whether loom should add a Change-Id to the commits it creates: git config
/// `loom.changeId` (default true), also off under the hook's own opt-out,
/// `gerrit.createChangeId=false`.
fn enabled(repo: &Repository) -> bool {
    let Ok(config) = repo.config() else {
        return true;
    };
    if config.get_bool("loom.changeId") == Ok(false) {
        return false;
    }
    !config
        .get_string("gerrit.createChangeId")
        .map(|v| v.eq_ignore_ascii_case("false"))
        .unwrap_or(false)
}

/// `gerrit.reviewUrl` without its trailing slash, when set: the hook then
/// writes a `Link:` trailer instead of `Change-Id:`.
fn link_base(repo: &Repository) -> Option<String> {
    let url = repo.config().ok()?.get_string("gerrit.reviewUrl").ok()?;
    let url = url.trim().trim_end_matches('/');
    (!url.is_empty()).then(|| url.to_string())
}

/// A fresh Change-Id for `message`, by the recipe of Gerrit's current
/// `commit-msg` hook: the blob hash of
/// `<git var GIT_COMMITTER_IDENT>\n<refhash>\n<message>`, `refhash` being
/// HEAD or the empty tree. The value is opaque (Gerrit checks only its
/// shape), so after an editor-path commit HEAD is the new commit itself.
/// `git var` is asked, not libgit2, so `GIT_COMMITTER_*` overrides count.
fn generate(repo: &Repository, workdir: &Path, message: &str) -> Result<String> {
    let refhash = repo
        .head()
        .ok()
        .and_then(|h| h.target())
        .map(|oid| oid.to_string())
        .unwrap_or_else(|| EMPTY_TREE.to_string());
    generate_with(workdir, &refhash, message)
}

/// A fresh Change-Id for `message` that differs from `other`: the hook's
/// recipe with `other` in place of the ref hash. For the second of two
/// commits stamped from the same text before either exists (Spec 013).
pub fn generate_unlike(workdir: &Path, message: &str, other: &str) -> Result<String> {
    generate_with(workdir, other, message)
}

fn generate_with(workdir: &Path, refhash: &str, message: &str) -> Result<String> {
    let ident = crate::git::run_git_stdout(workdir, &["var", "GIT_COMMITTER_IDENT"])
        .context("Could not read the committer identity")?;
    Ok(generate_from(ident.trim_end(), refhash, message))
}

/// The hook's hash, given its three inputs; `ident` without its newline.
pub(crate) fn generate_from(ident: &str, refhash: &str, message: &str) -> String {
    let mut input = format!("{ident}\n{refhash}\n{message}");
    // The hook reads the message file, which git ends with a newline.
    if !input.ends_with('\n') {
        input.push('\n');
    }
    let oid = git2::Oid::hash_object(git2::ObjectType::Blob, input.as_bytes())
        .expect("hashing a blob cannot fail");
    format!("I{oid}")
}

/// The trailer line carrying `change_id`.
fn trailer_line(change_id: &str, link_base: Option<&str>) -> String {
    match link_base {
        Some(base) => format!("Link: {base}/id/{change_id}"),
        None => format!("{TRAILER}: {change_id}"),
    }
}

/// `message` with the trailer appended: joined to an existing trailer block,
/// otherwise as a new last paragraph. Independent of any `trailer.*` git
/// config, which is why loom never uses `git commit --trailer`.
pub fn stamp(message: &str, change_id: &str, link_base: Option<&str>) -> String {
    let body = message.trim_end();
    let has_block =
        message_trailers(&format!("{body}\n")).is_some_and(|t| t.iter().next().is_some());
    let separator = if has_block { "\n" } else { "\n\n" };
    format!("{body}{separator}{}\n", trailer_line(change_id, link_base))
}

/// Whether the hook would leave this message alone: an autosquash subject,
/// any `<word>! ` start as in the hook's `grep '^[a-z][a-z]*! '`, not only
/// `fixup!`/`squash!`.
fn is_autosquash(message: &str) -> bool {
    let subject = message.lines().next().unwrap_or("");
    subject
        .split_once("! ")
        .is_some_and(|(kind, _)| !kind.is_empty() && kind.bytes().all(|b| b.is_ascii_lowercase()))
}

/// `message` ready for `git commit -m`: unchanged when it already carries a
/// Change-Id or is an autosquash (`fixup!`/`squash!`) message; otherwise
/// stamped with `keep` (the id a rewritten commit had) or, when generation is
/// enabled, a fresh one.
pub fn for_message(
    repo: &Repository,
    workdir: &Path,
    message: &str,
    keep: Option<&str>,
) -> Result<String> {
    if message.trim().is_empty() || from_message(message).is_some() || is_autosquash(message) {
        return Ok(message.to_string());
    }
    let id = match keep {
        Some(id) => id.to_string(),
        None if enabled(repo) => generate(repo, workdir, message)?,
        None => return Ok(message.to_string()),
    };
    Ok(stamp(message, &id, link_base(repo).as_deref()))
}

/// After an editor-path commit: give HEAD a Change-Id if its message lost or
/// never had one — `keep` (the id the commit had before a reword) or a fresh
/// one from the final message. Amends the message only, skipping the
/// `pre-commit`/`commit-msg` hooks that ran on the commit itself; nothing
/// staged is touched.
pub fn ensure_on_head(repo: &Repository, workdir: &Path, keep: Option<&str>) -> Result<()> {
    let head = repo.head()?.peel_to_commit()?;
    let message = head.message().unwrap_or("").to_string();
    let stamped = for_message(repo, workdir, &message, keep)?;
    if stamped == message {
        return Ok(());
    }
    crate::git::commit_amend_message_unverified(workdir, &stamped)
}

/// [`ensure_on_head`] for a commit that stands whatever happens next: a
/// failure to stamp is a warning, so the command finishes with the commit
/// rather than report an error over one that exists.
pub fn ensure_on_head_or_warn(repo: &Repository, workdir: &Path, keep: Option<&str>) {
    if let Err(e) = ensure_on_head(repo, workdir, keep) {
        crate::core::msg::warn(&format!("Commit created without a Change-Id: {e}"));
    }
}

#[cfg(test)]
#[path = "changeid_test.rs"]
mod tests;
