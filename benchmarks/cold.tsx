import { createElement } from 'react';

import invoice from './invoice.json' with { type: 'json' };

const [doc] = process.argv.slice(2);
const t0 = performance.now();
const ink = await import('@inkoxide/react');
const el =
  doc === 'invoice'
    ? createElement((await import('./invoice.tsx')).Invoice, invoice)
    : createElement((await import('./documents/report.tsx')).Report);
const pdf = await ink.renderToBuffer(el, { validate: false });
console.log(JSON.stringify({ ms: performance.now() - t0, bytes: pdf.byteLength }));
