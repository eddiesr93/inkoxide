/**
 * Installs each starter of examples/starters/ the way a user would, from npm, but with this
 * checkout's packages packed in place of the published ones; builds it, runs it and checks the PDF
 * it serves. A starter's server runs a second time with INKOXIDE_ENGINE=wasm, as on StackBlitz,
 * where the native binary cannot load.
 *
 *   node scripts/test-starters.mjs            # every starter
 *   node scripts/test-starters.mjs nextjs     # some of them
 *
 * Needs the native binding (scripts/build-node.sh) and the WebAssembly engine
 * (scripts/build-wasm.sh) built, and the network, for the frameworks.
 */
import { execFileSync, spawn } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';

import { ROOT } from './release/common.mjs';

const STARTERS = join(ROOT, 'examples', 'starters');
const WORK = join(ROOT, 'tmp', 'starters');
const PACKS = join(WORK, 'packs');

/**
 * How each starter is checked: the command that serves it and the path of its PDF, or a script
 * that makes the PDF without a server (`check`). `wasm: false`: it does not run on Node's engine.
 */
const CHECKS = {
  nextjs: { serve: ['npm', 'run', 'start'], paths: ['/invoice'] },
  nuxt: { serve: ['node', '.output/server/index.mjs'], paths: ['/invoice'] },
  sveltekit: { serve: ['node', 'build'], paths: ['/invoice'] },
  astro: { serve: ['node', 'dist/server/entry.mjs'], paths: ['/invoice'] },
  'react-router': { serve: ['npm', 'run', 'start'], paths: ['/invoice'] },
  'cloudflare-workers': {
    serve: ['npx', 'wrangler', 'dev', '--port', '{port}', '--ip', '127.0.0.1'],
    paths: ['/invoice'],
    wasm: false,
  },
  'aws-lambda': { check: ['node', 'smoke.mjs'] },
};

const run = (cmd, args, cwd, env = {}) =>
  execFileSync(cmd, args, { cwd, stdio: 'inherit', env: { ...process.env, ...env } });

/** Packs this checkout's packages, as npm would install them: `{ name: tarball }`. */
function pack() {
  rmSync(PACKS, { recursive: true, force: true });
  mkdirSync(PACKS, { recursive: true });
  run('node', [join(ROOT, 'scripts', 'release', 'stage.mjs')], ROOT);
  const dirs = [
    ...readdirSync(join(ROOT, 'tmp', 'release')).map((d) => join(ROOT, 'tmp', 'release', d)),
    join(ROOT, 'packages', 'inkoxide'),
    join(ROOT, 'packages', 'schema'),
    join(ROOT, 'packages', 'wasm'),
  ];
  const tarballs = {};
  for (const dir of dirs) {
    const { name } = JSON.parse(readFileSync(join(dir, 'package.json'), 'utf8'));
    const out = execFileSync('npm', ['pack', '--silent', '--pack-destination', PACKS], {
      cwd: dir,
      encoding: 'utf8',
    });
    tarballs[name] = `file:${join(PACKS, out.trim().split('\n').pop())}`;
  }
  return tarballs;
}

/** A copy of `name` whose Inkoxide packages, direct or not, are `tarballs`. */
function copy(name, tarballs) {
  const dir = join(WORK, name);
  rmSync(dir, { recursive: true, force: true });
  cpSync(join(STARTERS, name), dir, {
    recursive: true,
    filter: (src) =>
      !/node_modules|\.next|\.nuxt|\.output|\.svelte-kit|\.wrangler|\/dist$|\/build$/.test(src),
  });
  const file = join(dir, 'package.json');
  const pkg = JSON.parse(readFileSync(file, 'utf8'));
  for (const field of ['dependencies', 'devDependencies']) {
    for (const dep of Object.keys(pkg[field] ?? {})) {
      if (tarballs[dep]) pkg[field][dep] = tarballs[dep];
    }
  }
  pkg.overrides = { ...pkg.overrides, ...tarballs };
  writeFileSync(file, `${JSON.stringify(pkg, null, 2)}\n`);
  return dir;
}

