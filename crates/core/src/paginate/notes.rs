//! The room footnotes take from the pages whose lines call them.

use std::collections::{BTreeMap, BTreeSet};

use crate::layout::{NodeIdx, Tree};

/// A footnote, called on a line of a paragraph.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Call {
    pub line: usize,
    /// Flow y of the bottom of that line.
    pub bottom: f32,
    /// Its index in [`Footnotes::heights`].
    pub note: usize,
}

/// The footnotes of a flow, in the order they are called.
#[derive(Debug, Clone, Default)]
pub(crate) struct Footnotes {
    /// The calls of each text node that has any, line by line.
    pub calls: BTreeMap<NodeIdx, Vec<Call>>,
    pub heights: Vec<f32>,
    /// Room above the first note of a page: the line, and the space around
    /// it.
    pub before: f32,
    /// Room between two notes.
    pub gap: f32,
}

/// Some footnotes: how many, and their heights together.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Extra {
    pub count: u32,
    pub sum: f32,
}

impl Extra {
    pub fn plus(self, other: Self) -> Self {
        Self {
            count: self.count + other.count,
            sum: self.sum + other.sum,
        }
    }

    pub fn max(self, other: Self) -> Self {
        if other.sum > self.sum {
            other
        } else {
            self
        }
    }
}

impl Footnotes {
    /// Height of the foot of a page that has the notes `of`.
    pub(super) fn foot(&self, of: Extra) -> f32 {
        if of.count == 0 {
            return 0.0;
        }
        self.before + of.sum + self.gap * (of.count - 1) as f32
    }

    pub(super) fn one(&self, note: usize) -> Extra {
        Extra {
            count: 1,
            sum: self.heights[note],
        }
    }
}

/// The foot of each page while a flow is paginated.
pub(super) struct Feet<'n> {
    pub notes: &'n Footnotes,
    /// The notes of each page.
    pages: BTreeMap<u32, Extra>,
    kept: Kept,
    /// The notes placed, with their pages, in the order they were.
    log: Vec<(u32, usize)>,
    /// Per node: whether a note is called in it.
    noted: Vec<bool>,
}

/// Room kept on pages whatever notes they have.
#[derive(Debug, Clone, Default)]
pub(super) struct Kept {
    /// For the notes the page had when it was cut before.
    floors: BTreeMap<u32, f32>,
    /// On pages of columns, for the notes they are likely to have.
    foreseen: BTreeMap<u32, f32>,
    /// The pages whose content has no room beside its notes: those go on
    /// the next.
    deferred: BTreeSet<u32>,
}

impl Kept {
    fn on(&self, p: u32) -> f32 {
        let of = |m: &BTreeMap<u32, f32>| m.get(&p).copied().unwrap_or(0.0);
        of(&self.floors).max(of(&self.foreseen))
    }
}

/// The notes placed at some point ([`Feet::mark`]).
pub(super) struct Mark {
    len: usize,
    kept: Kept,
}

impl<'n> Feet<'n> {
    pub fn new(notes: &'n Footnotes, tree: &Tree<'_>, kept: Kept) -> Self {
        let mut noted = Vec::new();
        if !notes.calls.is_empty() {
            noted = vec![false; tree.nodes.len()];
            for &i in notes.calls.keys() {
                let mut a = i as usize;
                while !noted[a] {
                    noted[a] = true;
                    a = tree.nodes[a].parent as usize;
                }
            }
        }
        Self {
            notes,
            pages: BTreeMap::new(),
            kept,
            log: Vec::new(),
            noted,
        }
    }

    /// Whether the flow has no footnotes.
    pub fn none(&self) -> bool {
        self.noted.is_empty()
    }

    /// Whether a note is called in node `i`.
    pub fn noted(&self, i: NodeIdx) -> bool {
        self.noted.get(i as usize).copied().unwrap_or(false)
    }

