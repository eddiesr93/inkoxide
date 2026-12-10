<script lang="ts">
  import type { PageInfo, PropsByComponent } from '@inkoxide/tree';
  import type { Snippet } from 'svelte';

  import { enter } from '../table.ts';

  type Props = Omit<PropsByComponent['PageNumber'], 'children' | 'render'> & {
    class?: unknown;
    children?: Snippet;
    render?: Snippet<[PageInfo]>;
  };

  let { children, render, ...props }: Props = $props();
  // svelte-ignore state_referenced_locally
  const id = enter('ink-page-number', props, render);
</script>

<ink-page-number data-ink={id}>{@render children?.()}</ink-page-number>
