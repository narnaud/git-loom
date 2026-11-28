//! Where everything on the board is (Spec 024): the tree rows of a session
//! placed as pieces and lines, with no window.

use crate::session::tree::{Row, RowKind, STACK_JOINT};

/// A commit's own line; an open card lists its files under it.
pub(crate) const CARD_H: f32 = 30.0;
// A file's line, and the room under the last one of a card.
const CHIP_H: f32 = 24.0;
const CARD_FOOT: f32 = 6.0;
/// A name's line: a branch's at the top of its frame, and those at the two
/// ends of the trunk.
const HEAD_H: f32 = 30.0;
// What a frame needs to read, and what it stops gaining from.
const FRAME_MIN: f32 = 280.0;
const FRAME_MAX: f32 = 560.0;
// Inside a frame, from its left edge: where its thread runs, and where its
// names and its cards start.
const THREAD: f32 = 16.0;
const CARD_X: f32 = 32.0;
/// Over and under the names of a frame.
const HEAD_PAD: f32 = 4.0;
/// Right of what a frame holds, and under its cards.
const FRAME_PAD: f32 = 8.0;
// Between two cards: in a frame, and on the trunk.
const GAP: f32 = 4.0;
const LOOSE_GAP: f32 = 6.0;
/// Margin around the board.
const PAD: f32 = 16.0;
// From the margin: where the trunk runs, and where frames and loose cards
// start.
const TRUNK: f32 = 6.0;
const INSET: f32 = 26.0;
/// Between two blocks.
const BLOCK_GAP: f32 = 10.0;
// Where the trunk starts, and where the first piece under its tip goes.
const TIP: f32 = 27.0;
const TOP: f32 = 50.0;
/// Under the base.
const FOOT: f32 = 16.0;
const LINE_W: f32 = 2.0;
/// How far into a card its edges reach: with half the room beside it, where
/// a commit goes between it and the next.
const EDGE: f32 = 6.0;
/// The most of the room beside a card that the card takes.
const REACH: f32 = 8.0;
// Across a node, the ring of bare ground that sets it off included.
const NODE: f32 = 12.0;
const BASE_NODE: f32 = 14.0;

/// Where on a piece a point is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Zone {
    /// Between a card and the one over it: the gap, and the card's top edge.
    Over,
    On,
    /// Between a card, its files included, and the one under it.
    Under,
}

/// A piece under a point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Hit {
    pub row: usize,
    pub zone: Zone,
    /// Whether the point is on the piece, not in the gap beside it.
    pub inside: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// What a piece of the board stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PieceKind {
    /// The integration branch, naming the tip of its line.
    Tip,
    /// A branch name, heading the frame of the commits it owns.
    Tag,
    /// A commit.
    Card,
    /// A file of an open commit: a line across its card.
    Chip,
    /// The upstream, naming the base the line ends at.
    Base,
    /// Where a branch is made or merged: a row of the trunk, standing for no
    /// row of the tree, where a branch made at the base shows (Spec 001).
    Slot,
}

/// Something the board names, placed on it. A name starts at the left edge
/// of its rectangle: that is how it stands over the cards under it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Piece {
    pub kind: PieceKind,
    /// Index of its row in the tree, which has none for the tip and the slot.
    pub row: Option<usize>,
    pub rect: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LineKind {
    /// A straight stretch: the trunk, or the thread of a branch.
    Thread,
    /// A commit on its line. On the trunk: one no branch owns, the merge
    /// weaving a stack in, or the base.
    Bead,
    /// Where a line starts: a branch name on its thread, the integration
    /// tip on the trunk.
    Ring,
    /// The trunk beside the slot: hollow, no commit being there yet.
    Slot,
    /// The card of one branch. In a stack only the first has its top corners
    /// and only the last its bottom ones: the rest is joined.
    Frame { first: bool, last: bool },
}

/// Something the board draws without naming it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Line {
    pub kind: LineKind,
    pub rect: Rect,
    /// Index of its branch among the rotating thread colors; `None` on the
    /// trunk.
    pub color: Option<usize>,
}

