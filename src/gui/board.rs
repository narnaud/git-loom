//! What is on the board (Spec 024): the tree rows of a session as pieces,
//! top down, each with how it stands among the others. Where a piece is
//! drawn, and how big, is the window's (`ui/board.slint`).

use crate::session::tree::{Row, RowKind, STACK_JOINT};

/// What a piece of the board stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PieceKind {
    /// The integration branch, naming the tip of its line.
    Tip,
    /// A branch name, heading the frame of the commits it owns.
    Tag,
    /// A commit, which lists its files once open.
    Card,
    /// The upstream, naming the base the line ends at.
    Base,
    /// Where a branch is made or merged: a row of the trunk, standing for no
    /// row of the tree, where a branch made at the base shows (Spec 001).
    Slot,
}

/// What is across the top, or the bottom, of a piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Edge {
    /// Another piece of its frame, or another commit no branch owns.
    Inside,
    /// Another branch of its stack: their frames are joined there.
    Joint,
    /// Nothing of its block: a frame starts, or ends, there.
    End,
}

/// Something the board names.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Piece {
    pub kind: PieceKind,
    /// Index of its row in the tree, which has none for the tip and the slot.
    pub row: Option<usize>,
    /// The files an open card lists, as tree rows.
    pub files: Vec<usize>,
    /// Index of its branch among the rotating thread colors; `None` on the
    /// trunk.
    pub color: Option<usize>,
    /// The color the thread of its stack comes down to it in, that of the
    /// piece over it; `None` where the thread starts.
    pub above: Option<usize>,
    /// Whether that thread goes on under it.
    pub below: bool,
    /// Whether the merge weaving its stack in has its dot on the trunk
    /// beside it.
    pub woven: bool,
    pub top: Edge,
    pub bottom: Edge,
}

impl Piece {
    fn new(kind: PieceKind, row: Option<usize>, color: Option<usize>) -> Piece {
        Piece {
            kind,
            row,
            files: Vec::new(),
            color,
            above: None,
            below: false,
            woven: false,
            top: Edge::Inside,
            bottom: Edge::Inside,
        }
    }

    /// A piece that is all of its block.
    fn alone(kind: PieceKind, row: Option<usize>) -> Piece {
        Piece {
            top: Edge::End,
            bottom: Edge::End,
            ..Piece::new(kind, row, None)
        }
    }
}

#[derive(Debug, Default, PartialEq)]
pub(crate) struct Board {
    /// Top down.
    pub pieces: Vec<Piece>,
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

impl Board {
    /// The pieces `rows` make: the tip, each block, then the base; the slot
    /// over the first branch, else over the base.
    pub(crate) fn layout(rows: &[Row]) -> Board {
        let (blocks, upstream) = read(rows);
        let mut pieces = vec![Piece::alone(PieceKind::Tip, None)];
        let mut slotted = false;
        for block in blocks {
            if matches!(block, Block::Stack(_)) && !std::mem::replace(&mut slotted, true) {
                pieces.push(Piece::alone(PieceKind::Slot, None));
            }
            let start = pieces.len();
            match block {
                Block::Loose(cards) => {
                    for (card, files) in cards {
                        let piece = Piece::new(PieceKind::Card, Some(card), None);
                        pieces.push(Piece { files, ..piece });
                    }
                }
                Block::Stack(sections) => {
                    let woven = sections.iter().any(|section| section.owns);
                    for section in sections {
                        let color = Some(section.color);
                        let first = pieces.len();
                        for tag in section.tags {
                            pieces.push(Piece::new(PieceKind::Tag, Some(tag), color));
                        }
                        for (card, files) in section.cards {
                            let piece = Piece::new(PieceKind::Card, Some(card), color);
                            pieces.push(Piece { files, ..piece });
                        }
                        pieces[first].top = Edge::Joint;
                        pieces.last_mut().expect("its name").bottom = Edge::Joint;
                    }
                    pieces[start].woven = woven;
                    // One thread down the stack, each stretch in the color
                    // of the piece over it.
                    for i in start + 1..pieces.len() {
                        pieces[i].above = pieces[i - 1].color;
                        pieces[i - 1].below = true;
                    }
                }
            }
            pieces[start].top = Edge::End;
            pieces.last_mut().expect("a block has a piece").bottom = Edge::End;
        }
        if !slotted {
            pieces.push(Piece::alone(PieceKind::Slot, None));
        }
        if upstream.is_some() {
            pieces.push(Piece::alone(PieceKind::Base, upstream));
        }
        Board { pieces }
    }

    /// The rows it shows, top down: each piece's, then those of the files
    /// it lists.
    pub(crate) fn rows(&self) -> impl Iterator<Item = usize> + '_ {
        let pieces = self.pieces.iter();
        pieces.flat_map(|piece| piece.row.into_iter().chain(piece.files.iter().copied()))
    }
}

#[cfg(test)]
#[path = "board_test.rs"]
mod tests;
