import { type Container, formatStack, hostName, withoutRepeats } from '@inkoxide/tree';
import type { ReactNode } from 'react';

/** An error a render threw, and the components it came through. */
export interface Captured {
  error: unknown;
  componentStack: string | undefined;
}

export interface Fiber {
  tag: number;
  type: unknown;
  elementType: unknown;
  flags: number;
  memoizedState: unknown;
  child: Fiber | null;
  sibling: Fiber | null;
}

export interface FiberRoot {
  current: Fiber & { alternate: Fiber | null; memoizedState: { element?: unknown } | null };
}

/** One rendered element: what React 18 and 19 each do through the reconciler of their own. */
export interface RenderedRoot {
  root: FiberRoot;
  /** The element the root holds: the one given, or the wrapper it was rendered in. */
  element: ReactNode;
  /** The error nothing caught. */
  captured: Captured | undefined;
  /** The names of the components above one that suspended, when React threw an error for it. */
  suspended?: string[];
  unmount(): void;
}

/** Renders `element` into `container`, synchronously. */
export type RenderRoot = (element: ReactNode, container: Container) => RenderedRoot;

/**
 * The names in a component stack, which React prints V8-style
 * (`\n    at Field (/path/Template.tsx:12:3)`), innermost first, with host types shown as
 * component names (`ink-view` → `View`).
 */
export function stackNames(stack: string | null | undefined): string[] {
  const names: string[] = [];
  for (const line of (stack ?? '').split('\n')) {
    const m = /^\s*(?:at|in)\s+([^\s(]+)/.exec(line);
    if (m?.[1]) names.push(hostName(m[1]));
  }
  return withoutRepeats(names);
}

/** `names` as a component stack, in the `
    in Field` form used everywhere else. */
export const stackOf = (names: string[]): string | undefined =>
  names.length ? formatStack(names) : undefined;

/** A component stack of React's in that form. */
export const normalizeStack = (stack: string | null | undefined): string | undefined =>
  stackOf(stackNames(stack));
