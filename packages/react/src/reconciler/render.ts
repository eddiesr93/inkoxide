import {
  type Container,
  formatStack,
  type HostType,
  hostName,
  TemplateError,
  templateError,
} from '@inkoxide/tree';
import { type ReactNode, version } from 'react';

import { RenderCall } from '../page.ts';
import { fiberNames, nameOf } from './fiber.ts';
import { renderRoot18 } from './react-18.ts';
import { renderRoot19 } from './react-19.ts';
import type { Fiber, RenderedRoot } from './root.ts';

export { normalizeStack } from './root.ts';

const renderRoot = version.startsWith('18.') ? renderRoot18 : renderRoot19;

const SUSPENSE_COMPONENT = 13;
const LAZY_COMPONENT = 16;
const INCOMPLETE = 32768;

/** The first fiber of a tree, depth first, for which `test` holds and for none of its descendants. */
function innermost(f: Fiber | null, test: (f: Fiber) => boolean): Fiber | undefined {
  for (; f; f = f.sibling) {
    const inner = innermost(f.child, test);
    if (inner) return inner;
    if (test(f)) return f;
  }
  return undefined;
}

/**
 * What suspended, as the message names it (`Chart`, `A lazy component`, `The render prop of
 * <Text>`), and the name the component stack lacks, if any: a lazy component's is not in it.
 */
function suspender(f: Fiber, parent: HostType | undefined): { what: string; missing?: string } {
  if (f.tag === LAZY_COMPONENT) {
    const name = (f.elementType as { displayName?: unknown } | null)?.displayName;
    return typeof name === 'string' && name ? { what: name, missing: name } : { what: 'A lazy component' };
  }
  if (f.type === RenderCall && parent !== undefined) {
    return { what: `The render prop of <${hostName(parent)}>` };
  }
  return { what: nameOf(f) ?? 'A component' };
}

/**
 * The error for a render that suspended (`use()` of a promise, a lazy component): with no
 * `<Suspense>` boundary nothing commits, and the component that suspended is the innermost
 * unfinished fiber of the render; with one, the boundary commits its fallback, and React keeps no
 * trace of the component that suspended. `parent` is the host type a `render` prop renders into.
 */
function suspension(
  { root, element, suspended }: RenderedRoot,
  parent: HostType | undefined,
): TemplateError | undefined {
  const advice =
    'Suspense, use() with a promise and lazy components are not supported: a template renders once, synchronously. Load the data first and pass it in as props.';
  if (suspended) {
    const [name = 'A component'] = suspended;
    const inRender = name === RenderCall.name && parent !== undefined;
    const what = inRender
      ? `The render prop of <${hostName(parent)}>`
      : name === 'Lazy'
        ? 'A lazy component'
        : name;
    return new TemplateError(`${what} suspended. ${advice}`, {
      kind: 'render',
      componentStack: formatStack(suspended),
    });
  }
  if (root.current.memoizedState?.element !== element) {
    const at = innermost(root.current.alternate?.child ?? null, (f) => (f.flags & INCOMPLETE) !== 0);
    if (!at) return undefined;
    const { what, missing } = suspender(at, parent);
    const names = [...fiberNames(at)];
    if (missing !== undefined) names.unshift(missing);
    return new TemplateError(`${what} suspended. ${advice}`, {
      kind: 'render',
      componentStack: formatStack(names),
    });
  }
  const boundary = innermost(
    root.current.child,
    (f) => f.tag === SUSPENSE_COMPONENT && f.memoizedState !== null,
  );
  if (!boundary) return undefined;
  return new TemplateError(
    `A component inside <Suspense> suspended, so the document would show its fallback. ${advice}`,
    { kind: 'render', componentStack: formatStack(['Suspense', ...fiberNames(boundary)]) },
  );
}

/**
 * Renders a React element into plain host instances, synchronously: one sync update, flushed,
 * then the container is read. Hooks and context work; a render that suspends is an error, and
 * effects must not be relied on (their state updates never reach the document). The container's
 * `dispose` unmounts the root; a render that fails is unmounted at once.
 */
export function renderToInstances(element: ReactNode, parent?: HostType): Container {
  const container: Container = parent === undefined ? { children: [] } : { children: [], parent };
  const rendered = renderRoot(element, container);
  const { captured, unmount } = rendered;
  if (captured) {
    unmount();
    throw templateError(captured.error, captured.componentStack);
  }
  const suspended = suspension(rendered, parent);
  if (suspended) {
    unmount();
    throw suspended;
  }
  container.dispose = unmount;
  return container;
}
