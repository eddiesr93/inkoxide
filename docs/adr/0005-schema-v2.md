# 5. Document schema version 2, and no version 1

Status: accepted, 2026-12-13; for 2.0.0.

## Context

Schema version 1 grew from 2.0.0 to 2.8.0 of `@inkoxide/schema` one feature at a time, each
addition compatible with what was there. Nothing in it exists only for compatibility, but the
shapes it collected disagree with each other:

- A text run takes exactly one of eight content keys (`text`, `placeholder`, `pageOf`,
  `bookmarkTitle`, `leader`, `image`, `note`, `attachment`), so the schema checks a `oneOf` that
  grows with each kind; and every run repeats `font` and `size`, even one that shows an image.
- `verticalAlign` is a cell's alignment in `Style` and a run's shift in a text run, with two
  enums.
- Enum values are kebab-case where they come from CSS (`flex-start`, `pre-wrap`) and camelCase
  where Inkoxide named them (`lineThrough`, `textTop`), so `decoration` spells CSS's
  `line-through` its own way.
- A box rotates with `rotate` or with `transform`; edge properties take a scalar or an object
  depending on the property, in different units; points are `{x, y}` or `[x, y]`; a page's
  `margin` and `background` differ from a box's `margin` and `backgroundColor`; an image source is
  declared four times; lengths have different bounds for the same quantity; a table row has its
  own styling keys; some nodes wrap their payload in an object and others do not.
- Colours are `[r, g, b, a]` arrays only, which a person writing a document by hand must
  convert.

2.0 is a major version of every package, the release that breaks what needs breaking.

## Decision

**Version 2 of the document schema**, `document.v2.json` in `@inkoxide/schema` 3.0.0, fixes the
disagreements above:

- A text run has a `kind`, and inherits `font`, `size` and `color` from its text node unless it
  sets them. Page numbers, page references and the total are kinds of run, as bookmark titles,
  leaders, images, notes and attachments are.
- `verticalAlign` is a run's; a cell aligns its content with a property of its own.
- Enum values are CSS's keywords where CSS has the concept, camelCase only for Inkoxide's own.
- One way to rotate (`transform`), one shape for edges (a value, or `{top, right, bottom, left}`)
  with the same units for properties of the same name, one shape for points, one image source,
  one bound per kind of length; a page's `margin` and `backgroundColor` as a box's; a table row's
  `style`; nodes that carry a payload carry it the same way.
- Colours are `[r, g, b, a]` arrays or CSS colour strings (`#1e40af`, `rgb(…)`).

**The engine reads version 2 only.** A version 1 document is `UNSUPPORTED_VERSION`, whose message
says that it needs Inkoxide 1.x and points to the migration guide. Version 1 gets no fixes once
2.0.0 is released.

## Consequences

- Every stored version 1 document must be rewritten for 2.0, by hand or by the application that
  generates it; the migration guide maps each version 1 shape to its version 2 shape. Templates
  written with the front ends need no change for the schema, since the front ends build the
  document.
- `@inkoxide/schema` 2.x keeps `document.v1.json`; 3.0.0 has `document.v2.json` only.
- The engine's deserializer, its validation rules and their tests, the builder in
  `@inkoxide/tree`, the fixtures and `docs/SCHEMA.md` change together, in one pull request per
  change, each one leaving the repository green.

## Alternatives

- **Reading both versions**, version 1 upgraded internally: no stored document breaks, at the
  cost of a converter and two schemas to keep for the whole 2.x line.
- **A converter only** (a function or CLI command from version 1 to 2): applications would
  convert once instead of rewriting, at the same cost of keeping version 1's types.
- **The debatable changes too**: per-node style types, a field type per kind, `position: fixed`,
  dropping `spacer` and `pageBreak`, one annotation kind. Each is a larger change for a smaller
  gain, and can come in a later major version.
- **camelCase everywhere**: consistent with the keys, but CSS's spelling is what people who know
  CSS, and the Tailwind classes Inkoxide reads, already write.
