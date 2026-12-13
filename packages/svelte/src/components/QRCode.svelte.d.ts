import type { PageInfo, PropsByComponent } from '@inkoxide/tree';
import type { Component, Snippet } from 'svelte';

/** The props of `<QRCode>`. */
type Props = Omit<PropsByComponent['QRCode'], 'children' | 'render'> & {
  class?: unknown;
  children?: Snippet;
  render?: Snippet<[PageInfo]>;
};

declare const QRCode: Component<Props>;
export default QRCode;
