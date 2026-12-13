import assert from 'node:assert';
import { readFileSync } from 'node:fs';
import test from 'node:test';

import { Ajv2020 } from 'ajv/dist/2020.js';

import ink from './binding.js';

const schema = JSON.parse(readFileSync(new URL('../../schema/document.v2.json', import.meta.url), 'utf8'));
const ajv = new Ajv2020({ discriminator: true, strict: false, validateFormats: false }).compile(schema);

ink.registerFont(
  'Inter-Regular',
  readFileSync(new URL('../../../fixtures/fonts/Inter-Regular.ttf', import.meta.url)),
);

const doc = (child) =>
  JSON.stringify({
    version: 2,
    fonts: [{ id: 'Inter-Regular', family: 'Inter' }],
    pages: [{ size: { width: 500, height: 500 }, children: [child] }],
  });

/** Whether ajv and the engine agree on document text `d`; returns ajv's verdict. */
function agreeText(d) {
  const schemaOk = ajv(JSON.parse(d));
  const engine = ink.validate(d);
  assert.strictEqual(engine.length === 0, schemaOk, `${d}: ${JSON.stringify(engine)}`);
  return schemaOk;
}

/** Whether ajv and the engine agree on `child`; returns ajv's verdict. */
function agree(child) {
  return agreeText(doc(child));
}

const percents = [
  '50%',
  '-12.5%',
  '0%',
  '-0%',
  '007%',
  '10000%',
  '.5%',
  '5.%',
  '+5%',
  '1e2%',
  '5 %',
  '%',
  '-%',
];
const frs = ['1fr', '0fr', '2.5fr', '1000000fr', '-0fr', '-1fr', '.5fr', '5.fr', '1e1fr', '+1fr', 'fr'];

test('percentages are read as the Percent pattern states', () => {
  const accepted = percents.filter((p) => agree({ type: 'box', style: { margin: { top: p } } }));
  assert.deepStrictEqual(accepted, ['50%', '-12.5%', '0%', '-0%', '007%', '10000%']);
});

test('flexible sizes are read as the Fr pattern states', () => {
  const tracks = frs.filter((fr) =>
    agree({ type: 'box', style: { display: 'grid', gridTemplateColumns: [fr] } }),
  );
  assert.deepStrictEqual(tracks, ['1fr', '0fr', '2.5fr', '1000000fr']);
  const table = (width) => ({ type: 'table', columns: [{ width }], rows: [{ cells: [{}] }] });
  const columns = frs.filter((fr) => agree(table(fr)));
  assert.deepStrictEqual(columns, ['1fr', '2.5fr', '1000000fr']);
  assert.strictEqual(agree(table('0.00fr')), false);
});

test('integers are bounded as the schema states', () => {
  const text = (style) => ({ type: 'text', style, runs: [{ text: 'x', font: 'Inter-Regular', size: 9 }] });
  const cell = (c) => ({ type: 'table', columns: [{ width: 10 }], rows: [{ cells: [c] }] });
  for (const [child, ok] of [
    [text({ maxLines: 4294967295 }), true],
    [text({ maxLines: 4294967296 }), false],
    [text({ orphans: -1 }), false],
    [{ type: 'box', style: { zIndex: 2147483648 } }, false],
    [{ type: 'box', pages: [-2147483648, 2147483647] }, true],
    [{ type: 'box', pages: [2147483648] }, false],
    [cell({ colSpan: 4294967296 }), false],
    [cell({ rowSpan: -1 }), false],
    [{ type: 'field', name: 'n', kind: 'text', font: 'Inter-Regular', maxLength: 4294967296 }, false],
  ]) {
    assert.strictEqual(agree(child), ok, JSON.stringify(child));
  }
});

