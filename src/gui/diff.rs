//! A diff as the viewer shows it (Spec 024): the text git printed, read into
//! files, hunks and numbered lines. Text that is no diff is all lead.

use std::iter::Peekable;
use std::str::Lines;

/// What heads the text of an untracked file (`session::diff_text`).
const UNTRACKED: &str = "untracked file: ";

/// What heads a submodule under `diff.submodule=log`, which is the user's
/// to set for what they read.
const SUBMODULE: &str = "Submodule ";

/// What a diff does to a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Change {
    Modified,
    Added,
    Deleted,
    Renamed,
    Copied,
    Untracked,
}

impl Change {
    /// What git's status letters say of a local file, or of a file of a
    /// commit, which has its index's alone.
    pub(crate) fn of_letters(index: char, worktree: char) -> Change {
        match (index, worktree) {
            ('?', _) => Change::Untracked,
            ('D', _) | (_, 'D') => Change::Deleted,
            ('A', _) => Change::Added,
            ('R', _) => Change::Renamed,
            ('C', _) => Change::Copied,
            _ => Change::Modified,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LineKind {
    Context,
    Added,
    Removed,
    /// What git says of the lines around it: no newline at the end of the
    /// file.
    Note,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Line {
    pub kind: LineKind,
    /// Its number before the change, and after it.
    pub old: Option<usize>,
    pub new: Option<usize>,
    pub text: String,
    /// What an edit changed in it: where that starts and how long it is, in
    /// characters; no length for none.
    pub mark: (usize, usize),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Hunk {
    pub old_start: usize,
    pub old_len: usize,
    pub new_start: usize,
    pub new_len: usize,
    /// The function git names for it; empty when it names none, or when the
    /// hunk opens on a later one, which git's name is then not.
    pub name: String,
    pub lines: Vec<Line>,
}

impl Hunk {
    /// The lines it covers once the change is in. The `change` of its file
    /// says a file new or deleted, not the hunk's header: lines added to an
    /// empty file read `-0,0` too, and a file emptied `+0,0`.
    pub(crate) fn label(&self, change: Change) -> String {
        let lines = |count: usize| match count {
            1 => "1 line".to_string(),
            count => format!("{count} lines"),
        };
        let (start, len) = (self.new_start, self.new_len);
        if matches!(change, Change::Added | Change::Untracked) {
            format!("New file, {}", lines(len))
        } else if change == Change::Deleted {
            format!("Deleted, {}", lines(self.old_len))
        } else if len == 0 {
            format!("After line {start}")
        } else if len == 1 {
            format!("Line {start}")
        } else {
            format!("Lines {start}–{}", start + len - 1)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FileDiff {
    pub change: Change,
    pub path: String,
    /// Where a renamed or copied file comes from.
    pub from: Option<String>,
    /// What its header says that no hunk shows: a mode, a binary file.
    pub note: String,
    pub hunks: Vec<Hunk>,
}

impl FileDiff {
    fn new(path: String) -> FileDiff {
        FileDiff {
            change: Change::Modified,
            path,
            from: None,
            note: String::new(),
            hunks: Vec::new(),
        }
    }

    /// How many lines it adds, and removes.
    pub(crate) fn counts(&self) -> (usize, usize) {
        let lines = self.hunks.iter().flat_map(|hunk| &hunk.lines);
        lines.fold((0, 0), |(added, removed), line| match line.kind {
            LineKind::Added => (added + 1, removed),
            LineKind::Removed => (added, removed + 1),
            _ => (added, removed),
        })
    }

    fn remark(&mut self, note: &str) {
        if !self.note.is_empty() {
            self.note.push_str(", ");
        }
        self.note.push_str(note);
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Diff {
    /// What comes before the first file: the header of `git show`, or all
    /// of a text that is no diff.
    pub lead: Vec<String>,
    pub files: Vec<FileDiff>,
}

/// What `git show` says of a commit before its files.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Commit {
    pub hash: String,
    pub author: String,
    pub date: String,
    /// Its message, the subject and the `Change-Id` apart.
    pub body: Vec<String>,
    /// What follows the message and its diffstat: a merge's combined diff,
    /// which has no file of its own.
    pub rest: Vec<String>,
}

/// The commit `lead` is the header of, as `git show --stat` prints it; none
/// for any other text.
pub(crate) fn commit(lead: &[String]) -> Option<Commit> {
    let named = lead.first()?.strip_prefix("commit ")?;
    let hash = named.split(' ').next().unwrap_or_default();
    let field = |name: &str| lead.iter().find_map(|line| line.strip_prefix(name));
    let author = field("Author:").unwrap_or_default().trim();
    let author = author.split(" <").next().unwrap_or_default();
    let date = field("Date:").map(|date| short_date(date.trim()));
    // The message follows the first blank line, each of its lines indented,
    // blank ones too: a merge has no `---` to end it. Its first line is the
    // subject.
    let after = lead.iter().skip_while(|line| !line.is_empty()).skip(1);
    let message = after.clone().take_while(|line| line.starts_with("    "));
    let lines = message.map(|line| line.strip_prefix("    ").unwrap_or(line));
    let combined = after.skip_while(|line| !line.starts_with("diff "));
    let rest = lines
        .skip(1)
        .filter(|line| !line.starts_with("Change-Id: "));
    let mut body: Vec<String> = rest.map(str::to_string).collect();
    let blank = |line: Option<&String>| line.is_some_and(|line| line.trim().is_empty());
    while blank(body.last()) {
        body.pop();
    }
    while blank(body.first()) {
        body.remove(0);
    }
    Some(Commit {
        hash: hash.to_string(),
        author: author.to_string(),
        date: date.unwrap_or_default(),
        body,
        rest: combined.cloned().collect(),
    })
}

/// Git's date, `Sun Nov 22 16:37:06 2026 +0100`, as `22 Nov 2026, 16:37`;
/// one of another shape as it is.
fn short_date(date: &str) -> String {
    let parts: Vec<&str> = date.split_whitespace().collect();
    match parts.as_slice() {
        [_, month, day, time, year, _] => match time.get(..5) {
            Some(minutes) => format!("{day} {month} {year}, {minutes}"),
            None => date.to_string(),
        },
        _ => date.to_string(),
    }
}

/// Read `text`, as `session::diff_text` gives it: `git diff` or `git show`
/// output, the text of untracked files, or a line saying there is none. A
/// combined diff, of a merge, is not read: it stays lead.
pub(crate) fn parse(text: &str) -> Diff {
    let mut diff = Diff::default();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next_if(|line| !starts_file(line)) {
        diff.lead.push(line.to_string());
    }
    while let Some(line) = lines.next() {
        if let Some(path) = line.strip_prefix(UNTRACKED) {
            diff.files.push(untracked(path, &mut lines));
        } else if let Some(names) = line.strip_prefix("diff --git ") {
            diff.files.push(file(names, &mut lines));
        } else if let Some(said) = line.strip_prefix(SUBMODULE) {
            diff.files.push(submodule(said));
        } else if let Some(last) = diff.files.last_mut() {
            // What followed a file and is none: an error where a diff was
            // expected.
            last.remark(line.trim());
        }
    }
    diff
}

fn starts_file(line: &str) -> bool {
    [UNTRACKED, SUBMODULE, "diff --git "]
        .iter()
        .any(|start| line.starts_with(start))
}

/// The submodule a line of `diff.submodule=log` names, with the commits it
/// goes from and to: the commits it lists after it are remarks on it.
fn submodule(said: &str) -> FileDiff {
    let (path, moved) = said.split_once(' ').unwrap_or((said, ""));
    let mut file = FileDiff::new(path.to_string());
    file.remark(&format!("submodule {}", moved.trim_end_matches(':')));
    file
}

/// The file `diff --git <names>` opens, read up to the next one.
fn file(names: &str, lines: &mut Peekable<Lines>) -> FileDiff {
    let mut file = FileDiff::new(name_of(names));
    let side = |rest: &str| {
        let path = unquote(rest.strip_suffix('\t').unwrap_or(rest));
        (rest != "/dev/null").then_some(unprefixed(&path))
    };
    let mut modes = (String::new(), String::new());
    let (mut old_path, mut new_path) = (None, None);
    while let Some(line) = lines.next_if(|line| !line.starts_with("@@ ") && !starts_file(line)) {
        if line.starts_with("new file mode ") {
            file.change = Change::Added;
        } else if line.starts_with("deleted file mode ") {
            file.change = Change::Deleted;
        } else if let Some(from) = line.strip_prefix("rename from ") {
            file.change = Change::Renamed;
            file.from = Some(unquote(from));
        } else if let Some(from) = line.strip_prefix("copy from ") {
            file.change = Change::Copied;
            file.from = Some(unquote(from));
        } else if let Some(to) = (line.strip_prefix("rename to ")).or(line.strip_prefix("copy to "))
        {
            file.path = unquote(to);
        } else if let Some(mode) = line.strip_prefix("old mode ") {
            modes.0 = mode.to_string();
        } else if let Some(mode) = line.strip_prefix("new mode ") {
            modes.1 = mode.to_string();
        } else if line.starts_with("Binary files ") || line == "GIT binary patch" {
            if !file.note.contains("binary") {
                file.remark("binary");
            }
        } else if let Some(rest) = line.strip_prefix("--- ") {
            old_path = side(rest);
        } else if let Some(rest) = line.strip_prefix("+++ ") {
            new_path = side(rest);
        }
    }
    if !modes.1.is_empty() {
        file.remark(&format!("mode {} → {}", modes.0, modes.1));
    }
    // Where both are given they are the surest: `diff --git` runs two names
    // together.
    if file.from.is_none()
        && let Some(path) = new_path.or(old_path)
    {
        file.path = path;
    }
    while let Some(header) = lines.next_if(|line| line.starts_with("@@ ")) {
        file.hunks.push(hunk(header, lines));
    }
    file
}

/// The file a `diff --git` line names, where the line alone tells it: one
/// name quoted, or the same name twice. Empty for a rename, whose two names
/// run together, and which says them on lines of their own.
fn name_of(names: &str) -> String {
    if let Some(quoted) = names.strip_prefix('"') {
        let mut escaped = false;
        let closes = |byte: u8| {
            let closes = byte == b'"' && !escaped;
            escaped = byte == b'\\' && !escaped;
            closes
        };
        let end = quoted.bytes().position(closes).unwrap_or(quoted.len());
        return unprefixed(&unquote(&names[..(end + 2).min(names.len())]));
    }
    let middle = names.len() / 2;
    let halves = names.is_char_boundary(middle) && names.as_bytes().get(middle) == Some(&b' ');
    match halves {
        true if names[..middle].get(2..) == names[middle + 1..].get(2..) => {
            unprefixed(&names[..middle])
        }
        _ => String::new(),
    }
}

/// A name without the `a/` or `b/` git is made to put before it
/// (`git::FORCED_CONFIG`).
fn unprefixed(name: &str) -> String {
    name.get(2..).unwrap_or_default().to_string()
}

/// A path as git quotes it when it holds bytes it will not print: between
/// double quotes, with C escapes.
fn unquote(path: &str) -> String {
    let Some(inner) = path
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
    else {
        return path.to_string();
    };
    let mut bytes = Vec::with_capacity(inner.len());
    let mut rest = inner.bytes().peekable();
    while let Some(byte) = rest.next() {
        if byte != b'\\' {
            bytes.push(byte);
            continue;
        }
        match rest.next() {
            Some(b'a') => bytes.push(0x07),
            Some(b'b') => bytes.push(0x08),
            Some(b'f') => bytes.push(0x0c),
            Some(b'n') => bytes.push(b'\n'),
            Some(b'r') => bytes.push(b'\r'),
            Some(b't') => bytes.push(b'\t'),
            Some(b'v') => bytes.push(0x0b),
            Some(digit @ b'0'..=b'7') => {
                let mut value = u32::from(digit - b'0');
                for _ in 0..2 {
                    if let Some(next) = rest.next_if(|next| (b'0'..=b'7').contains(next)) {
                        value = value * 8 + u32::from(next - b'0');
                    }
                }
                bytes.push(value as u8);
            }
            Some(other) => bytes.push(other),
            None => {}
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// The hunk `header` opens: as many lines as it counts, numbered. A line of
/// the file is told from what follows the hunk by the count, not by how it
/// starts: one removed that reads `-- x` starts as a file header does.
fn hunk(header: &str, lines: &mut Peekable<Lines>) -> Hunk {
    let (ranges, name) = match header[3..].split_once(" @@") {
        Some((ranges, name)) => (ranges, name.trim()),
        None => (&header[3..], ""),
    };
    let range = |side: Option<&str>| {
        let side = side.unwrap_or_default().get(1..).unwrap_or_default();
        let (start, len) = side.split_once(',').unwrap_or((side, "1"));
        (start.parse().unwrap_or(0), len.parse().unwrap_or(1))
    };
    let mut sides = ranges.split(' ');
    let (old_start, old_len) = range(sides.next());
    let (new_start, new_len) = range(sides.next());
    let mut hunk = Hunk {
        old_start,
        old_len,
        new_start,
        new_len,
        name: name.to_string(),
        lines: Vec::new(),
    };
    let (mut old, mut new) = (old_start, new_start);
    let (old_end, new_end) = (old_start + old_len, new_start + new_len);
    while let Some(line) = lines.peek().copied() {
        let (kind, text) = match line.as_bytes().first() {
            Some(b'\\') => (LineKind::Note, line),
            _ if old == old_end && new == new_end => break,
            Some(b'+') => (LineKind::Added, &line[1..]),
            Some(b'-') => (LineKind::Removed, &line[1..]),
            Some(b' ') => (LineKind::Context, &line[1..]),
            // A blank context line whose one space something stripped.
            None => (LineKind::Context, line),
            Some(_) => break,
        };
        lines.next();
        let numbered = |on: bool, at: &mut usize| {
            let number = on.then_some(*at);
            *at += usize::from(on);
            number
        };
        hunk.lines.push(Line {
            kind,
            old: numbered(
                matches!(kind, LineKind::Context | LineKind::Removed),
                &mut old,
            ),
            new: numbered(
                matches!(kind, LineKind::Context | LineKind::Added),
                &mut new,
            ),
            text: text.to_string(),
            mark: (0, 0),
        });
    }
    if opens_on_a_later_function(&hunk.lines) {
        hunk.name.clear();
    }
    mark_edits(&mut hunk.lines);
    hunk
}

/// Mark what changed in each line of a run of removed lines replaced by as
/// many added ones, the first with the first: lines edited in place.
fn mark_edits(lines: &mut [Line]) {
    let run = |lines: &[Line], kind| lines.iter().take_while(|line| line.kind == kind).count();
    let mut at = 0;
    while at < lines.len() {
        let removed = run(&lines[at..], LineKind::Removed);
        // What git notes of a last line with no newline at its end.
        let noted = run(&lines[at + removed..], LineKind::Note);
        let added = run(&lines[at + removed + noted..], LineKind::Added);
        // A run replaced by one of another length is not lines edited in place.
        let pairs = if removed == added { removed } else { 0 };
        for pair in 0..pairs {
            let (old, new) = (at + pair, at + removed + noted + pair);
            if let Some([was, is]) = edited(&lines[old].text, &lines[new].text) {
                lines[old].mark = was;
                lines[new].mark = is;
            }
        }
        at += (removed + noted + added).max(1);
    }
}

/// What differs between `old` and `new`, as where it starts and how long it
/// is in each: the part between what the two start and end alike. None when
/// that is more than half of either, its indentation apart, which is a line
/// replaced rather than edited; none for lines of other than ASCII, whose
/// columns the viewer could not count.
fn edited(old: &str, new: &str) -> Option<[(usize, usize); 2]> {
    if !old.is_ascii() || !new.is_ascii() {
        return None;
    }
    let (was, is) = (old.as_bytes(), new.as_bytes());
    let alike =
        |pairs: &mut dyn Iterator<Item = (&u8, &u8)>| pairs.take_while(|(a, b)| a == b).count();
    let start = alike(&mut was.iter().zip(is));
    let rest = was.len().min(is.len()) - start;
    let end = alike(&mut was.iter().rev().zip(is.iter().rev()).take(rest));
    let spans = [
        (start, was.len() - start - end),
        (start, is.len() - start - end),
    ];
    let lesser = |(_, len): (usize, usize), line: &str| len * 2 <= line.trim_start().len();
    (lesser(spans[0], old) && lesser(spans[1], new)).then_some(spans)
}

/// The hunk `text` is, from its `@@` header down; none for what stands in
/// for a whole file, which has no such header.
pub(crate) fn hunk_of(text: &str) -> Option<Hunk> {
    let mut lines = text.lines().peekable();
    let header = lines.next_if(|line| line.starts_with("@@ "))?;
    Some(hunk(header, &mut lines))
}

/// Whether a line before the first change starts as a function does to git
/// with no pattern of the language: a letter, `_` or `$` in its first
/// column. Git names the last such line above the hunk, which is then the
/// function before the one changed.
fn opens_on_a_later_function(lines: &[Line]) -> bool {
    let leading = lines
        .iter()
        .take_while(|line| line.kind == LineKind::Context);
    let mut starts = leading.filter_map(|line| line.text.chars().next());
    starts.any(|first| first.is_alphabetic() || first == '_' || first == '$')
}

/// The text of an untracked file at `path`: every line of it added, or a
/// word in brackets for one that is not shown.
fn untracked(path: &str, lines: &mut Peekable<Lines>) -> FileDiff {
    let mut file = FileDiff::new(path.to_string());
    file.change = Change::Untracked;
    let mut added = Vec::new();
    while let Some(line) = lines.next_if(|line| !starts_file(line)) {
        match line.strip_prefix('+') {
            Some(text) => added.push(Line {
                kind: LineKind::Added,
                old: None,
                new: Some(added.len() + 1),
                text: text.to_string(),
                mark: (0, 0),
            }),
            None if line == "..." => file.remark("cut short"),
            None => file.remark(line.trim()),
        }
    }
    if !added.is_empty() {
        file.hunks.push(Hunk {
            new_start: 1,
            new_len: added.len(),
            lines: added,
            ..Hunk::default()
        });
    }
    file
}

#[cfg(test)]
#[path = "diff_test.rs"]
mod tests;
