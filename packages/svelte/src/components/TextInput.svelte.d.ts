import type { PageInfo, PropsByComponent } from '@inkoxide/tree';
import type { Component, Snippet } from 'svelte';

/** The props of `<TextInput>`. */
type Props = Omit<PropsByComponent['TextInput'], 'children' | 'render'> & {
  class?: unknown;
  children?: Snippet;
  render?: Snippet<[PageInfo]>;
};

declare const TextInput: Component<Props>;
export default TextInput;
