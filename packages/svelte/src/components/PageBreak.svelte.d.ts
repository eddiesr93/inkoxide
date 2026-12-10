import type { PageInfo, PropsByComponent } from '@inkoxide/tree';
import type { Component, Snippet } from 'svelte';

/** The props of `<PageBreak>`. */
type Props = Omit<PropsByComponent['PageBreak'], 'children' | 'render'> & {
  class?: unknown;
  children?: Snippet;
  render?: Snippet<[PageInfo]>;
};

declare const PageBreak: Component<Props>;
export default PageBreak;
