import type { PageInfo, PropsByComponent } from '@inkoxide/tree';
import type { Component, Snippet } from 'svelte';

/** The props of `<RadialGradient>`. */
type Props = Omit<PropsByComponent['RadialGradient'], 'children' | 'render'> & {
  class?: unknown;
  children?: Snippet;
  render?: Snippet<[PageInfo]>;
};

declare const RadialGradient: Component<Props>;
export default RadialGradient;