#[derive(Debug, Default, PartialEq)]
pub(crate) struct Board {
    pub pieces: Vec<Piece>,
    /// In drawing order: the trunk, the frames, the threads in them, then
    /// the nodes on both.
    pub lines: Vec<Line>,
    pub width: f32,
    pub height: f32,
}

/// A commit and the files listed under it, as tree rows.
type Card = (usize, Vec<usize>);

/// What the trunk has beside it, as tree rows.
enum Block {
    /// Commits no branch owns, newest first.
    Loose(Vec<Card>),
    /// The branches the tree lists as one stack, the upper one first.
    Stack(Vec<Section>),
}

/// A branch of a stack, as tree rows.
struct Section {
    color: usize,
    /// Whether the branch owns commits, which a merge then weaves in.
    owns: bool,
    /// Its names: several when branches are at the same commit.
    tags: Vec<usize>,
    /// Its commits, newest first.
    cards: Vec<Card>,
}

/// The blocks `rows` list, top down, and the row of the upstream.
fn read(rows: &[Row]) -> (Vec<Block>, Option<usize>) {
    let mut blocks: Vec<Block> = Vec::new();
    // Whether the last block still takes the rows that follow.
    let mut open = false;
    // A branch is colored by its rank, as the tree colors its dots.
    let mut colors = 0;
    let mut upstream = None;
    for (i, row) in rows.iter().enumerate() {
        let last = blocks.last_mut().filter(|_| open);
        match (&row.kind, last) {
            (RowKind::BranchName { range, .. }, last) => {
                // Names at the same commit follow each other.
                let co_located = i > 0 && matches!(rows[i - 1].kind, RowKind::BranchName { .. });
                let section = Section {
                    color: colors,
                    owns: range.is_some(),
                    tags: vec![i],
                    cards: Vec::new(),
                };
                match last {
                    Some(Block::Stack(sections)) if co_located => {
                        let shared = sections.last_mut().expect("a stack has a section");
                        shared.tags.push(i);
                        continue;
                    }
                    Some(Block::Stack(sections)) => sections.push(section),
                    _ => blocks.push(Block::Stack(vec![section])),
                }
                colors += 1;
                open = true;
            }
            (RowKind::Commit { .. }, Some(Block::Stack(sections))) => {
                let section = sections.last_mut().expect("a stack has a section");
                section.cards.push((i, Vec::new()));
            }
            (RowKind::Commit { .. }, Some(Block::Loose(cards))) => cards.push((i, Vec::new())),
            (RowKind::Commit { .. }, None) => {
                blocks.push(Block::Loose(vec![(i, Vec::new())]));
                open = true;
            }
            (RowKind::CommitFile { .. }, Some(block)) => {
                let cards = match block {
                    Block::Loose(cards) => cards.last_mut(),
                    Block::Stack(sections) => sections.last_mut().and_then(|s| s.cards.last_mut()),
                };
                if let Some((_, files)) = cards {
                    files.push(i);
                }
            }
            // The stack goes on with the branch this one is stacked on.
            (RowKind::Spacer(STACK_JOINT), _) => {}
            (RowKind::Upstream { .. }, _) => {
                upstream = Some(i);
                open = false;
            }
            _ => open = false,
        }
    }
    (blocks, upstream)
}

/// A stretch of the line running down `x`, from `top` to `bottom`.
fn stretch(x: f32, top: f32, bottom: f32, color: Option<usize>) -> Line {
    Line {
        kind: LineKind::Thread,
        rect: Rect {
            x: x - LINE_W / 2.0,
            y: top,
            w: LINE_W,
            h: bottom - top,
        },
        color,
    }
}

/// A node `size` across, centered on (`x`, `y`).
fn node(kind: LineKind, x: f32, y: f32, size: f32, color: Option<usize>) -> Line {
    Line {
        kind,
        rect: Rect {
            x: x - size / 2.0,
            y: y - size / 2.0,
            w: size,
            h: size,
        },
        color,
    }
}

