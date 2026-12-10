<script lang="ts">
  import type { PageInfo, PropsByComponent } from '@inkoxide/tree';
  import type { Snippet } from 'svelte';

  import { enter } from '../table.ts';

  type Props = Omit<PropsByComponent['Rect'], 'children' | 'render'> & {
    class?: unknown;
    children?: Snippet;
    render?: Snippet<[PageInfo]>;
  };

  let { children, render, ...props }: Props = $props();
  // svelte-ignore state_referenced_locally
  const id = enter('ink-rect', props, render);
</script>

<ink-rect data-ink={id}>{@render children?.()}</ink-rect>
