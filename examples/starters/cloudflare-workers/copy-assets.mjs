/**
 * Copies the engine's bundled fonts and hyphenation patterns into public/inkoxide/, which the
 * Worker serves as static assets and reads through its ASSETS binding: a Worker cannot fetch the
 * files of its own bundle.
 */
import { cpSync, mkdirSync, readdirSync, rmSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';

const require = createRequire(import.meta.url);
const react = dirname(require.resolve('@inkoxide/react/package.json'));
const render = dirname(createRequire(join(react, 'package.json')).resolve('@inkoxide/render/package.json'));
const wasm = dirname(require.resolve('@inkoxide/wasm/package.json'));

const out = join(import.meta.dirname, 'public', 'inkoxide');
rmSync(out, { recursive: true, force: true });
mkdirSync(join(out, 'hyphenation'), { recursive: true });
cpSync(join(render, 'assets', 'fonts'), join(out, 'fonts'), { recursive: true });
cpSync(join(render, 'assets', 'hyphenation'), join(out, 'hyphenation'), { recursive: true });
for (const file of readdirSync(join(wasm, 'hyphenation'))) {
  cpSync(join(wasm, 'hyphenation', file), join(out, 'hyphenation', file));
}
console.log(`copied the engine's assets to ${out}`);