impl Board {
    /// Lay `rows` out in a pane `room` wide.
    pub(crate) fn layout(rows: &[Row], room: f32) -> Board {
        let (blocks, upstream) = read(rows);
        let frame_w = (room - PAD * 2.0 - INSET)
            .clamp(FRAME_MIN, FRAME_MAX)
            .floor();
        let trunk = PAD + TRUNK;
        let left = PAD + INSET;
        let mut board = Board {
            width: left + frame_w + PAD,
            ..Board::default()
        };
        board.place(
            PieceKind::Tip,
            None,
            left,
            TIP - HEAD_H / 2.0,
            frame_w,
            HEAD_H,
        );
        let mut frames = Vec::new();
        let mut threads = Vec::new();
        let mut nodes = vec![node(LineKind::Ring, trunk, TIP, NODE, None)];
        let mut y = TOP;
        // Over the first branch, else over the base.
        let slot = |board: &mut Board, nodes: &mut Vec<Line>, y: &mut f32| {
            board.place(PieceKind::Slot, None, left, *y, frame_w, HEAD_H);
            nodes.push(node(LineKind::Slot, trunk, *y + HEAD_H / 2.0, NODE, None));
            *y += HEAD_H + BLOCK_GAP;
        };
        let mut slotted = false;
        for block in &blocks {
            let sections = match block {
                Block::Loose(cards) => {
                    for (card, files) in cards {
                        nodes.push(node(LineKind::Bead, trunk, y + CARD_H / 2.0, NODE, None));
                        y += board.place_card(*card, files, left, y, frame_w) + LOOSE_GAP;
                    }
                    y += BLOCK_GAP - LOOSE_GAP;
                    continue;
                }
                Block::Stack(sections) => sections,
            };
            if !std::mem::replace(&mut slotted, true) {
                slot(&mut board, &mut nodes, &mut y);
            }
            if sections.iter().any(|section| section.owns) {
                let level = y + HEAD_PAD + HEAD_H / 2.0;
                nodes.push(node(LineKind::Bead, trunk, level, NODE, None));
            }
            let thread = left + THREAD;
            let (x, w) = (left + CARD_X, frame_w - CARD_X - FRAME_PAD);
            // The node the thread comes down from, and the color it has
            // from there.
            let mut above: Option<(f32, usize)> = None;
            for (k, section) in sections.iter().enumerate() {
                let color = section.color;
                let top = y;
                let mut marks = Vec::new();
                y += HEAD_PAD;
                for tag in &section.tags {
                    board.place(PieceKind::Tag, Some(*tag), x, y, w, HEAD_H);
                    marks.push((LineKind::Ring, y + HEAD_H / 2.0));
                    y += HEAD_H;
                }
                y += HEAD_PAD;
                if !section.cards.is_empty() {
                    for (card, files) in &section.cards {
                        marks.push((LineKind::Bead, y + CARD_H / 2.0));
                        y += board.place_card(*card, files, x, y, w) + GAP;
                    }
                    y += FRAME_PAD - GAP;
                }
                frames.push(Line {
                    kind: LineKind::Frame {
                        first: k == 0,
                        last: k + 1 == sections.len(),
                    },
                    rect: Rect {
                        x: left,
                        y: top,
                        w: frame_w,
                        h: y - top,
                    },
                    color: Some(color),
                });
                for (kind, at) in marks {
                    if let Some((from, ink)) = above {
                        threads.push(stretch(thread, from, at, Some(ink)));
                    }
                    nodes.push(node(kind, thread, at, NODE, Some(color)));
                    above = Some((at, color));
                }
            }
            y += BLOCK_GAP;
        }

        if !slotted {
            slot(&mut board, &mut nodes, &mut y);
        }
        let base = y + HEAD_H / 2.0;
        if upstream.is_some() {
            board.place(PieceKind::Base, upstream, left, y, frame_w, HEAD_H);
        }
        board.height = y + HEAD_H + FOOT;
        nodes.push(node(LineKind::Bead, trunk, base, BASE_NODE, None));
        board.lines.push(stretch(trunk, TIP, base, None));
        board.lines.append(&mut frames);
        board.lines.append(&mut threads);
        board.lines.append(&mut nodes);
        board
    }

