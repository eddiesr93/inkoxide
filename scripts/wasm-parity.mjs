import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { inflateSync } from 'node:zlib';

const ROOT = fileURLToPath(new URL('..', import.meta.url));
const LIMIT_SECONDS = 20;
const CREATION_DATE = '2026-10-08T00:00:00Z';
const withThreads = process.argv.includes('--threads');

async function wasmEngine(tag, ...init) {
  const engine = await import(`../packages/wasm/index.js?${tag}`);
  await engine.init(...init);
  await engine.loadHyphenation(
    readdirSync(join(ROOT, 'crates/core/hyphenation'))
      .filter((f) => f.endsWith('.bin'))
      .map((f) => f.slice(0, -'.bin'.length)),
  );
  return engine;
}

const threaded = new URL('../packages/wasm/inkoxide-threads.wasm', import.meta.url);
const bindings = withThreads
  ? {
      'one thread': await wasmEngine('single'),
      'threads, no pool': await wasmEngine('threads-1', threaded, { threads: 1 }),
      'threads, pool of 3': await wasmEngine('threads-3', undefined, { threads: 3 }),
      'threads, pool of 8': await wasmEngine('threads-8', undefined, { threads: 8 }),
    }
  : { native: await import('../packages/inkoxide/index.js'), wasm: await wasmEngine('wasm') };
const [first, ...others] = Object.keys(bindings);
if (withThreads) {
  const counts = Object.values(bindings).map((b) => b.threadCount());
  if (counts.join() !== '1,1,3,8') throw new Error(`wasm-parity: pools of ${counts.join(', ')} threads`);
}
const failures = [];
const fail = (what) => failures.push(what);

const files = (dir, ext) =>
  readdirSync(join(ROOT, dir))
    .filter((f) => ext.some((e) => f.toLowerCase().endsWith(e)))
    .sort();
const read = (...p) => readFileSync(join(ROOT, ...p));
const stem = (f) => f.replace(/\.[^.]+$/, '');

/** What `f` gives with each binding: `{ ok, bytes }` or `{ code, message }`. */
function withEach(f) {
  return Object.fromEntries(
    Object.entries(bindings).map(([name, b]) => {
      const t = performance.now();
      try {
        const bytes = f(b);
        return [name, { ok: true, bytes, ms: performance.now() - t }];
      } catch (e) {
        if (!(e instanceof b.InkoxideError)) throw e;
        return [name, { code: e.code, path: e.path, message: e.message, ms: performance.now() - t }];
      }
    }),
  );
}

const outcome = (r) => (r.ok ? 'ok' : `${r.code} at ${r.path}: ${r.message}`);
const sameBytes = (a, b) => a.length === b.length && a.every((v, k) => v === b[k]);

/** Whether the results agree; renders must give the same bytes. */
function agree(what, r) {
  for (const other of others) {
    if (outcome(r[first]) !== outcome(r[other])) {
      fail(`${what}: ${first} ${outcome(r[first])}; ${other} ${outcome(r[other])}`);
      return false;
    }
    if (r[first].ok && r[first].bytes && !sameBytes(r[first].bytes, r[other].bytes)) {
      fail(`${what}: the bytes of ${other} differ`);
      return false;
    }
  }
  return true;
}

function normalised(pdf) {
  const text = Buffer.from(pdf).toString('latin1');
  const inflate = (_, data) => {
    try {
      return `stream\n${inflateSync(Buffer.from(data, 'latin1')).toString('latin1')}\nendstream`;
    } catch {
      return `stream\n${data}\nendstream`;
    }
  };
  const table = text.lastIndexOf('\nxref\n');
  const end = table < 0 ? text.lastIndexOf(' 0 obj', text.lastIndexOf('/Type /XRef')) : table;
  return text
    .slice(0, end)
    .replace(/stream\n([\s\S]*?)\nendstream/g, inflate)
    .replace(/\/ID \[<[0-9A-Fa-f]*> ?<[0-9A-Fa-f]*>\]/g, '/ID []')
    .replace(/\/Length \d+/g, '/Length _');
}

/** Whether two PDFs differ only in numbers, by at most 1e-6 relative, past `normalised`. */
function closeEnough(a, b) {
  const number = /[-+]?(?:\d+\.?\d*|\.\d+)/g;
  const [ta, tb] = [normalised(a), normalised(b)];
  const [sa, sb] = [ta.split(number), tb.split(number)];
  if (sa.length !== sb.length || sa.some((s, k) => s !== sb[k])) return false;
  const [na, nb] = [ta.match(number) ?? [], tb.match(number) ?? []];
  return na.every((x, k) => {
    const [p, q] = [Number(x), Number(nb[k])];
    return Math.abs(p - q) <= 1e-6 * Math.max(1, Math.abs(p), Math.abs(q));
  });
}

