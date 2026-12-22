import type { Instance } from '@inkoxide/tree';
import { Component, createElement, type ErrorInfo, type ReactNode } from 'react';
import Reconciler from 'react-reconciler-18';

import { hostConfig } from './host-config.ts';
import { type Captured, type FiberRoot, type RenderRoot, stackNames, stackOf } from './root.ts';

const CONCURRENT_ROOT = 1;
const DEFAULT_EVENT_PRIORITY = 16;
const noop = () => {};

/** The host config with what React 18 calls otherwise: an update has a payload, made before it. */
const hostConfig18 = {
  ...hostConfig,
  getCurrentEventPriority: (): number => DEFAULT_EVENT_PRIORITY,
  prepareUpdate: (): boolean => true,
  commitUpdate(
    instance: Instance,
    _payload: unknown,
    _type: string,
    _old: unknown,
    next: Record<string, unknown>,
  ): void {
    instance.props = next;
  },
};

let reconciler: ReturnType<typeof Reconciler> | undefined;

interface CatcherProps {
  children?: ReactNode;
  onError(error: unknown, stack: string | null | undefined): void;
}

/** The error the running render threw. */
let thrown: unknown;

/**
 * React 18 tells only an error boundary which components an error came through: this one, around
 * the document, which no stack should name.
 */
class Catcher extends Component<CatcherProps, { failed: boolean }> {
  static displayName = '';
  static getDerivedStateFromError(error: unknown): { failed: boolean } {
    thrown = error;
    return { failed: true };
  }
  override state = { failed: false };
  override componentDidCatch(error: unknown, info: ErrorInfo): void {
    this.props.onError(error, info.componentStack);
  }
  override render(): ReactNode {
    return this.state.failed ? null : this.props.children;
  }
}

/** The error React 18 throws for a component that suspends in a synchronous render. */
const isSuspension = (error: unknown): boolean =>
  error instanceof Error &&
  /^A component suspended while responding to synchronous input|^Minified React error #426;/.test(
    error.message,
  );

/**
 * Runs `render` without what React 18 logs of the error it catches, which the render throws
 * itself: "The above error occurred in …" in development, the error alone in production.
 */
function quietly(render: () => void): void {
  const { error } = console;
  console.error = (...args: unknown[]) => {
    const [first] = args;
    const logged = typeof first === 'string' && first.startsWith('The above error occurred in');
    if (!logged && (first === undefined || first !== thrown)) error.apply(console, args);
  };
  try {
    render();
  } finally {
    console.error = error;
    thrown = undefined;
  }
}

/** `RenderRoot` of React 18. */
export const renderRoot18: RenderRoot = (element, container) => {
  const react = (reconciler ??= Reconciler(hostConfig18));
  let captured: Captured | undefined;
  let suspended: string[] | undefined;
  const onError = (error: unknown, stack: string | null | undefined) => {
    const names = stackNames(stack).filter((name) => name !== Catcher.name);
    if (isSuspension(error)) suspended ??= names;
    else captured ??= { error, componentStack: stackOf(names) };
  };
  const root = react.createContainer(container, CONCURRENT_ROOT, null, false, null, '', noop, null);
  const show = (next: ReactNode) => react.flushSync(() => react.updateContainer(next, root, null, null));
  const wrapped = createElement(Catcher, { onError }, element);
  quietly(() => show(wrapped));
  return {
    root: root as FiberRoot,
    element: wrapped,
    captured,
    ...(suspended && { suspended }),
    unmount: () => show(null),
  };
};