test('lengths that cannot be negative are bounded as the schema states', () => {
  const values = [-5, -0.5, '-10%', '-0.001%', '-0%', '-0.00%', 0, '0%', 5, '10%'];
  const nonNegative = ['-0%', '-0.00%', 0, '0%', 5, '10%'];
  const accepted = (style) => values.filter((v) => agree({ type: 'box', style: style(v) }));
  for (const p of [
    'width',
    'height',
    'minWidth',
    'minHeight',
    'maxWidth',
    'maxHeight',
    'flexBasis',
    'gap',
    'rowGap',
    'columnGap',
  ]) {
    assert.deepStrictEqual(
      accepted((v) => ({ [p]: v })),
      nonNegative,
      p,
    );
  }
  assert.deepStrictEqual(
    accepted((v) => ({ padding: { left: v } })),
    nonNegative,
  );
  assert.deepStrictEqual(
    accepted((v) => ({ margin: { left: v } })),
    values,
  );
  const grid = (track) => ({ type: 'box', style: { display: 'grid', gridTemplateColumns: [track] } });
  assert.deepStrictEqual(
    values.filter((v) => agree(grid(v))),
    ['-0%', '-0.00%', 0, '0%', 5, '10%'],
  );
  for (const [track, ok] of [
    [{ min: '-1%', max: '1fr' }, false],
    [{ min: 0, max: '-0.5%' }, false],
    [{ min: '0%', max: '1fr' }, true],
    [{ fitContent: -5 }, false],
    [{ fitContent: '-5%' }, false],
    [{ fitContent: 5 }, true],
    [{ fitContent: '5%' }, true],
  ]) {
    assert.strictEqual(agree(grid(track)), ok, JSON.stringify(track));
  }
});

test('integers may be written with a zero fraction', () => {
  const page = '"size":{"width":500,"height":500}';
  const text = '{"type":"text","runs":[{"text":"x","font":"Inter-Regular","size":9}]';
  const docWith = (weight, child) =>
    `{"version":2,"fonts":[{"id":"Inter-Regular","family":"Inter","weight":${weight}}],` +
    `"pages":[{${page},"children":[${child}]}]}`;
  const one = (child) => docWith(400, child);
  const table = (rows, rest = '') =>
    `{"type":"table","columns":[{"width":10},{"width":10}],${rest}"rows":[${rows}]}`;
  const field = (props) => `{"type":"field","name":"n","kind":"text","font":"Inter-Regular",${props}}`;
  for (const [d, ok] of [
    [one(`${text}}`).replace('"version":2', '"version":2.0'), true],
    [one(`${text}}`).replace('"version":2', '"version":2.5'), false],
    [docWith('400.0', `${text}}`), true],
    [docWith('400.5', `${text}}`), false],
    [docWith('1e3', `${text}}`), true],
    [docWith('1e300', `${text}}`), false],
    [one(table('{"cells":[{"colSpan":2.0}]}')), true],
    [one(table('{"cells":[{"colSpan":1.5},{}]}')), false],
    [one(table('{"cells":[{"rowSpan":2.0},{}]},{"cells":[{}]}')), true],
    [one(table('{"cells":[{},{}]}', '"headerRows":1.0,')), true],
    [one(`${text},"style":{"maxLines":3.0,"orphans":2.0,"widows":2.0}}`), true],
    [one(`${text},"style":{"zIndex":-1.0}}`), true],
    [one('{"type":"box","pages":[1.0,-1.0]}'), true],
    [one('{"type":"box","pages":[1.5]}'), false],
    [one('{"type":"box","style":{"gridRow":{"start":1.0,"span":2.0}}}'), true],
    [one('{"type":"box","style":{"gridColumn":{"end":-1.0}}}'), true],
    [one('{"type":"box","style":{"gridColumn":{"end":-1.5}}}'), false],
    [one('{"type":"box","bookmark":{"title":"t","level":2.0}}'), true],
    [one(field('"maxLength":10.0')), true],
    [one(field('"format":{"type":"number","decimals":2.0}')), true],
    [
      one(
        '{"type":"text","runs":[{"text":"x","font":"Inter-Regular","size":9,"fontFeatures":{"liga":0.0}}]}',
      ),
      true,
    ],
  ]) {
    assert.strictEqual(agreeText(d), ok, d);
  }
});

