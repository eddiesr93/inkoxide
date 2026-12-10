import type { PageInfo, PropsByComponent } from '@inkoxide/tree';
import type { Component, Snippet } from 'svelte';

/** The props of `<Checkbox>`. */
type Props = Omit<PropsByComponent['Checkbox'], 'children' | 'render'> & {
  class?: unknown;
  children?: Snippet;
  render?: Snippet<[PageInfo]>;
};

declare const Checkbox: Component<Props>;
export default Checkbox;
