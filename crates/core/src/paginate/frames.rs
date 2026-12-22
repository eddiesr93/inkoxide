//! The frames a flow is cut into: pages, or the columns of a box.

use super::PAGED_EPS;

/// The parts of paged space that pages (or columns) show, one below the
/// other: the first of any height, the ones after them all alike.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Frames {
    /// The paged tops of the frames, up to the first of those alike.
    tops: Vec<f32>,
    /// Height of the frames from the last of `tops` on.
    pub h: f32,
    /// The room kept at the bottom of the first frames, for footnotes.
    pub feet: Vec<f32>,
    /// How far above the first frame its content reaches, pulled there by a
    /// negative margin or offset.
    pub above: f32,
}

impl Frames {
    /// Frames all `h` high.
    pub fn uniform(h: f32) -> Self {
        Self::of(&[], h)
    }

    /// Frames as high as `first`, then all `h` high.
    pub fn of(first: &[f32], h: f32) -> Self {
        let mut tops = vec![0.0];
        let mut y = 0.0;
        for f in first {
            y += f;
            tops.push(y);
        }
        Self {
            tops,
            h,
            feet: Vec::new(),
            above: 0.0,
        }
    }

    /// Paged top of frame `f`.
    pub fn top(&self, f: u32) -> f32 {
        let last = self.tops.len() - 1;
        match self.tops.get(f as usize) {
            Some(y) => *y,
            None => self.tops[last] + (f as usize - last) as f32 * self.h,
        }
    }

    /// Height of frame `f`, with its foot.
    pub fn height(&self, f: u32) -> f32 {
        let f = f as usize;
        match (self.tops.get(f), self.tops.get(f + 1)) {
            (Some(a), Some(b)) => b - a,
            _ => self.h,
        }
    }

    fn at(&self, y: f32) -> u32 {
        let last = self.tops.len() - 1;
        let alike = self.tops[last];
        if y < alike {
            return self.tops.partition_point(|t| *t <= y).saturating_sub(1) as u32;
        }
        (((y - alike) / self.h).floor().max(0.0) as u32).saturating_add(last as u32)
    }

    /// The frame that holds paged `y` (a top exactly on a boundary belongs
    /// to the frame below).
    pub fn page_of(&self, y: f32) -> u32 {
        self.at(y + PAGED_EPS)
    }

    /// The frame that holds the content that ends at paged `y` (a bottom
    /// exactly on a boundary belongs to the frame above).
    pub fn page_of_bottom(&self, y: f32) -> u32 {
        self.at(y - PAGED_EPS)
    }

    /// The room kept at the bottom of frame `f`.
    pub fn foot(&self, f: u32) -> f32 {
        self.feet.get(f as usize).copied().unwrap_or(0.0)
    }

    /// How far above its top frame `f` shows content.
    pub fn above(&self, f: u32) -> f32 {
        if f == 0 {
            self.above
        } else {
            0.0
        }
    }

    /// The paged y range frame `f` shows.
    pub fn window(&self, f: u32) -> PageWindow {
        PageWindow {
            top: self.top(f) - self.above(f),
            bottom: self.top(f.saturating_add(1)) - self.foot(f),
        }
    }
}

/// The paged y range `[top, bottom)` one page shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PageWindow {
    pub top: f32,
    pub bottom: f32,
}

impl PageWindow {
    /// Whether content from paged `top`, `height` high, misses the page:
    /// it starts below it or ends above it, give or take a hair.
    pub fn hides(self, top: f32, height: f32) -> bool {
        let above = top + height <= self.top + PAGED_EPS && top < self.top - PAGED_EPS;
        height <= 0.0 || above || top >= self.bottom - PAGED_EPS
    }

    /// Whether content from paged `top` starts on the page: of the pages
    /// something taller than a page is sliced across, the one it starts on.
    pub fn starts(self, top: f32) -> bool {
        top >= self.top - PAGED_EPS && top < self.bottom - PAGED_EPS
    }

    /// Whether something with no height at paged `top` is on the page: it
    /// starts on it, or sits on its bottom edge (after the last content of
    /// a flow, which makes no page of its own).
    pub fn holds(self, top: f32) -> bool {
        self.starts(top) || (top >= self.bottom - PAGED_EPS && top < self.bottom + PAGED_EPS)
    }

    /// The part of `top..bottom` (page coordinates) shown on the page, for
    /// a page whose paged y 0 is at page y `dy`.
    pub fn clip(self, top: f32, bottom: f32, dy: f32) -> (f32, f32) {
        (top.max(self.top + dy), bottom.min(self.bottom + dy))
    }
}
