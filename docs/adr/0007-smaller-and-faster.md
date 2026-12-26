# 7. A smaller and faster engine

Status: accepted, 2026-12-25.

## Context

A profile of 2.0.0 showed where a render's time went: shaping words already shaped, asking layout
the same questions, compressing, and allocating. The PDFs held much that readers do not need, and
the WebAssembly module, most of a page's download, carried parts few documents use.

## Decision

- **Words are kept between renders** (`text/kept.rs`). What a word shapes to depends on the fonts,
  the features, the direction and the text, so a render leaves its words to the next with the same
  fonts. A render takes a whole set and gives it back: no lock is held while text is shaped. What
  belongs to a document, such as its `ToUnicode` maps, is recorded again by each render, so output
  does not depend on what was rendered before.
- **Compression is [sirocco](https://crates.io/crates/sirocco)**, two to three times as fast as
  zlib at the same size. It is a young crate, pinned to an exact version and used only in
  `flate.rs`, so that another can take its place.
- **Printable ASCII is written in codes of one byte**, each its glyph's CID, and other glyphs in
  two (`fonts/codes.rs`). A code depends on the font and the glyph only, so pages are still written
  in parallel.
- **Small objects go into object streams** in every compressed file but PDF/A-1b, which forbids
  them. The root of the page tree does not: `@inkoxide/render` reads the page count from it.
- **TrueType subsets lose their hinting instructions.** Only readers that run them, on
  screens of low resolution, draw text differently. Outlines and widths are untouched.
- **Rare parts are cargo features** (`full` has them all, and is on by default). A document is
  checked for the parts it needs before anything is drawn, and refused with their names
  (`NotLoaded::parts`) rather than rendered without them.
- **Published builds have profiles of their own.** Native packages use `dist` (fat LTO, one codegen
  unit, no symbols) with mimalloc, and the browser modules a standard library rebuilt without panic
  messages. Development builds keep the quick `release` profile.

## Consequences

- The bytes of every PDF change once, with this release. The same input still gives the same bytes.
- Tools that read PDFs as text must read object streams, as every reader since PDF 1.5 does; the
  tests expand them with `fixtures/expand-pdf.mjs`.
- `clear_caches` empties the kept words too.
- A panic in the browser module says `unreachable`, without its message: run the document natively
  to see it.
- Every feature is one more build to test. CI tests two: with everything, and with no part at all.
