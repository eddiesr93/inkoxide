import type { PageInfo, PropsByComponent } from '@inkoxide/tree';
import type { Component, Snippet } from 'svelte';

/** The props of `<Footer>`. */
type Props = Omit<PropsByComponent['Footer'], 'children' | 'render'> & {
  class?: unknown;
  children?: Snippet;
  render?: Snippet<[PageInfo]>;
};

declare const Footer: Component<Props>;
export default Footer;
