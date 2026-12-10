import type { PageInfo, PropsByComponent } from '@inkoxide/tree';
import type { Component, Snippet } from 'svelte';

/** The props of `<PageNumber>`. */
type Props = Omit<PropsByComponent['PageNumber'], 'children' | 'render'> & {
  class?: unknown;
  children?: Snippet;
  render?: Snippet<[PageInfo]>;
};

declare const PageNumber: Component<Props>;
export default PageNumber;
