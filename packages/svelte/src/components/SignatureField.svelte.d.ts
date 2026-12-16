import type { PageInfo, PropsByComponent } from '@inkoxide/tree';
import type { Component, Snippet } from 'svelte';

/** The props of `<SignatureField>`. */
type Props = Omit<PropsByComponent['SignatureField'], 'children' | 'render'> & {
  class?: unknown;
  children?: Snippet;
  render?: Snippet<[PageInfo]>;
};

declare const SignatureField: Component<Props>;
export default SignatureField;
