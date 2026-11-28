use super::*;

const SHOWN: &str = "\
commit 3f2a91c
Author: Demo <demo@example.com>

    Report the longest word

---
 src/stats.rs | 4 ++--
 1 file changed, 2 insertions(+), 2 deletions(-)

diff --git a/src/stats.rs b/src/stats.rs
index 40af1ad..c6d65c3 100644
--- a/src/stats.rs
+++ b/src/stats.rs
@@ -1,4 +1,4 @@
-use crate::parser::parse;
+use crate::parser::parse; // first

 pub fn longest(input: &str) -> Option<&str> {
     parse(input).into_iter().max_by_key(|w| w.len())
@@ -20,5 +20,6 @@ pub fn average(input: &str) -> usize {
     if words.is_empty() {
         return 0;
     }
-    total / words.len()
+    // Rounded down.
+    total / words.len()
 }
";

fn one(text: &str) -> FileDiff {
    let mut files = parse(text).files;
    assert_eq!(files.len(), 1, "{files:?}");
    files.remove(0)
}

fn numbers(hunk: &Hunk) -> Vec<(Option<usize>, Option<usize>)> {
    hunk.lines.iter().map(|line| (line.old, line.new)).collect()
}

#[test]
fn what_git_show_prints_reads_as_its_header_then_each_file() {
    let diff = parse(SHOWN);

    assert_eq!(diff.lead.first().unwrap(), "commit 3f2a91c");
    assert_eq!(diff.lead.len(), 9, "up to the first file");
    assert_eq!(diff.files.len(), 1);
    let file = &diff.files[0];
    assert_eq!(
        (file.change, file.path.as_str()),
        (Change::Modified, "src/stats.rs")
    );
    assert_eq!(file.counts(), (3, 2));
    assert_eq!(file.hunks.len(), 2);
}

#[test]
fn the_lines_of_a_hunk_are_numbered_before_and_after_the_change() {
    let file = one(SHOWN);

    assert_eq!(
        numbers(&file.hunks[0]),
        [
            (Some(1), None),
            (None, Some(1)),
            (Some(2), Some(2)),
            (Some(3), Some(3)),
            (Some(4), Some(4)),
        ]
    );
    let second = &file.hunks[1];
    assert_eq!(
        numbers(second)[3..],
        [
            (Some(23), None),
            (None, Some(23)),
            (None, Some(24)),
            (Some(24), Some(25))
        ]
    );
    assert_eq!(second.lines[3].text, "    total / words.len()");
    assert_eq!(second.lines[3].kind, LineKind::Removed);
}

fn marks(text: &str) -> Vec<(LineKind, &'static str)> {
    let file = one(text);
    let lines = file.hunks[0].lines.iter();
    let marked = lines.map(|line| {
        let (start, len) = line.mark;
        // Leaked for the test to compare against literals.
        let part: &'static str =
            Box::leak(line.text[start..start + len].to_string().into_boxed_str());
        (line.kind, part)
    });
    marked.filter(|(_, part)| !part.is_empty()).collect()
}

fn hunk_of_lines(lines: &str) -> String {
    let count = |sign: char| lines.lines().filter(|line| !line.starts_with(sign)).count();
    format!(
        "diff --git a/a.rs b/a.rs\n--- a/a.rs\n+++ b/a.rs\n@@ -1,{} +1,{} @@\n{lines}",
        count('+'),
        count('-')
    )
}

#[test]
fn a_line_edited_in_place_has_what_changed_in_it_marked() {
    let edit = hunk_of_lines(
        " fn parse(input: &str) -> Vec<&str> {\n-    input.split(' ').collect()\n+    input.split_whitespace().collect()\n }\n",
    );
    assert_eq!(
        marks(&edit),
        [
            (LineKind::Removed, "(' '"),
            (LineKind::Added, "_whitespace(")
        ]
    );

    let insertion = hunk_of_lines("-    words(input).count()\n+    words(input).rev().count()\n");
    assert_eq!(marks(&insertion), [(LineKind::Added, "rev().")]);

    let two = hunk_of_lines("-let a = 1;\n-let b = 2;\n+let a = 10;\n+let b = 20;\n");
    assert_eq!(
        marks(&two),
        [(LineKind::Added, "0"), (LineKind::Added, "0")],
        "the first with the first, the second with the second"
    );
}

#[test]
fn the_last_line_of_a_file_with_no_newline_is_marked_as_any_other() {
    let text = "diff --git a/a.rs b/a.rs
--- a/a.rs
+++ b/a.rs
@@ -1,2 +1,2 @@
 fn total() {
-    count(a) }
\\ No newline at end of file
+    count(a, b) }
\\ No newline at end of file
";
    assert_eq!(marks(text), [(LineKind::Added, ", b")]);
}

