import type { PageInfo, PropsByComponent } from '@inkoxide/tree';
import type { Component, Snippet } from 'svelte';

/** The props of `<PageRef>`. */
type Props = Omit<PropsByComponent['PageRef'], 'children' | 'render'> & {
  class?: unknown;
  children?: Snippet;
  render?: Snippet<[PageInfo]>;
};

declare const PageRef: Component<Props>;
export default PageRef;
