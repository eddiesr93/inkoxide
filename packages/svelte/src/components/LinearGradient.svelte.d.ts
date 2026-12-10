import type { PageInfo, PropsByComponent } from '@inkoxide/tree';
import type { Component, Snippet } from 'svelte';

/** The props of `<LinearGradient>`. */
type Props = Omit<PropsByComponent['LinearGradient'], 'children' | 'render'> & {
  class?: unknown;
  children?: Snippet;
  render?: Snippet<[PageInfo]>;
};

declare const LinearGradient: Component<Props>;
export default LinearGradient;
