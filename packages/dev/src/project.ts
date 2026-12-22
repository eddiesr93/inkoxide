import { createServer, type InlineConfig, type Plugin, type ViteDevServer } from 'vite';

import { type Framework, pluginsFor, rendererCode } from './frameworks.ts';

/** What `generate` and `renderToResult` give, as far as the preview needs it. */
export interface Rendered {
  pdf: Uint8Array;
  pages: number;
  warnings: string[];
  fonts: string[];
}

interface Renderer {
  renderToResult(doc: unknown, options?: object): Promise<Rendered>;
  generate(template: unknown, data: unknown, options?: object): Promise<Rendered>;
  documentOf(exported: unknown, props: unknown): unknown;
}

const RENDERER = 'virtual:inkoxide-dev/';

/** The modules `virtual:inkoxide-dev/<framework>`, which import the project's own packages. */
const renderers: Plugin = {
  name: 'inkoxide-dev',
  resolveId: (id) => (id.startsWith(RENDERER) ? id : undefined),
  load: (id) => (id.startsWith(RENDERER) ? rendererCode(id.slice(RENDERER.length) as Framework) : undefined),
};

export interface ProjectOptions {
  /** The folder of the project: its packages and `tsconfig.json` are used. */
  root: string;
  /** The frameworks of the templates. */
  frameworks: readonly Framework[];
  /** A Vite config to use in place of the plugins this package picks. */
  config?: string;
}

/** The templates of a project, compiled by Vite when they are rendered and again when they change. */
export interface Project {
  render(file: string, framework: Framework): Promise<Rendered>;
  /** Calls `changed` when a file of the project is changed, added or removed. */
  watch(changed: () => void): void;
  close(): Promise<void>;
}

export async function openProject({ root, frameworks, config }: ProjectOptions): Promise<Project> {
  const plugins = config ? [] : await Promise.all(frameworks.map((f) => pluginsFor(f, root)));
  const options: InlineConfig = {
    root,
    configFile: config ?? false,
    appType: 'custom',
    logLevel: 'silent',
    clearScreen: false,
    plugins: [renderers, ...plugins.flat()],
    resolve: { tsconfigPaths: true },
    server: { middlewareMode: true, hmr: false, ws: false },
    optimizeDeps: { noDiscovery: true, include: [] },
  };
  const vite = await createServer(options);
  return {
    render: (file, framework) => render(vite, file, framework),
    watch(changed) {
      vite.watcher.on('all', changed);
    },
    close: () => vite.close(),
  };
}

const isTemplate = (it: unknown): boolean =>
  typeof it === 'object' && it !== null && 'Template' in it && 'schema' in it;

async function render(vite: ViteDevServer, file: string, framework: Framework): Promise<Rendered> {
  vite.environments.ssr?.moduleGraph.invalidateAll();
  try {
    const module = await vite.ssrLoadModule(file);
    const { renderToResult, generate, documentOf } = (await vite.ssrLoadModule(
      `${RENDERER}${framework}`,
    )) as Renderer;
    const { previewProps = {}, previewOptions } = module;
    const exported = framework === 'json' && file.endsWith('.json') ? module.default : templateOf(module);
    return isTemplate(exported)
      ? await generate(exported, previewProps, previewOptions)
      : await renderToResult(documentOf(exported, previewProps), previewOptions);
  } catch (e) {
    for (let error = e; error instanceof Error; error = error.cause) vite.ssrFixStacktrace(error);
    throw e;
  }
}

/** What a template file exports: its default, or the only component or template it has. */
function templateOf(module: Record<string, unknown>): unknown {
  if (module.default !== undefined) return module.default;
  const others = Object.entries(module).filter(([name, it]) => /^[A-Z]/.test(name) || isTemplate(it));
  const [only] = others;
  if (others.length === 1 && only) return only[1];
  throw new Error(
    others.length === 0
      ? 'The file exports no template: export default the component that renders the Document.'
      : `The file exports ${others.map(([name]) => name).join(', ')}: make the template to show its default export.`,
  );
}
