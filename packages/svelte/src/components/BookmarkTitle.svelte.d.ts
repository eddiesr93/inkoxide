import type { PageInfo, PropsByComponent } from '@inkoxide/tree';
import type { Component, Snippet } from 'svelte';

/** The props of `<BookmarkTitle>`. */
type Props = Omit<PropsByComponent['BookmarkTitle'], 'children' | 'render'> & {
  class?: unknown;
  children?: Snippet;
  render?: Snippet<[PageInfo]>;
};

declare const BookmarkTitle: Component<Props>;
export default BookmarkTitle;
