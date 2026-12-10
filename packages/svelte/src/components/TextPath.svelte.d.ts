import type { PageInfo, PropsByComponent } from '@inkoxide/tree';
import type { Component, Snippet } from 'svelte';

/** The props of `<TextPath>`. */
type Props = Omit<PropsByComponent['TextPath'], 'children' | 'render'> & {
  class?: unknown;
  children?: Snippet;
  render?: Snippet<[PageInfo]>;
};

declare const TextPath: Component<Props>;
export default TextPath;
