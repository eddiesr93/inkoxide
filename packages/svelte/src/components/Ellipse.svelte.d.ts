import type { PageInfo, PropsByComponent } from '@inkoxide/tree';
import type { Component, Snippet } from 'svelte';

/** The props of `<Ellipse>`. */
type Props = Omit<PropsByComponent['Ellipse'], 'children' | 'render'> & {
  class?: unknown;
  children?: Snippet;
  render?: Snippet<[PageInfo]>;
};

declare const Ellipse: Component<Props>;
export default Ellipse;
