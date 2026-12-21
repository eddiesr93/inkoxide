/**
 * What the Python package carries besides the engine, written to the folder given: the front end
 * (`packages/python/js`) as one file for QuickJS, the bundled fonts with their licences, and the
 * hyphenation patterns.
 */
import { copyFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { build } from 'esbuild';

import { DEFAULT_FACES } from '../packages/render/src/fonts.ts';
import { HYPHENATION_FILES } from '../packages/render/src/hyphenation.ts';

const [out] = process.argv.slice(2);
if (!out) throw new Error('usage: tsx scripts/python-assets.ts <folder>');
const root = fileURLToPath(new URL('..', import.meta.url));

await build({
  entryPoints: [join(root, 'packages/python/js/main.ts')],
  outfile: join(out, 'front-end.js'),
  bundle: true,
  minify: true,
  format: 'esm',
  target: 'es2023',
  platform: 'browser',
  define: { 'process.env.NODE_ENV': '"production"' },
  legalComments: 'none',
  logLevel: 'warning',
  logOverride: { 'large-output': 'silent' },
});

const LICENCES = ['Inter-OFL.txt', 'NotoSans-OFL.txt', 'RobotoMono-OFL.txt'];
for (const file of [...DEFAULT_FACES.map((f) => f.file), ...LICENCES]) {
  copyFileSync(join(root, 'packages/render/assets/fonts', file), join(out, 'fonts', file));
}
for (const file of Object.values(HYPHENATION_FILES)) {
  copyFileSync(join(root, 'packages/render/assets/hyphenation', file), join(out, 'hyphenation', file));
}
