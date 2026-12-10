import type { PageInfo, PropsByComponent } from '@inkoxide/tree';
import type { Component, Snippet } from 'svelte';

/** The props of `<FieldSet>`. */
type Props = Omit<PropsByComponent['FieldSet'], 'children' | 'render'> & {
  class?: unknown;
  children?: Snippet;
  render?: Snippet<[PageInfo]>;
};

declare const FieldSet: Component<Props>;
export default FieldSet;
