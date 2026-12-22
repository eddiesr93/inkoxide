# 6. Python runs the JSON front end in QuickJS

Status: accepted, 2026-12-22.

## Context

Python programs make many of the PDFs there are, and the engine alone does not serve them: it takes
a resolved document tree, with styles in points and fonts by id. What people write, components and
Tailwind classes, is resolved in TypeScript, by `@inkoxide/tree`, `@inkoxide/tailwind` (which runs
the Tailwind compiler) and `@inkoxide/json`.

The ways to have that in Python:

- **Write it again in Python or Rust.** The front ends would then be two, to keep equal in every
  class and message, and the Tailwind compiler would have to be copied too.
- **Run Node beside Python.** Every deployment would need Node, a second process, and a protocol.
- **Run the TypeScript we have, in the package.** It needs a JavaScript engine in the wheel.

## Decision

The wheel carries the JSON front end as one file, and QuickJS to run it. `crates/python`
gives it the engine through the `EngineHost` seam ([ADR 0004](0004-front-ends.md)), as Node and the
browser do. The API is Python's own: a function for each element, written from the table of
`@inkoxide/json`, so that props are typed and complete in editors.

- QuickJS lives on one thread, which only builds trees. Each render runs in the engine on a thread of
  its own, without the GIL, so renders of several threads run side by side.
- A document gives the bytes it gives in Node; a test compares them.
- `Intl` is not in QuickJS. Changes of case by language come from ICU4X; the rest is not used.
- After a fork, the child starts the front end again, registers the fonts again and renders on one
  thread: the threads of its parent are not in it. Waiting uses a condition variable, since macOS
  does not let a forked process wait on the semaphores of Rust's channels.

## Consequences

- A new prop or class is in Python as soon as it is in the JSON front end, after
  `scripts/gen-python-elements.ts`.
- The first render of a process takes some tens of milliseconds more, to load the front end.
- Building trees is slower than in Node, which compiles JavaScript, and is not parallel. Layout and
  writing, most of the work of a large document, are the same.
- No files or URLs are read by name: Python passes bytes or a `Path`.
- There is no source distribution: building needs Rust, Node and the whole repository.
