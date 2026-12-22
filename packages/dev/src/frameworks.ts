import { existsSync, readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, extname, join } from 'node:path';
import { pathToFileURL } from 'node:url';

import type { Plugin } from 'vite';

export const FRAMEWORKS = ['react', 'vue', 'svelte', 'json'] as const;
export type Framework = (typeof FRAMEWORKS)[number];

const BY_EXTENSION: Readonly<Record<string, Framework>> = {
  '.vue': 'vue',
  '.svelte': 'svelte',
  '.json': 'json',
};

/** Extensions of the files that can be templates. */
export const EXTENSIONS: readonly string[] = ['.tsx', '.jsx', '.ts', '.js', '.vue', '.svelte', '.json'];

/** Whether code in `root` finds the package `name`: `node_modules/name` there or above. */
export function isInstalled(root: string, name: string): boolean {
  for (let dir = root; ; dir = dirname(dir)) {
    if (existsSync(join(dir, 'node_modules', name))) return true;
    if (dirname(dir) === dir) return false;
  }
}

/**
 * The framework of the template `file`: that of its extension, of the front end it imports, or of
 * the only one installed. Throws when none of them tells.
 */
export function frameworkOf(file: string, root: string): Framework {
  const known = BY_EXTENSION[extname(file)];
  if (known) return known;
  const imported = /['"]@inkoxide\/(react|vue|svelte|json)(?:\/[\w-]+)?['"]/.exec(readFileSync(file, 'utf8'));
  if (imported) return imported[1] as Framework;
  const installed = FRAMEWORKS.filter((f) => isInstalled(root, `@inkoxide/${f}`));
  if (installed.length === 1) return installed[0] as Framework;
  throw new Error(
    installed.length === 0
      ? `No Inkoxide front end is installed in ${root}: npm install @inkoxide/react (or vue, svelte, json).`
      : `${file} imports no front end, and ${installed.map((f) => `@inkoxide/${f}`).join(' and ')} are installed: say which with --framework.`,
  );
}

const DOCUMENT: Readonly<Record<Framework, string>> = {
  react: 'isValidElement(it) ? it : createElement(it, props)',
  vue: 'isVNode(it) ? it : h(it, props)',
  svelte: "typeof it === 'function' ? { component: it, props } : it",
  json: "typeof it === 'function' ? it(props) : it",
};

/** The code of the module that renders the templates of `framework`, run in the project. */
export function rendererCode(framework: Framework): string {
  const reexport = (name: string, module: string) => `export { ${name} } from ${JSON.stringify(module)};`;
  const front = `@inkoxide/${framework}`;
  return [
    framework === 'react' && `import { createElement, isValidElement } from ${JSON.stringify(framework)};`,
    framework === 'vue' && `import { h, isVNode } from ${JSON.stringify(framework)};`,
    reexport('renderToResult', front),
    reexport('generate', framework === 'json' ? front : `${front}/templates`),
    `export const documentOf = (it, props) => ${DOCUMENT[framework]};`,
  ]
    .filter(Boolean)
    .join('\n');
}

/** The Vite plugins the templates of `framework` need, from the project. */
export async function pluginsFor(framework: Framework, root: string): Promise<Plugin[]> {
  const load = async (name: string) => {
    const pkg = name.split('/').slice(0, 2).join('/');
    if (!isInstalled(root, pkg))
      throw new Error(`Templates of ${framework} need ${pkg}: npm install --save-dev ${pkg}`);
    const file = createRequire(join(root, 'package.json')).resolve(name);
    return (await import(pathToFileURL(file).href)) as Record<string, (...args: unknown[]) => unknown>;
  };
  if (framework === 'vue') {
    const { default: vue } = await load('@vitejs/plugin-vue');
    const { pdfTemplates } = await load('@inkoxide/vue/vite');
    return [pdfTemplates?.(vue?.())] as Plugin[];
  }
  if (framework === 'svelte') {
    const { svelte } = await load('@sveltejs/vite-plugin-svelte');
    return [svelte?.({ configFile: false })].flat() as Plugin[];
  }
  return [];
}
