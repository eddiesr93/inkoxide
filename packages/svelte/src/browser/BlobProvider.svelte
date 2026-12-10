<script lang="ts">
  import type { BrowserRenderOptions } from '@inkoxide/render/browser';
  import type { Snippet } from 'svelte';

  import { createPdf, type PdfState } from '../helpers.svelte.ts';
  import type { Renderable } from '../template.ts';

  let { document, options, children }: { document: Renderable; options?: BrowserRenderOptions; children: Snippet<[PdfState]> } =
    $props();
  const pdf = createPdf(
    () => document,
    () => options,
  );
</script>

{@render children(pdf)}