test('colours are arrays or CSS colour strings', () => {
  for (const [color, ok] of [
    [[1, 0, 0, 1], true],
    [[1, 0, 0], false],
    [[1.5, 0, 0, 1], false],
    ['#ffc', true],
    ['#FFCC00', true],
    ['#0000ff80', true],
    ['#ff', false],
    ['#fffff', false],
    ['#gggggg', false],
    ['rgb(0 127.5 0)', true],
    ['rgba(51, 102, 153, 1)', true],
    ['rgb(255 0 0 / 100%)', true],
    ['rgb( 1 2 3 )', true],
    ['rgb(400, -20, -1e5, 2)', true],
    ['rgb(.5 +1. 2e2)', true],
    ['rgb(1, 2)', false],
    ['rgb(1 2 3 4)', false],
    ['rgb(1, 2 3)', false],
    ['rgb(1, 2, 3, 4, 5)', false],
    ['RGB(1, 2, 3)', false],
    ['rgb (1, 2, 3)', false],
    ['rgb(inf, 0, 0)', false],
    ['rgb(1e, 0, 0)', false],
    ['red', false],
    ['', false],
  ]) {
    assert.strictEqual(agree({ type: 'box', style: { backgroundColor: color } }), ok, JSON.stringify(color));
  }
});

test('edges are one value or one per side', () => {
  for (const [style, ok] of [
    [{ padding: 4 }, true],
    [{ padding: '10%' }, true],
    [{ padding: -1 }, false],
    [{ padding: 'auto' }, false],
    [{ margin: 'auto' }, true],
    [{ margin: -4 }, true],
    [{ inset: '50%' }, true],
    [{ borderWidth: 2 }, true],
    [{ borderWidth: '2%' }, false],
    [{ borderColor: '#1e40af' }, true],
    [{ borderColor: [0, 0, 1, 1] }, true],
    [{ borderColor: 'blue' }, false],
    [{ padding: { top: 4, middle: 2 } }, false],
    [{ padding: [4, 4, 4, 4] }, false],
    [{ padding: true }, false],
  ]) {
    assert.strictEqual(agree({ type: 'box', style }), ok, JSON.stringify(style));
  }
  const page = (margin) =>
    JSON.stringify({ version: 2, pages: [{ size: { width: 100, height: 100 }, margin, children: [] }] });
  assert.strictEqual(agreeText(page(10)), true);
  assert.strictEqual(agreeText(page(-1)), false);
});

test('images take objectFit and an [x, y] objectPosition', () => {
  for (const [props, ok] of [
    [{ objectFit: 'cover' }, true],
    [{ objectFit: 'scale-down' }, false],
    [{ fit: 'cover' }, false],
    [{ objectPosition: ['left', 'top'] }, true],
    [{ objectPosition: [10, '25%'] }, true],
    [{ objectPosition: ['top', 'left'] }, false],
    [{ objectPosition: ['left'] }, false],
    [{ objectPosition: ['left', 'top', 'center'] }, false],
    [{ objectPosition: { x: 'left', y: 'top' } }, false],
    [{ objectPosition: [1000000, 0] }, true],
    [{ objectPosition: [1000001, 0] }, false],
  ]) {
    assert.strictEqual(agree({ type: 'image', src: 'logo', ...props }), ok, JSON.stringify(props));
    assert.strictEqual(
      agree({ type: 'box', backgroundImage: { src: 'logo', ...props } }),
      ok,
      JSON.stringify(props),
    );
  }
});