for (const f of files('fixtures/fonts', ['.ttf', '.otf'])) {
  for (const b of Object.values(bindings)) b.registerFont(stem(f), read('fixtures/fonts', f));
}
const seeds = [];
for (const dir of ['fixtures/fonts/woff', 'fixtures/fonts/malformed', 'fixtures/fonts/limits']) {
  for (const f of files(dir, ['.ttf', '.otf', '.woff', '.woff2'])) {
    const bytes = read(dir, f);
    const r = withEach((b) => b.registerFont(`seed-${f}`, bytes));
    if (agree(`register ${dir}/${f}`, r) && r[first].ok) seeds.push(`${dir}/${f}`);
  }
}
for (const seed of seeds) {
  const id = `seed-${seed.slice(seed.lastIndexOf('/') + 1)}`;
  const doc = JSON.stringify({
    version: 2,
    fonts: [{ id, family: 'Seed' }],
    pages: [
      {
        size: { width: 300, height: 200 },
        children: [
          { type: 'text', runs: [{ text: 'Seed 0123 office café ﬁ مرحبا 😀 co-op', font: id, size: 12 }] },
        ],
      },
    ],
  });
  agree(
    `render ${seed}`,
    withEach((b) => b.renderSync(doc, { creationDate: CREATION_DATE })),
  );
}

const allowed = withThreads ? { docs: [], images: [] } : JSON.parse(read('fixtures/wasm-parity.json'));
let identical = 0;

/** Whether renders `r` agree: the same bytes, or for an `allowed` name the same but numbers. */
function sameRender(what, name, allow, r) {
  let same = true;
  for (const other of others) {
    const [a, b] = [r[first], r[other]];
    if (outcome(a) !== outcome(b)) {
      fail(`${what}: ${first} ${outcome(a)}; ${other} ${outcome(b)}`);
    } else if (!a.ok || sameBytes(a.bytes, b.bytes)) {
      continue;
    } else if (!allow.includes(name)) {
      fail(`${what}: the bytes of ${other} differ`);
    } else if (!closeEnough(a.bytes, b.bytes)) {
      fail(`${what}: ${other} differs beyond numbers`);
    }
    same = false;
  }
  if (same) identical++;
}

const images = Object.fromEntries(
  files('fixtures/images', ['.png', '.jpg', '.jpeg', '.gif', '.webp', '.svg', '.pdf']).map((f) => [
    stem(f),
    read('fixtures/images', f),
  ]),
);
for (const [id, bytes] of Object.entries(images)) {
  const doc = JSON.stringify({
    version: 2,
    fonts: [{ id: 'Inter-Regular', family: 'Inter' }],
    pages: [
      { size: { width: 200, height: 200 }, children: [{ type: 'image', src: id, style: { width: 100 } }] },
    ],
  });
  const opts = { creationDate: CREATION_DATE, images: { [id]: bytes } };
  sameRender(
    `image ${id}`,
    id,
    allowed.images,
    withEach((b) => b.renderSync(doc, opts)),
  );
}

const hyphenation = files('fixtures/hyphenation', ['.tex']);
for (const f of files('fixtures/docs', ['.json'])) {
  const name = stem(f);
  const doc = read('fixtures/docs', f);
  const patterns = hyphenation
    .filter((h) => h.startsWith(`${name}.`))
    .map((h) => [h.slice(name.length + 1, -'.tex'.length), read('fixtures/hyphenation', h)]);
  for (const b of Object.values(bindings)) {
    for (const [lang, data] of patterns) b.registerHyphenationPatterns(lang, data);
  }
  try {
    const opts = { creationDate: CREATION_DATE, images };
    sameRender(
      name,
      name,
      allowed.docs,
      withEach((b) => b.renderSync(doc, opts)),
    );
  } finally {
    for (const b of Object.values(bindings)) {
      for (const [lang] of patterns) b.unregisterHyphenationPatterns(lang);
    }
  }
}

sameRender(
  'attachments as PDF/A-3b',
  'attachments',
  allowed.docs,
  withEach((b) =>
    b.renderSync(read('fixtures/docs', 'attachments.json'), { creationDate: CREATION_DATE, pdfA: '3b' }),
  ),
);

