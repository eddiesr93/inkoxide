/** Calls the handler as Lambda would, and writes the PDF it returns to invoice.pdf. */
import { writeFileSync } from 'node:fs';

import { handler } from './dist/handler.mjs';

const res = await handler();
const pdf = Buffer.from(res.body, 'base64');
if (res.statusCode !== 200 || !pdf.subarray(0, 5).equals(Buffer.from('%PDF-'))) {
  throw new Error(`the handler returned ${res.statusCode} and no PDF`);
}
writeFileSync('invoice.pdf', pdf);
console.log(`invoice.pdf: ${pdf.length} bytes`);