#[test]
fn a_line_replaced_rather_than_edited_is_not_marked() {
    let rewritten = hunk_of_lines("-    total / words.len()\n+    words.iter().map(len).sum()\n");
    assert!(marks(&rewritten).is_empty(), "more than half of it changed");

    let uneven = hunk_of_lines("-    one(1)\n+    one(2)\n+    two(2)\n");
    assert!(marks(&uneven).is_empty(), "one line replaced by two");

    let accented = hunk_of_lines("-    let nom = \"café\";\n+    let nom = \"cafés\";\n");
    assert!(marks(&accented).is_empty(), "columns are not counted there");
}

#[test]
fn a_hunk_is_named_by_the_lines_it_covers() {
    let label = |old: (usize, usize), new: (usize, usize), change: Change| {
        let hunk = Hunk {
            old_start: old.0,
            old_len: old.1,
            new_start: new.0,
            new_len: new.1,
            ..Hunk::default()
        };
        hunk.label(change)
    };

    assert_eq!(label((12, 3), (12, 4), Change::Modified), "Lines 12–15");
    assert_eq!(label((7, 1), (7, 1), Change::Modified), "Line 7");
    assert_eq!(label((7, 2), (6, 0), Change::Modified), "After line 6");
    assert_eq!(label((0, 0), (1, 24), Change::Added), "New file, 24 lines");
    assert_eq!(label((0, 0), (1, 1), Change::Untracked), "New file, 1 line");
    assert_eq!(label((1, 9), (0, 0), Change::Deleted), "Deleted, 9 lines");
    let to_an_empty_file = label((0, 0), (1, 1), Change::Modified);
    assert_eq!(to_an_empty_file, "Line 1");
    let emptied = label((1, 9), (0, 0), Change::Modified);
    assert_eq!(emptied, "After line 0");
}

