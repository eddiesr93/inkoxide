import type { PageInfo, PropsByComponent } from '@inkoxide/tree';
import type { Component, Snippet } from 'svelte';

/** The props of `<ClipPath>`. */
type Props = Omit<PropsByComponent['ClipPath'], 'children' | 'render'> & {
  class?: unknown;
  children?: Snippet;
  render?: Snippet<[PageInfo]>;
};

declare const ClipPath: Component<Props>;
export default ClipPath;
