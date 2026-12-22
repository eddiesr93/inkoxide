/**
 * Builds the TypeScript packages (style, tailwind, tree, render, react, vue, svelte, angular, json,
 * preview, sign, mcp, dev) and writes publish-ready copies into tmp/release/<pkg>/. The workspace stays as it is: its
 * `exports` keep pointing at src/ and its workspace: links stay. Only the staged copies point at
 * dist/ and carry registry versions.
 * `inkoxide` and `@inkoxide/schema` are released by scripts/npm-release.mjs.
 *
 *   node scripts/release/stage.mjs
 *   node scripts/release/stage.mjs --list   # the package names, in publish order
 *
 * Plain Node, no dependencies: TypeScript's own `tsc` does the build.
 */
import { execFileSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { isBuiltin } from 'node:module';
import { dirname, join, relative } from 'node:path';
import { pathToFileURL } from 'node:url';

import { failer, readJson, REPOSITORY_GIT_URL, ROOT, writeJson } from './common.mjs';

const OUT = join(ROOT, 'tmp', 'release');
const TSC = join(ROOT, 'node_modules', 'typescript', 'bin', 'tsc');
const fail = failer('stage');

/**
 * In dependency order: each package only depends on the ones before it. scripts/release/publish.sh
 * publishes them in this order (`--list`). Each entry holds what is particular to the package:
 *
 * - `sideEffects`: false for a package with no import-time side effects (module state only, no
 *   I/O or globals);
 * - `assets`: the fonts and hyphenation patterns of @inkoxide/render;
 * - `svelte`: the package ships Svelte components (`.svelte` files and their `.svelte.d.ts`,
 *   copied as they are, with their imports of `.ts` files pointed at the emitted `.js`);
 * - `built`: files of `src` that a build writes, not in the repository, which must be there;
 * - `vendored`: development dependencies whose code is published inside the package, because their
 *   peer dependencies would limit the versions a project may use;
 * - `extras`: files and directories of packages/<name> published next to `dist`, which its
 *   README links through jsDelivr.
 *
 * Every package publishes its packages/<name>/README.md as its npm README.
 */
const PACKAGES = [
  { name: 'style', sideEffects: false },
  { name: 'tailwind' },
  { name: 'tree', sideEffects: false },
  { name: 'render', assets: true },
  {
    name: 'react',
    vendored: ['react-reconciler', 'react-reconciler-18'],
    extras: ['media', 'GUIDE.md'],
  },
  { name: 'vue', extras: ['GUIDE.md'] },
  { name: 'svelte', svelte: true, extras: ['GUIDE.md'] },
  { name: 'angular', extras: ['GUIDE.md'] },
  { name: 'json' },
  { name: 'preview', extras: ['NOTICE.md'], built: ['inkoxide-preview.wasm'] },
  { name: 'sign' },
  { name: 'mcp' },
  { name: 'dev' },
];

/** Licence files that must ship with the fonts. */
const FONT_LICENCES = ['Inter-OFL.txt', 'NotoSans-OFL.txt', 'RobotoMono-OFL.txt'];

const rootPkg = readJson(join(ROOT, 'package.json'));
const NODE_ENGINE = rootPkg.engines?.node;
if (!NODE_ENGINE) fail('The root package.json has no engines.node.');

function walk(dir) {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) =>
    e.isDirectory() ? walk(join(dir, e.name)) : [join(dir, e.name)],
  );
}

