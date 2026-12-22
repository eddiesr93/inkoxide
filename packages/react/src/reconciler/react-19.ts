import Reconciler from 'react-reconciler';

import { hostConfig } from './host-config.ts';
import { type Captured, type FiberRoot, normalizeStack, type RenderRoot } from './root.ts';

const CONCURRENT_ROOT = 1;
const noop = () => {};

// oxlint-disable-next-line typescript/no-explicit-any -- the reconciler's generic host-config typing is not worth replicating.
const create = () => Reconciler(hostConfig as any);
let reconciler: ReturnType<typeof create> | undefined;

/** `RenderRoot` of React 19. */
export const renderRoot19: RenderRoot = (element, container) => {
  const react = (reconciler ??= create());
  let captured: Captured | undefined;
  const onUncaughtError = (error: unknown, info: { componentStack?: string | null }) => {
    captured ??= { error, componentStack: normalizeStack(info.componentStack) };
  };
  const root = react.createContainer(
    container,
    CONCURRENT_ROOT,
    null,
    false,
    null,
    '',
    onUncaughtError,
    noop,
    noop,
    noop,
    null,
  );
  const show = (next: typeof element) => {
    react.updateContainerSync(next, root, null, null);
    react.flushSyncWork();
  };
  show(element);
  return { root: root as unknown as FiberRoot, element, captured, unmount: () => show(null) };
};
