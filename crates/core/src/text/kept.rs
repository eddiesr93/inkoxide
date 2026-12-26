//! Shaped words that outlive their render.
//!
//! Renders of one process mostly draw with the same fonts, and repeat
//! words: the labels of an invoice are those of the next one. What a word
//! shapes to depends on the font, the features, the direction and its
//! text, so a render leaves its words for the next one with the same
//! fonts. Glyph → text mappings and missing characters belong to a render:
//! each records them again for the words it uses, in the order it meets
//! them, as if it had shaped them.
//!
//! A render takes a whole set of words and gives it back, so no lock is
//! held while text is shaped, and two renders at once have a set each.

use std::sync::{Mutex, PoisonError};

use super::prepare::Shapes;

/// Most sets of words kept: one for each thread shaping at once on
/// ordinary machines.
const MAX_SETS: usize = 16;

/// What tells the fonts of a render from those of another: of each, in
/// order, its digest, and whether it stands in for one not registered.
pub(super) type FontsId = Box<[([u8; 32], bool)]>;

/// The sets of words renders have left, the last used at the end.
pub(crate) static WORDS: Kept = Kept(Mutex::new(Vec::new()));

/// See [`WORDS`].
pub(crate) struct Kept(Mutex<Vec<(FontsId, Shapes)>>);

impl Kept {
    /// The last words left for the fonts `id`, if any.
    pub(super) fn take(&self, id: &FontsId) -> Option<Shapes> {
        let mut sets = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let at = sets.iter().rposition(|(of, _)| of == id)?;
        Some(sets.remove(at).1)
    }

    /// Leaves `shapes` for a later render with the fonts `id`.
    pub(super) fn leave(&self, id: FontsId, shapes: Shapes) {
        let mut sets = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let oldest = (sets.len() >= MAX_SETS).then(|| sets.remove(0));
        sets.push((id, shapes));
        drop(sets);
        drop(oldest);
    }

    /// Forgets every word.
    pub fn clear(&self) {
        let sets = std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner));
        drop(sets);
    }
}
