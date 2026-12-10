import type { PageInfo, PropsByComponent } from '@inkoxide/tree';
import type { Component, Snippet } from 'svelte';

/** The props of `<Polyline>`. */
type Props = Omit<PropsByComponent['Polyline'], 'children' | 'render'> & {
  class?: unknown;
  children?: Snippet;
  render?: Snippet<[PageInfo]>;
};

declare const Polyline: Component<Props>;
export default Polyline;