/** Relative `.ts`/`.tsx` specifiers in declaration files become `.js` (tsc keeps them as written). */
function rewriteDeclarations(dist) {
  const spec = /(\bfrom\s*|\bimport\s*\(\s*|\bimport\s+)(['"])(\.{1,2}\/[^'"]*?)\.(ts|tsx|mts|cts)\2/g;
  const ext = { ts: 'js', tsx: 'js', mts: 'mjs', cts: 'cjs' };
  for (const file of walk(dist).filter((f) => f.endsWith('.d.ts'))) {
    const src = readFileSync(file, 'utf8');
    const out = src.replace(spec, (_, lead, q, path, e) => `${lead}${q}${path}.${ext[e]}${q}`);
    if (out !== src) writeFileSync(file, out);
  }
}

/**
 * A module referred to by URL (`new URL('./worker.ts', import.meta.url)`, for a Web Worker) is the
 * emitted `.js` in the emitted JavaScript too; tsc rewrites only import specifiers.
 */
function rewriteModuleUrls(dist) {
  const spec = /(\bnew URL\(\s*)(['"])(\.{1,2}\/[^'"]*?)\.(ts|tsx)\2(\s*,\s*import\.meta\.url\s*\))/g;
  for (const file of walk(dist).filter((f) => f.endsWith('.js'))) {
    const src = readFileSync(file, 'utf8');
    const out = src.replace(spec, (_, lead, q, path, _e, tail) => `${lead}${q}${path}.js${q}${tail}`);
    if (out !== src) writeFileSync(file, out);
  }
}

/** Imports of `.ts` files in the Svelte components become imports of the emitted `.js`. */
function rewriteSvelteImports(dist) {
  const spec = /(\bfrom\s*)(['"])(\.{1,2}\/[^'"]*?)\.ts\2/g;
  for (const file of walk(dist).filter((f) => f.endsWith('.svelte'))) {
    const src = readFileSync(file, 'utf8');
    const out = src.replace(spec, (_, lead, q, path) => `${lead}${q}${path}.js${q}`);
    if (out !== src) writeFileSync(file, out);
  }
}

/** tsc into packages/<pkg>/dist, then the files tsc does not emit (images, unimported JSON). */
function build(name, svelte = false) {
  const dir = join(ROOT, 'packages', name);
  const dist = join(dir, 'dist');
  rmSync(dist, { recursive: true, force: true });
  console.log(`stage: building @inkoxide/${name}`);
  if (name === 'react') {
    execFileSync(process.execPath, [join(ROOT, 'scripts', 'gen-react-version.mjs')], { stdio: 'inherit' });
  }
  execFileSync(process.execPath, [TSC, '-p', join(dir, 'tsconfig.build.json')], { stdio: 'inherit' });
  const src = join(dir, 'src');
  for (const file of walk(src)) {
    if (/\.(ts|tsx|md)$/.test(file) && !file.endsWith('.svelte.d.ts')) continue;
    const target = join(dist, relative(src, file));
    if (existsSync(target)) continue;
    mkdirSync(dirname(target), { recursive: true });
    cpSync(file, target);
  }
  rewriteDeclarations(dist);
  rewriteModuleUrls(dist);
  if (svelte) rewriteSvelteImports(dist);
  if (!existsSync(join(dist, 'index.js')) || !existsSync(join(dist, 'index.d.ts'))) {
    fail(`@inkoxide/${name}: the build produced no dist/index.js and dist/index.d.ts.`);
  }
  return dist;
}

/**
 * Copies the CommonJS builds of React packages (`vendored`) into dist/vendor/<package>, and points
 * the emitted imports of them there. Their `index.js` picks the build by `NODE_ENV`, as bundlers
 * expect; the files are named `.cjs` in a package of ES modules.
 */
function vendor(name, dist, packages) {
  for (const dep of packages) {
    const from = join(ROOT, 'packages', name, 'node_modules', dep);
    const to = join(dist, 'vendor', dep);
    mkdirSync(to, { recursive: true });
    cpSync(join(from, 'LICENSE'), join(to, 'LICENSE'));
    const index = readFileSync(join(from, 'index.js'), 'utf8');
    const renamed = index.replace(/'\.\/cjs\/([\w.-]+)\.js'/g, (_, file) => {
      cpSync(join(from, 'cjs', `${file}.js`), join(to, `${file}.cjs`));
      return `'./${file}.cjs'`;
    });
    if (renamed === index) fail(`${dep}: index.js requires no file of cjs/.`);
    writeFileSync(join(to, 'index.cjs'), renamed);
  }
  const spec = new RegExp(`(\\bfrom\\s*)(['"])(${packages.join('|')})\\2`, 'g');
  for (const file of walk(dist).filter((f) => f.endsWith('.js'))) {
    const src = readFileSync(file, 'utf8');
    const up = relative(dirname(file), join(dist, 'vendor')).replaceAll('\\', '/');
    const out = src.replace(spec, (_, lead, q, dep) => `${lead}${q}${up}/${dep}/index.cjs${q}`);
    if (out !== src) writeFileSync(file, out);
  }
}

/** Bare package names that a package's emitted JS and declarations import. */
function importedPackages(dist) {
  const names = new Set();
  const spec = /(?:\bfrom\s*|\bimport\s*\(\s*|\bimport\s+)['"](@?[a-z0-9][\w./@-]*)['"]/g;
  for (const file of walk(dist).filter((f) => /\.(js|d\.ts)$/.test(f))) {
    const code = readFileSync(file, 'utf8')
      .replace(/\/\*[\s\S]*?\*\//g, '')
      .replace(/^\s*\/\/.*$/gm, '');
    for (const m of code.matchAll(spec)) {
      const s = m[1];
      if (isBuiltin(s)) continue;
      names.add(s.startsWith('@') ? s.split('/').slice(0, 2).join('/') : s.split('/')[0]);
    }
  }
  return names;
}

/** The package directory of each workspace package, by name. */
const WORKSPACE = new Map(
  readdirSync(join(ROOT, 'packages')).flatMap((dir) => {
    const manifest = join(ROOT, 'packages', dir, 'package.json');
    return existsSync(manifest) ? [[readJson(manifest).name, join(ROOT, 'packages', dir)]] : [];
  }),
);

/** The exact registry version for a dependency spec. */
function resolveVersion(dep, spec) {
  if (spec.startsWith('workspace:')) {
    const dir = WORKSPACE.get(dep);
    if (!dir) fail(`${dep} is a workspace dependency but not a package in packages/.`);
    return readJson(join(dir, 'package.json')).version;
  }
  if (!/^\d+\.\d+\.\d+(-[\w.]+)?$/.test(spec)) fail(`${dep}@${spec} is not an exact version.`);
  return spec;
}

function manifest({ name, sideEffects, assets, extras = [] }, pkg, dist) {
  const deps = {};
  for (const [dep, spec] of Object.entries(pkg.dependencies ?? {})) {
    deps[dep] = resolveVersion(dep, spec);
  }
  const peers = {};
  for (const [dep, spec] of Object.entries(pkg.peerDependencies ?? {})) {
    peers[dep] = spec.startsWith('workspace:') ? `^${resolveVersion(dep, spec)}` : spec;
  }
  for (const used of importedPackages(dist)) {
    if (deps[used] || peers[used]) continue;
    const dev = pkg.devDependencies?.[used];
    if (!dev) fail(`@inkoxide/${name} imports ${used}, which is not in its package.json.`);
    deps[used] = resolveVersion(used, dev);
  }
  const exports = {};
  const built = (key, target) => {
    const m = typeof target === 'string' ? /^\.\/src\/(.+)\.tsx?$/.exec(target) : null;
    if (!m) fail(`${pkg.name}: the export "${key}" is not a ./src/*.ts file.`);
    const file = join(dist, `${m[1]}.js`);
    if (!existsSync(file)) fail(`${pkg.name}: the export "${key}" has no ${relative(ROOT, file)}.`);
    return m[1];
  };
  for (const [key, target] of Object.entries(pkg.exports ?? {})) {
    if (key === './*') continue;
    if (typeof target === 'object' && target !== null) {
      const conditions = Object.entries(target);
      if (conditions.at(-1)?.[0] !== 'default')
        fail(`${pkg.name}: the export "${key}" needs a default last.`);
      const entry = { types: `./dist/${built(key, target.default)}.d.ts` };
      for (const [condition, path] of conditions) entry[condition] = `./dist/${built(key, path)}.js`;
      exports[key] = entry;
      continue;
    }
    const file = built(key, target);
    exports[key] = { types: `./dist/${file}.d.ts`, default: `./dist/${file}.js` };
  }
  exports['./package.json'] = './package.json';
  if (pkg.exports?.['./*']) exports['./*'] = './dist/*';
  const subpaths = Object.entries(exports).filter(([k, v]) => k !== '.' && typeof v === 'object');
  const typesVersions = subpaths.length
    ? { '*': Object.fromEntries(subpaths.map(([k, v]) => [k.slice(2), [v.types]])) }
    : undefined;
  const bin = Object.entries(pkg.bin ?? {}).map(([command, target]) => [
    command,
    `./dist/${built(command, target)}.js`,
  ]);
  const out = {
    name: pkg.name,
    version: pkg.version,
    description: pkg.description,
    keywords: pkg.keywords,
    homepage: pkg.homepage,
    ...(pkg.mcpName && { mcpName: pkg.mcpName }),
    license: 'MIT',
    repository: { type: 'git', url: REPOSITORY_GIT_URL, directory: `packages/${name}` },
    type: 'module',
    ...(bin.length > 0 && { bin: Object.fromEntries(bin) }),
    main: './dist/index.js',
    types: './dist/index.d.ts',
    exports,
    ...(typesVersions && { typesVersions }),
    files: ['dist', ...(assets ? ['assets'] : []), ...extras],
    engines: { node: NODE_ENGINE },
  };
  if (sideEffects === false) out.sideEffects = false;
  out.dependencies = Object.fromEntries(Object.entries(deps).sort(([a], [b]) => a.localeCompare(b)));
  if (Object.keys(peers).length > 0) {
    out.peerDependencies = Object.fromEntries(Object.entries(peers).sort(([a], [b]) => a.localeCompare(b)));
  }
  if (pkg.peerDependenciesMeta) out.peerDependenciesMeta = pkg.peerDependenciesMeta;
  return out;
}

/** Fonts, their OFL licences and the hyphenation patterns, for @inkoxide/render. */
async function stageAssets(stageDir, dist) {
  const src = join(ROOT, 'packages', 'render', 'assets');
  const { DEFAULT_FACES } = await import(pathToFileURL(join(dist, 'fonts.js')).href);
  const { HYPHENATION_FILES } = await import(pathToFileURL(join(dist, 'hyphenation.js')).href);
  const fonts = DEFAULT_FACES.map((f) => f.file).filter(Boolean);
  const wanted = [
    ...[...fonts, ...FONT_LICENCES].map((f) => join('fonts', f)),
    ...Object.values(HYPHENATION_FILES).map((f) => join('hyphenation', f)),
  ];
  const missing = wanted.filter((f) => !existsSync(join(src, f)));
  if (missing.length > 0) {
    fail(
      `@inkoxide/render ships its assets, but these are missing from ${src}:\n  ${missing.join('\n  ')}\n` +
        'They come from fixtures/fonts (through the assets/fonts link) and assets/hyphenation.',
    );
  }
  for (const f of wanted) {
    mkdirSync(dirname(join(stageDir, 'assets', f)), { recursive: true });
    cpSync(join(src, f), join(stageDir, 'assets', f));
  }
  writeFileSync(join(stageDir, 'assets', 'NOTICE.md'), ASSETS_NOTICE);
}

const ASSETS_NOTICE = `# Bundled assets

These files are not covered by the package's MIT licence; each keeps its own licence.

| Files | Origin | Licence |
| --- | --- | --- |
| \`fonts/Inter-*.ttf\`, \`fonts/InterDisplay-Bold.otf\` | Inter, by The Inter Project Authors | SIL Open Font License 1.1, \`fonts/Inter-OFL.txt\` |
| \`fonts/NotoSans-Regular.ttf\` | Noto Sans, by The Noto Project Authors | SIL Open Font License 1.1, \`fonts/NotoSans-OFL.txt\` |
| \`fonts/RobotoMono-Regular.ttf\` | Roboto Mono, by The Roboto Mono Project Authors | SIL Open Font License 1.1, \`fonts/RobotoMono-OFL.txt\` |
| \`hyphenation/hyph-en-us.tex\` | hyph-utf8, US English patterns by Gerard D.C. Kuiken | Copying and distribution permitted provided the copyright notice and licence in the file header are preserved; the file is shipped unmodified |
`;

/**
 * npm shows a README without the repository's files, so the screenshots and the docs are
 * published in the package (the entry's `extras`: `media/` and `GUIDE.md`) and
 * linked through jsDelivr, which serves files of npm packages: their links become absolute URLs
 * pinned to this version.
 */
function withPublishedExtras(text, pkg, extras) {
  if (extras.length === 0) return text;
  const base = `https://cdn.jsdelivr.net/npm/${pkg.name}@${pkg.version}/`;
  const names = extras.map((e) => (e.endsWith('.md') ? e : `${e}/`).replace(/[.]/g, '\\.')).join('|');
  return text.replace(new RegExp(`(src="|\\]\\()(${names})`, 'g'), `$1${base}$2`);
}

/** packages/<name>/README.md, the package's npm README. */
function readmePath(name) {
  const own = join(ROOT, 'packages', name, 'README.md');
  if (!existsSync(own))
    fail(`@inkoxide/${name} has no README.md: write packages/${name}/README.md, its npm README.`);
  return own;
}

function readme({ name, extras = [] }, pkg) {
  return withPublishedExtras(readFileSync(readmePath(name), 'utf8'), pkg, extras);
}

/** Files a package's README may link that only reach npm when its entry publishes them. */
const PUBLISHABLE = ['media', 'GUIDE.md'];

async function stage(entry) {
  const { name, assets, extras = [], svelte = false, built = [], vendored = [] } = entry;
  const pkgDir = join(ROOT, 'packages', name);
  const pkg = readJson(join(pkgDir, 'package.json'));
  readmePath(name);
  for (const f of PUBLISHABLE) {
    if (existsSync(join(pkgDir, f)) && !extras.includes(f)) {
      fail(`packages/${name}/${f} exists but is not published: add it to the package's extras in PACKAGES.`);
    }
  }
  for (const f of built) {
    if (!existsSync(join(pkgDir, 'src', f)))
      fail(`packages/${name}/src/${f} is not built: run scripts/build-${name}.sh.`);
  }
  const dist = build(name, svelte);
  if (vendored.length > 0) vendor(name, dist, vendored);
  const stageDir = join(OUT, name);
  rmSync(stageDir, { recursive: true, force: true });
  mkdirSync(stageDir, { recursive: true });
  cpSync(dist, join(stageDir, 'dist'), { recursive: true });
  const out = manifest(entry, pkg, dist);
  if (assets) await stageAssets(stageDir, dist);
  for (const f of extras) {
    if (!existsSync(join(pkgDir, f)))
      fail(`@inkoxide/${name} publishes ${f}, but packages/${name}/${f} is missing.`);
    cpSync(join(pkgDir, f), join(stageDir, f), { recursive: true });
  }
  writeJson(join(stageDir, 'package.json'), out);
  cpSync(join(ROOT, 'LICENSE'), join(stageDir, 'LICENSE'));
  writeFileSync(join(stageDir, 'README.md'), readme(entry, pkg));
  const leftover = Object.entries(out.dependencies).filter(([, v]) => /^(workspace|file|link):/.test(v));
  if (leftover.length > 0) fail(`${pkg.name} still has local dependency specs: ${JSON.stringify(leftover)}`);
  console.log(`stage: ${pkg.name}@${pkg.version} -> ${relative(ROOT, stageDir)}`);
}

if (process.argv.includes('--list')) {
  console.log(PACKAGES.map((p) => p.name).join('\n'));
  process.exit(0);
}
if (!existsSync(TSC)) fail(`${TSC} not found; run pnpm install.`);
mkdirSync(OUT, { recursive: true });
for (const entry of PACKAGES) await stage(entry);
console.log('stage: done');
