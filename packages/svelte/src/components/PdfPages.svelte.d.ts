import type { PageInfo, PropsByComponent } from '@inkoxide/tree';
import type { Component, Snippet } from 'svelte';

/** The props of `<PdfPages>`. */
type Props = Omit<PropsByComponent['PdfPages'], 'children' | 'render'> & {
  class?: unknown;
  children?: Snippet;
  render?: Snippet<[PageInfo]>;
};

declare const PdfPages: Component<Props>;
export default PdfPages;
