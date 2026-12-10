<script lang="ts">
  import type { PageInfo } from '@inkoxide/tree';
  import { setContext, type Snippet } from 'svelte';

  import { PAGE } from '../table.ts';

  let { snippet, page }: { snippet: Snippet<[PageInfo]>; page: PageInfo } = $props();
  // svelte-ignore state_referenced_locally
  setContext(PAGE, page);
</script>

{@render snippet(page)}
