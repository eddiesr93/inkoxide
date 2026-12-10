import { spawnSync } from 'node:child_process';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

import { REGISTRY } from './common.mjs';

export function npm(args, opts = {}) {
  return spawnSync('npm', args, { encoding: 'utf8', shell: process.platform === 'win32', ...opts });
}

export function isPublished(name, version) {
  const r = npm(['view', `${name}@${version}`, 'version', '--json', `--registry=${REGISTRY}`]);
  if (r.error) throw new Error(`could not run npm view: ${r.error.message}`);
  const out = (r.stdout || '').trim();
  let parsed;
  try {
    parsed = out ? JSON.parse(out) : undefined;
  } catch {
    parsed = undefined;
  }
  if (r.status === 0) {
    return parsed === version || (Array.isArray(parsed) && parsed.includes(version));
  }
  const code = parsed?.error?.code;
  if (code === 'E404' || /\bE404\b/.test(r.stderr || '')) return false;
  throw new Error(`npm view ${name}@${version} failed (exit ${r.status}):\n${r.stderr || out}`);
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  const spec = process.argv[2] ?? '';
  const at = spec.lastIndexOf('@');
  if (process.argv.length !== 3 || at <= 0) {
    console.error('usage: registry.mjs <name>@<version>');
    process.exit(2);
  }
  try {
    console.log(isPublished(spec.slice(0, at), spec.slice(at + 1)) ? 'yes' : 'no');
  } catch (e) {
    console.error(`registry: ${e.message}`);
    process.exit(1);
  }
}
