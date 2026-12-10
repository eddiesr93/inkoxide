import type { PageInfo, PropsByComponent } from '@inkoxide/tree';
import type { Component, Snippet } from 'svelte';

/** The props of `<Table>`. */
type Props = Omit<PropsByComponent['Table'], 'children' | 'render'> & {
  class?: unknown;
  children?: Snippet;
  render?: Snippet<[PageInfo]>;
};

declare const Table: Component<Props>;
export default Table;