const page = (children, fonts = [{ id: 'Inter-Regular', family: 'Inter' }], extra = {}) =>
  JSON.stringify({
    version: 2,
    fonts,
    ...extra,
    pages: [{ size: { width: 595, height: 842 }, children }],
  });
const tall = [1, 2].map(() => ({ type: 'box', style: { height: 1000000 } }));
const doubling = [{ id: 'glyph-doubling', family: 'Doubling' }];
const run = (text, font = 'Inter-Regular') => ({ type: 'text', runs: [{ text, font, size: 10 }] });
let deep = run('deep');
for (let i = 0; i < 60; i++) deep = { type: 'box', style: { padding: { left: 0.1 } }, children: [deep] };
const svgImage = (svg) => ({
  doc: [{ type: 'image', src: 'svg', style: { width: 100, height: 100 } }],
  images: { svg: new TextEncoder().encode(svg) },
});
let copies = `<text id="l0">${'x'.repeat(1000)}</text>`;
for (let i = 1; i <= 10; i++) copies += `<g id="l${i}">${`<use href="#l${i - 1}"/>`.repeat(10)}</g>`;
const limits = {
  'page count': [page(Array.from({ length: 100 }, () => ({ type: 'box', style: { height: 1000000 } })))],
  'repeated content': [
    page([
      {
        type: 'text',
        break: { fixed: true },
        runs: [{ text: 'x'.repeat(1000), font: 'Inter-Regular', size: 10, link: 'https://example.com' }],
      },
      ...tall,
    ]),
  ],
  'repeated notes': [
    page([{ type: 'note', break: { fixed: true }, note: { contents: `${'x'.repeat(7999)}é` } }, ...tall]),
  ],
  'shaped glyphs': [
    page(
      Array.from({ length: 200 }, () => run('A A', 'glyph-doubling')),
      doubling,
    ),
  ],
  'shaped glyphs on every page': [
    JSON.stringify({
      version: 2,
      fonts: doubling,
      pages: [{ size: { width: 595, height: 842 }, header: run('A', 'glyph-doubling'), children: tall }],
    }),
  ],
  'SVG text glyphs': (() => {
    const { doc, images } = svgImage(
      `<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><text font-family="Doubling">${Array(300).fill('A').join(' ')}</text></svg>`,
    );
    return [page(doc, doubling), { images }];
  })(),
  'SVG text copies': (() => {
    const { doc, images } = svgImage(
      `<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><defs>${copies}</defs><use href="#l10"/></svg>`,
    );
    return [page(doc), { images }];
  })(),
  'colour glyphs that fan out': [
    page(
      [run('😀 a')],
      [
        { id: 'Inter-Regular', family: 'Inter' },
        { id: 'colr-fanout', family: 'F' },
      ],
      { fallbackFonts: ['colr-fanout'] },
    ),
  ],
  'colour glyphs that fan out without painting': [
    page(
      [run('😀 a')],
      [
        { id: 'Inter-Regular', family: 'Inter' },
        { id: 'colr-fanout-empty', family: 'F' },
      ],
      { fallbackFonts: ['colr-fanout-empty'] },
    ),
  ],
  'deepest nesting': [page([deep])],
};
for (const f of ['glyph-doubling', 'colr-fanout', 'colr-fanout-empty']) {
  for (const b of Object.values(bindings)) b.registerFont(f, read('fixtures/fonts/limits', `${f}.ttf`));
}
for (const [what, [doc, opts = {}]] of Object.entries(limits)) {
  const r = withEach((b) => b.renderSync(doc, { creationDate: CREATION_DATE, ...opts }));
  agree(`limit: ${what}`, r);
  for (const [name, { ms }] of Object.entries(r)) {
    if (name !== 'native' && ms > LIMIT_SECONDS * 1000) {
      fail(`limit: ${what}: ${name} took ${(ms / 1000).toFixed(1)} s`);
    }
  }
}

const renders = files('fixtures/docs', ['.json']).length + Object.keys(images).length;
const differ = allowed.docs.length + allowed.images.length;
console.log(
  `${identical} of ${renders} fixture renders identical, ${differ} allowed to differ in numbers; ` +
    `${seeds.length} seed fonts rendered`,
);
if (failures.length) {
  console.error(failures.map((f) => `wasm-parity: ${f}`).join('\n'));
  process.exit(1);
}
console.log(
  withThreads
    ? 'wasm-parity: the module with threads behaves as the one-thread module'
    : 'wasm-parity: the WebAssembly build behaves as the native one',
);
