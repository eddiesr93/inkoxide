<script lang="ts">
  import type { PageInfo, PropsByComponent } from '@inkoxide/tree';
  import type { Snippet } from 'svelte';

  import { enter } from '../table.ts';

  type Props = Omit<PropsByComponent['Link'], 'children' | 'render'> & {
    class?: unknown;
    children?: Snippet;
    render?: Snippet<[PageInfo]>;
  };

  let { children, render, ...props }: Props = $props();
  // svelte-ignore state_referenced_locally
  const id = enter('ink-link', props, render);
</script>

<ink-link data-ink={id}>{@render children?.()}</ink-link>