/** Checks that `bytes` are a PDF with at least one page. */
function checkPdf(bytes, what) {
  const text = Buffer.from(bytes).toString('latin1');
  if (!text.startsWith('%PDF-')) throw new Error(`${what}: not a PDF: ${text.slice(0, 200)}`);
  if (!/\/Type\s*\/Page\b/.test(text) && !/\/Count [1-9]/.test(text)) {
    throw new Error(`${what}: a PDF without pages`);
  }
  console.log(`starters: ${what}: a PDF of ${bytes.length} bytes`);
}

/** Serves `dir` with `serve` on a free port, fetches each of `paths` and checks its PDF. */
async function serveAndCheck(name, dir, { serve, paths }, env) {
  const port = 4300 + Math.floor(Math.random() * 500);
  const [cmd, ...args] = serve.map((a) => a.replace('{port}', String(port)));
  const child = spawn(cmd, args, {
    cwd: dir,
    env: { ...process.env, PORT: String(port), HOST: '127.0.0.1', NODE_ENV: 'production', ...env },
    stdio: ['ignore', 'inherit', 'inherit'],
    detached: true,
  });
  try {
    for (const path of paths) {
      const url = `http://127.0.0.1:${port}${path}`;
      let res;
      for (let i = 0; i < 120 && !res; i++) {
        if (child.exitCode !== null) throw new Error(`${name}: the server exited with ${child.exitCode}`);
        res = await fetch(url).catch(() => undefined);
        if (!res) await sleep(1000);
      }
      if (!res) throw new Error(`${name}: ${url} did not answer`);
      if (!res.ok)
        throw new Error(`${name}: ${url} answered ${res.status}: ${(await res.text()).slice(0, 2000)}`);
      const type = res.headers.get('content-type') ?? '';
      if (!type.startsWith('application/pdf')) throw new Error(`${name}: ${url} is ${type}`);
      checkPdf(
        new Uint8Array(await res.arrayBuffer()),
        `${name} ${path}${env.INKOXIDE_ENGINE ? ' (wasm)' : ''}`,
      );
    }
  } finally {
    try {
      process.kill(-child.pid, 'SIGTERM');
    } catch {}
    await sleep(500);
  }
}

const wanted = process.argv.slice(2);
const names =
  wanted.length > 0
    ? wanted
    : readdirSync(STARTERS).filter((d) => existsSync(join(STARTERS, d, 'package.json')));
for (const name of names) {
  if (!CHECKS[name]) throw new Error(`starters: no check for ${name}: add it to CHECKS`);
}
const missing = readdirSync(STARTERS).filter(
  (d) => existsSync(join(STARTERS, d, 'package.json')) && !CHECKS[d],
);
if (missing.length > 0) throw new Error(`starters: no check for ${missing.join(', ')}: add them to CHECKS`);

const tarballs = pack();
const failed = [];
for (const name of names) {
  console.log(`\nstarters: ${name}`);
  try {
    const dir = copy(name, tarballs);
    run('npm', ['install', '--no-audit', '--no-fund', '--loglevel=error'], dir);
    const check = CHECKS[name];
    const { scripts = {} } = JSON.parse(readFileSync(join(dir, 'package.json'), 'utf8'));
    if (scripts.build) run('npm', ['run', 'build'], dir);
    if (scripts.typecheck) run('npm', ['run', 'typecheck'], dir);
    if (check.check) {
      const [cmd, ...args] = check.check;
      run(cmd, args, dir);
      run(cmd, args, dir, { INKOXIDE_ENGINE: 'wasm' });
    } else {
      await serveAndCheck(name, dir, check, {});
      if (check.wasm !== false) await serveAndCheck(name, dir, check, { INKOXIDE_ENGINE: 'wasm' });
    }
  } catch (e) {
    console.error(`starters: ${name} failed: ${e.message}`);
    failed.push(name);
  }
}
if (failed.length > 0) {
  console.error(`\nstarters: failed: ${failed.join(', ')}`);
  process.exit(1);
}
console.log(`\nstarters: ${names.length} passed`);