    pub fn calls(&self, i: NodeIdx) -> &'n [Call] {
        self.notes.calls.get(&i).map_or(&[], Vec::as_slice)
    }

    /// The notes called in node `i` down to flow y `until`.
    pub fn called(&self, tree: &Tree<'_>, i: NodeIdx, until: f32) -> Extra {
        let mut out = Extra::default();
        self.each_call(tree, i, |c| {
            if c.bottom <= until {
                out = out.plus(self.notes.one(c.note));
            }
        });
        out
    }

    /// Runs `f` on the calls in node `i`.
    pub fn each_call(&self, tree: &Tree<'_>, i: NodeIdx, mut f: impl FnMut(&Call)) {
        if !self.noted(i) {
            return;
        }
        let mut stack = vec![i];
        while let Some(j) = stack.pop() {
            self.calls(j).iter().for_each(&mut f);
            stack.extend(tree.children(j).filter(|&c| self.noted(c)));
        }
    }

    /// Height of the foot of page `p`.
    pub fn foot(&self, p: u32) -> f32 {
        self.foot_with(p, Extra::default())
    }

    /// Height of the foot of page `p` with `more` notes.
    pub fn foot_with(&self, p: u32, more: Extra) -> f32 {
        if self.none() {
            return 0.0;
        }
        let has = self.pages.get(&p).copied().unwrap_or_default();
        self.notes.foot(has.plus(more)).max(self.kept.on(p))
    }

    /// Whether page `p` has notes.
    pub fn has(&self, p: u32) -> bool {
        self.pages.contains_key(&p)
    }

    pub fn place(&mut self, p: u32, note: usize) {
        let of = self.pages.entry(p).or_default();
        *of = of.plus(self.notes.one(note));
        self.log.push((p, note));
    }

    /// How many notes were placed.
    pub fn len(&self) -> usize {
        self.log.len()
    }

    /// What was placed so far, to go back to ([`rewind`](Self::rewind)).
    pub fn mark(&self) -> Mark {
        Mark {
            len: self.len(),
            kept: self.kept.clone(),
        }
    }

    /// Takes back what was placed after `mark`.
    pub fn rewind(&mut self, mark: &Mark) {
        self.take_back(mark.len);
        self.kept.clone_from(&mark.kept);
    }

    /// Whether room was kept on page `p` for the notes it is likely to have.
    pub fn foreseen(&self, p: u32) -> bool {
        self.kept.foreseen.contains_key(&p) || self.kept.floors.contains_key(&p)
    }

    /// Keeps room on page `p` for the notes `more` too.
    pub fn foresee(&mut self, p: u32, more: Extra) {
        let foot = self.foot_with(p, more);
        self.kept.foreseen.insert(p, foot);
    }

    /// Gives up the room kept on page `p`, which has none for its content
    /// then. Whether there was any.
    pub fn forget(&mut self, p: u32) -> bool {
        let kept = &mut self.kept;
        let had =
            |of: &mut BTreeMap<u32, f32>| of.get_mut(&p).is_some_and(|h| std::mem::take(h) > 0.0);
        let floor = had(&mut kept.floors);
        if floor {
            kept.deferred.insert(p);
        }
        had(&mut kept.foreseen) || floor
    }

    /// Whether the notes called on page `p` go on the next when there is
    /// no room for them.
    pub fn defers(&self, p: u32) -> bool {
        self.kept.deferred.contains(&p)
    }

    /// Takes back the notes placed after the first `len`.
    pub fn take_back(&mut self, len: usize) {
        for (p, note) in self.log.drain(len..).rev() {
            if let Some(of) = self.pages.get_mut(&p) {
                of.count -= 1;
                of.sum -= self.notes.heights[note];
                if of.count == 0 {
                    self.pages.remove(&p);
                }
            }
        }
    }

    /// The room to keep when the flow is paginated again because content
    /// on page `page` is under its notes, `foot` high: that of the pages
    /// before it, as it was, and `foot`.
    pub fn keep(self, page: u32, foot: f32) -> Kept {
        let mut kept = self.kept;
        kept.foreseen.clear();
        kept.deferred.split_off(&page);
        kept.floors.split_off(&page);
        kept.floors.insert(page, foot);
        kept
    }

    /// The last page with notes.
    pub fn last_page(&self) -> Option<u32> {
        self.pages.keys().next_back().copied()
    }

    /// The height of each page's foot, and its notes in the order they are
    /// called.
    pub fn finish(&self) -> (Vec<f32>, BTreeMap<u32, Vec<usize>>) {
        let pages = self.last_page().map_or(0, |p| p + 1);
        let feet = (0..pages).map(|p| self.foot(p)).collect();
        let mut by_page: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
        for &(p, note) in &self.log {
            by_page.entry(p).or_default().push(note);
        }
        for notes in by_page.values_mut() {
            notes.sort_unstable();
        }
        (feet, by_page)
    }
}
