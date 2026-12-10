import type { PageInfo, PropsByComponent } from '@inkoxide/tree';
import type { Component, Snippet } from 'svelte';

/** The props of `<TotalPages>`. */
type Props = Omit<PropsByComponent['TotalPages'], 'children' | 'render'> & {
  class?: unknown;
  children?: Snippet;
  render?: Snippet<[PageInfo]>;
};

declare const TotalPages: Component<Props>;
export default TotalPages;