test('runs take a kind, and their font, size and colour from their text node', () => {
  const run = (r) => ({ font: 'Inter-Regular', size: 10, ...r });
  for (const [r, ok] of [
    [run({ text: 'a' }), true],
    [run({ kind: 'text', text: 'a' }), true],
    [run({ kind: 'pageNumber' }), true],
    [run({ kind: 'totalPages' }), true],
    [run({ kind: 'leader', pattern: '. ' }), true],
    [run({ kind: 'image', src: 'logo', width: 20 }), true],
    [run({ kind: 'note', contents: 'n', color: [0, 0, 1, 1] }), true],
    [run({ kind: 'pageNumber', text: '1' }), false],
    [run({ kind: 'note', src: 'logo', contents: 'n' }), false],
    [run({ kind: 'leader' }), false],
    [run({ kind: 'page' }), false],
    [run({ placeholder: 'pageNumber' }), false],
    [run({ text: 'a', image: { src: 'logo' } }), false],
  ]) {
    assert.strictEqual(agree({ type: 'text', runs: [r] }), ok, JSON.stringify(r));
  }
  for (const [node, ok] of [
    [{ type: 'text', font: 'Inter-Regular', size: 10, color: '#1e40af', runs: [{ text: 'a' }] }, true],
    [{ type: 'text', font: 'Inter-Regular', runs: [{ text: 'a', size: 9 }] }, true],
    [{ type: 'text', font: 'Inter-Regular', size: 0, runs: [{ text: 'a' }] }, false],
  ]) {
    assert.strictEqual(agree(node), ok, JSON.stringify(node));
  }
});

test('borderSpacing takes one length or an [x, y] pair, textIndent a percentage', () => {
  const table = (borderSpacing) => ({
    type: 'table',
    style: { borderCollapse: 'separate', borderSpacing },
    columns: [{ width: 100 }],
    rows: [{ cells: [{ children: [] }] }],
  });
  for (const [v, ok] of [
    [3, true],
    [[2, 4], true],
    [[0, 0], true],
    [-1, false],
    [[2, -1], false],
    [[2], false],
    [[2, 3, 4], false],
    ['2pt', false],
  ]) {
    assert.strictEqual(agree(table(v)), ok, JSON.stringify(v));
  }
  const text = (textIndent) => ({
    type: 'text',
    style: { textIndent },
    runs: [{ text: 'a', font: 'Inter-Regular', size: 10 }],
  });
  for (const [v, ok] of [
    [12, true],
    ['10%', true],
    ['-5%', true],
    ['10pt', false],
    ['1000001%', false],
  ]) {
    assert.strictEqual(agree(text(v)), ok, JSON.stringify(v));
  }
});

test('form field options are a non-empty list', () => {
  const field = (kind, options) => ({
    type: 'field',
    name: 'f',
    kind,
    font: 'Inter-Regular',
    ...(options && { options }),
  });
  for (const [child, ok] of [
    [field('text', []), false],
    [field('checkbox', []), false],
    [field('select', []), false],
    [field('list', []), false],
    [field('select', ['a']), true],
    [field('text'), true],
  ]) {
    assert.strictEqual(agree(child), ok, JSON.stringify(child));
  }
});

test('percentages and flexible sizes are bounded as written', () => {
  const tiny = `0.${'0'.repeat(60)}1`;
  for (const [w, ok] of [
    ['10000%', true],
    ['10000.0001%', false],
    ['10000.00000000000000000001%', false],
    ['9999.99999999999999999999%', true],
    [`${tiny}%`, true],
    [`-${tiny}%`, false],
  ]) {
    assert.strictEqual(agree({ type: 'box', style: { width: w } }), ok, w);
  }
  for (const [m, ok] of [
    ['-10000%', true],
    ['-10000.0001%', false],
    [`-${tiny}%`, true],
  ]) {
    assert.strictEqual(agree({ type: 'box', style: { margin: { top: m } } }), ok, m);
  }
  const grid = (fr) => ({ type: 'box', style: { display: 'grid', gridTemplateColumns: [fr] } });
  for (const [fr, ok] of [
    ['1000000fr', true],
    ['1000000.01fr', false],
    ['1000000.0000000000000001fr', false],
  ]) {
    assert.strictEqual(agree(grid(fr)), ok, fr);
  }
  const table = (width) => ({ type: 'table', columns: [{ width }], rows: [{ cells: [{}] }] });
  assert.strictEqual(agree(table(`${tiny}fr`)), true);
});