/// Git names the last function line above the hunk: once the hunk opens on
/// the line of the function it changes, that is the one before.
#[test]
fn a_hunk_keeps_the_function_git_names_unless_it_opens_on_a_later_one() {
    let file = one(SHOWN);

    assert_eq!(file.hunks[0].name, "", "git named none");
    assert_eq!(file.hunks[1].name, "pub fn average(input: &str) -> usize {");

    let opening = "\
diff --git a/a.rs b/a.rs
--- a/a.rs
+++ b/a.rs
@@ -7,4 +7,4 @@ pub fn longest(input: &str) -> Option<&str> {
 pub fn average(input: &str) -> usize {
     let words = parse(input);
-    0
+    1
 }
";
    assert_eq!(one(opening).hunks[0].name, "", "it opens on `average`");
}

/// A removed line reading `-- x` starts as a file header does.
#[test]
fn a_line_is_told_from_what_follows_its_hunk_by_the_count_of_the_hunk() {
    let text = "\
diff --git a/notes.md b/notes.md
--- a/notes.md
+++ b/notes.md
@@ -1,2 +1,2 @@
--- a/old heading
+++ b/new heading
 body
\\ No newline at end of file
diff --git a/b.txt b/b.txt
--- a/b.txt
+++ b/b.txt
@@ -1 +1 @@
-one
+two
";
    let files = parse(text).files;

    assert_eq!(files.len(), 2);
    let lines = &files[0].hunks[0].lines;
    assert_eq!(lines[0].text, "-- a/old heading");
    assert_eq!(lines[1].text, "++ b/new heading");
    assert_eq!(lines[3].kind, LineKind::Note);
    assert_eq!(
        files[1].counts(),
        (1, 1),
        "one line each side, no count given"
    );
}

#[test]
fn the_header_of_a_file_says_what_no_hunk_shows() {
    let renamed = "\
diff --git a/src/words.rs b/src/longest.rs
similarity index 100%
rename from src/words.rs
rename to src/longest.rs
";
    let file = one(renamed);
    assert_eq!(
        (file.change, file.path.as_str(), file.from.as_deref()),
        (Change::Renamed, "src/longest.rs", Some("src/words.rs"))
    );
    assert!(file.hunks.is_empty());

    let made = "\
diff --git a/run.sh b/run.sh
new file mode 100755
index 0000000..e69de29
";
    assert_eq!(
        (one(made).change, one(made).path),
        (Change::Added, "run.sh".to_string())
    );

    let gone = "\
diff --git a/old.rs b/old.rs
deleted file mode 100644
--- a/old.rs
+++ /dev/null
@@ -1,2 +0,0 @@
-one
-two
";
    let file = one(gone);
    assert_eq!(
        (file.change, file.path.as_str()),
        (Change::Deleted, "old.rs")
    );
    assert_eq!(file.hunks[0].label(file.change), "Deleted, 2 lines");

    let mode = "\
diff --git a/run.sh b/run.sh
old mode 100644
new mode 100755
";
    assert_eq!(one(mode).note, "mode 100644 → 100755");

    let binary = "\
diff --git a/logo.png b/logo.png
index 1234567..89abcde 100644
Binary files a/logo.png and b/logo.png differ
";
    assert_eq!(
        (one(binary).path, one(binary).note),
        ("logo.png".to_string(), "binary".to_string())
    );
}

#[test]
fn a_path_is_read_whatever_quotes_git_gave_it() {
    let quoted = "\
diff --git \"a/caf\\303\\251 au lait.txt\" \"b/caf\\303\\251 au lait.txt\"
--- \"a/caf\\303\\251 au lait.txt\"\t
+++ \"b/caf\\303\\251 au lait.txt\"\t
@@ -1 +1 @@
-one
+two
";
    assert_eq!(one(quoted).path, "café au lait.txt");

    let escaped = "\
diff --git \"a/\\a\\b\\f\\r\\v\\\"\\\\.txt\" \"b/\\a\\b\\f\\r\\v\\\"\\\\.txt\"
--- \"a/\\a\\b\\f\\r\\v\\\"\\\\.txt\"\t
+++ \"b/\\a\\b\\f\\r\\v\\\"\\\\.txt\"\t
@@ -1 +1 @@
-one
+two
";
    assert_eq!(one(escaped).path, "\x07\x08\x0c\r\x0b\"\\.txt");

    let spaced = "\
diff --git a/my notes.txt b/my notes.txt
--- a/my notes.txt\t
+++ b/my notes.txt\t
@@ -1 +1 @@
-one
+two
";
    assert_eq!(one(spaced).path, "my notes.txt");

    let in_a = "\
diff --git a/a/b.rs b/a/b.rs
--- a/a/b.rs
+++ b/a/b.rs
@@ -1 +1 @@
-one
+two
";
    assert_eq!(one(in_a).path, "a/b.rs", "in a directory `a`");
}

/// A binary file, an empty one and a change of mode have no `---` and `+++`
/// lines to name them: a quoted one was left with no name.
#[test]
fn a_quoted_path_is_read_from_the_line_that_opens_its_file() {
    let binary = "\
diff --git \"a/caf\\303\\251.png\" \"b/caf\\303\\251.png\"
index 1234567..89abcde 100644
Binary files \"a/caf\\303\\251.png\" and \"b/caf\\303\\251.png\" differ
";
    let file = one(binary);
    assert_eq!(
        (file.path.as_str(), file.note.as_str()),
        ("café.png", "binary")
    );

    let empty = "\
diff --git \"a/nouveau \\303\\251.txt\" \"b/nouveau \\303\\251.txt\"
new file mode 100644
index 0000000..e69de29
";
    let file = one(empty);
    assert_eq!(
        (file.path.as_str(), file.change),
        ("nouveau é.txt", Change::Added)
    );

    let escaped = "\
diff --git \"a/say \\\"hi\\\".sh\" \"b/say \\\"hi\\\".sh\"
old mode 100644
new mode 100755
";
    assert_eq!(one(escaped).path, "say \"hi\".sh");
}

/// Under `diff.submodule=log` a submodule has no `diff --git` line: what
/// git says of it went into the header of the file before it.
#[test]
fn a_submodule_listed_by_its_commits_is_a_file_of_its_own() {
    let text = "\
diff --git a/a.rs b/a.rs
--- a/a.rs
+++ b/a.rs
@@ -1 +1 @@
-one
+two
Submodule vendor/sub 1234567..89abcde:
  > Fix the build
  > Add a flag
diff --git a/b.rs b/b.rs
--- a/b.rs
+++ b/b.rs
@@ -1 +1 @@
-one
+two
";
    let diff = parse(text);

    let read: Vec<_> = (diff.files.iter())
        .map(|file| (file.path.as_str(), file.note.as_str()))
        .collect();
    assert_eq!(
        read,
        [
            ("a.rs", ""),
            (
                "vendor/sub",
                "submodule 1234567..89abcde, > Fix the build, > Add a flag"
            ),
            ("b.rs", ""),
        ]
    );
}

#[test]
fn an_untracked_file_reads_as_a_file_added_whole() {
    let text = "untracked file: notes/new.txt\n+one\n+two\n...\n";

    let file = one(text);

    assert_eq!(
        (file.change, file.path.as_str()),
        (Change::Untracked, "notes/new.txt")
    );
    assert_eq!(file.hunks[0].label(file.change), "New file, 2 lines");
    assert_eq!(numbers(&file.hunks[0]), [(None, Some(1)), (None, Some(2))]);
    assert_eq!(file.note, "cut short");
}

#[test]
fn local_changes_read_as_their_tracked_files_then_the_untracked_ones() {
    let text = "\
diff --git a/a.rs b/a.rs
--- a/a.rs
+++ b/a.rs
@@ -1 +1 @@
-one
+two
untracked file: b.txt
+new
";
    let files = parse(text).files;

    let read: Vec<_> = files
        .iter()
        .map(|file| (file.change, file.path.as_str()))
        .collect();
    assert_eq!(
        read,
        [(Change::Modified, "a.rs"), (Change::Untracked, "b.txt")]
    );
}

#[test]
fn the_header_of_git_show_says_who_made_the_commit_when_and_why() {
    let text = "\
commit b2e13ae94516dc0591d783bf9a226ee11ef2362f
Author: Demo <demo@example.com>
Date:   Sun Nov 22 16:37:06 2026 +0100

    Report the average word length
\x20\x20\x20\x20
    Rounded down, as the count is.
    Author: not this line
\x20\x20\x20\x20
    Change-Id: I6194b518140f95c76361b06b4287be416fb0b9d9
---
 src/stats.rs | 5 +++++
 1 file changed, 5 insertions(+)

diff --git a/src/stats.rs b/src/stats.rs
";
    let diff = parse(text);

    let commit = commit(&diff.lead).unwrap();

    assert_eq!(commit.hash, "b2e13ae94516dc0591d783bf9a226ee11ef2362f");
    assert_eq!(commit.author, "Demo");
    assert_eq!(commit.date, "22 Nov 2026, 16:37");
    assert_eq!(
        commit.body,
        ["Rounded down, as the count is.", "Author: not this line"],
        "neither its subject nor its Change-Id"
    );
}

#[test]
fn a_merge_is_read_to_the_end_of_its_message_and_its_combined_diff_as_text() {
    let text = "\
commit 9f0c3a1d2e4b5c6d7e8f9a0b1c2d3e4f5a6b7c8d
Merge: aaa1111 bbb2222
Author: Demo <demo@example.com>
Date:   Sun Nov 22 16:37:06 2026 +0100

    Merge branch 'side'
\x20\x20\x20\x20
    Both sides kept.

 a.rs | 2 +-
 1 file changed, 1 insertion(+), 1 deletion(-)

diff --cc a.rs
index 1,2..3
";

    let commit = commit(&parse(text).lead).unwrap();

    assert_eq!(commit.body, ["Both sides kept."]);
    assert_eq!(commit.rest, ["diff --cc a.rs", "index 1,2..3"]);
}

#[test]
fn text_that_is_not_the_header_of_git_show_is_no_commit() {
    let lead = |text: &str| parse(text).lead;

    assert_eq!(commit(&lead("no changes")), None);
    assert_eq!(commit(&lead("")), None);
    let bare = commit(&lead(
        "commit abc\nAuthor: A\nDate:   someday\n\n    Subject\n",
    ))
    .unwrap();
    assert_eq!((bare.date.as_str(), bare.body.len()), ("someday", 0));
}

#[test]
fn what_is_no_diff_is_all_lead() {
    for text in [
        "no changes",
        "branch has no commits of its own",
        "upstream: origin/main\ncommon base: aaa0000 Initial commit\n0 new commit(s) on the remote",
        "(binary file)",
        "diff --cc a.rs\nindex 1,2..3\n--- a/a.rs\n+++ b/a.rs\n@@@ -1,1 -1,1 +1,1 @@@\n- one\n -two\n++three\n",
    ] {
        let diff = parse(text);
        assert!(diff.files.is_empty(), "{text}");
        assert_eq!(diff.lead.join("\n"), text.trim_end());
    }
}