    /// Put the card of the commit at row `card` at (`x`, `y`), `w` wide, the
    /// `files` it lists inside it; returns its height.
    fn place_card(&mut self, card: usize, files: &[usize], x: f32, y: f32, w: f32) -> f32 {
        let h = match files.len() {
            0 => CARD_H,
            n => CARD_H + n as f32 * CHIP_H + CARD_FOOT,
        };
        self.place(PieceKind::Card, Some(card), x, y, w, h);
        let mut line = y + CARD_H;
        for file in files {
            self.place(PieceKind::Chip, Some(*file), x, line, w, CHIP_H);
            line += CHIP_H;
        }
        h
    }

    /// The piece at (`x`, `y`). A card also takes half the room over and
    /// under it, which with its edges is where a commit goes between it and
    /// the next; a file is the card it is in, as nothing lands on a file; the
    /// tip and the slot, standing for no row, are nothing.
    pub(crate) fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        self.find(x, y, false)
    }

    /// [`Board::hit`] for what only goes between cards: a card is over it in
    /// its upper half and under it in the other.
    pub(crate) fn hit_between(&self, x: f32, y: f32) -> Option<Hit> {
        self.find(x, y, true)
    }

    fn find(&self, x: f32, y: f32, halves: bool) -> Option<Hit> {
        let zone = |piece: &Piece| {
            let r = piece.rect;
            if x < r.x || x >= r.x + r.w || piece.kind == PieceKind::Chip {
                return None;
            }
            let inside = y >= r.y && y < r.y + r.h;
            // No piece reaches further: `reach` is worked out only close by.
            if y < r.y - REACH || y >= r.y + r.h + REACH {
                return None;
            }
            if piece.kind != PieceKind::Card {
                return inside.then_some((Zone::On, true));
            }
            let edge = if halves { r.h / 2.0 } else { EDGE };
            let zone =
                if y < r.y - self.reach(piece, false) || y >= r.y + r.h + self.reach(piece, true) {
                    return None;
                } else if y < r.y + edge {
                    Zone::Over
                } else if y >= r.y + r.h - edge {
                    Zone::Under
                } else {
                    Zone::On
                };
            Some((zone, inside))
        };
        let mut pieces = self.pieces.iter().rev();
        let (row, (zone, inside)) = pieces.find_map(|p| zone(p).map(|z| (p.row, z)))?;
        row.map(|row| Hit { row, zone, inside })
    }

    /// Half the room between `piece` and the next piece over it, or under it,
    /// in its column; no more than `REACH`.
    fn reach(&self, piece: &Piece, under: bool) -> f32 {
        let r = piece.rect;
        let column =
            (self.pieces.iter()).filter(|p| p.rect.x < r.x + r.w && r.x < p.rect.x + p.rect.w);
        let rooms = column.map(|p| match under {
            true => p.rect.y - (r.y + r.h),
            false => r.y - (p.rect.y + p.rect.h),
        });
        let room = rooms
            .filter(|room| *room >= 0.0)
            .fold(f32::INFINITY, f32::min);
        (room / 2.0).min(REACH)
    }

    /// The line saying a commit dragged goes over the piece of `row`, or
    /// under it and the files it lists: in the middle of the gap beside it.
    pub(crate) fn beside(&self, row: usize, under: bool) -> Option<Rect> {
        let r = self.pieces.iter().find(|p| p.row == Some(row))?.rect;
        let edge = if under { r.y + r.h } else { r.y };
        // To the next card on that side, when there is one close by.
        let cards = self.pieces.iter().filter(|p| p.kind == PieceKind::Card);
        let gaps = cards.filter(|p| p.rect.x == r.x).map(|p| match under {
            true => p.rect.y - edge,
            false => edge - (p.rect.y + p.rect.h),
        });
        let gap = gaps.filter(|gap| *gap >= 0.0).fold(f32::INFINITY, f32::min);
        let gap = if gap <= LOOSE_GAP { gap } else { GAP };
        let middle = if under {
            edge + gap / 2.0
        } else {
            edge - gap / 2.0
        };
        Some(Rect {
            x: r.x,
            y: middle - LINE_W / 2.0,
            w: r.w,
            h: LINE_W,
        })
    }

    fn place(&mut self, kind: PieceKind, row: Option<usize>, x: f32, y: f32, w: f32, h: f32) {
        let rect = Rect { x, y, w, h };
        self.pieces.push(Piece { kind, row, rect });
    }
}

#[cfg(test)]
#[path = "board_test.rs"]
mod tests;
