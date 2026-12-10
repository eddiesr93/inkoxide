import type { PageInfo, PropsByComponent } from '@inkoxide/tree';
import type { Component, Snippet } from 'svelte';

/** The props of `<Path>`. */
type Props = Omit<PropsByComponent['Path'], 'children' | 'render'> & {
  class?: unknown;
  children?: Snippet;
  render?: Snippet<[PageInfo]>;
};

declare const Path: Component<Props>;
export default Path;
