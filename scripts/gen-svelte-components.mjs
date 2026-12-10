import { writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

import { COMPONENTS, tagName } from '../packages/tree/src/components/index.ts';

const dir = fileURLToPath(new URL('../packages/svelte/src/components/', import.meta.url));

/** The props of a component in Svelte: its own, but `children` and `render`, which are snippets. */
const propsType = (props) => `Omit<${props}, 'children' | 'render'> & {
  class?: unknown;
  children?: Snippet;
  render?: Snippet<[PageInfo]>;
}`;

const imports = `import type { PageInfo, PropsByComponent } from '@inkoxide/tree';`;

for (const name of COMPONENTS) {
  const props = `PropsByComponent['${name}']`;
  const tag = tagName(name);
  writeFileSync(
    `${dir}${name}.svelte`,
    `<script lang="ts">
  ${imports}
  import type { Snippet } from 'svelte';

  import { enter } from '../table.ts';

  type Props = ${propsType(props).replaceAll('\n', '\n  ')};

  let { children, render, ...props }: Props = $props();
  // svelte-ignore state_referenced_locally
  const id = enter('${tag}', props, render);
</script>

<${tag} data-ink={id}>{@render children?.()}</${tag}>
`,
  );
  writeFileSync(
    `${dir}${name}.svelte.d.ts`,
    `${imports}
import type { Component, Snippet } from 'svelte';

/** The props of \`<${name}>\`. */
type Props = ${propsType(props)};

declare const ${name}: Component<Props>;
export default ${name};
`,
  );
}

const exports = COMPONENTS.map((name) => `export { default as ${name} } from './${name}.svelte';\n`).join('');
writeFileSync(`${dir}index.ts`, exports);
