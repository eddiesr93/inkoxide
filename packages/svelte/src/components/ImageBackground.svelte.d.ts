import type { PageInfo, PropsByComponent } from '@inkoxide/tree';
import type { Component, Snippet } from 'svelte';

/** The props of `<ImageBackground>`. */
type Props = Omit<PropsByComponent['ImageBackground'], 'children' | 'render'> & {
  class?: unknown;
  children?: Snippet;
  render?: Snippet<[PageInfo]>;
};

declare const ImageBackground: Component<Props>;
export default ImageBackground;
