import { renderToBuffer } from '@inkoxide/vue';
import { h } from 'vue';

import { Invoice, sample } from '../pdf/invoice';

export default defineEventHandler(async (event) => {
  const pdf = await renderToBuffer(h(Invoice, { invoice: sample }));
  setResponseHeaders(event, { 'content-type': 'application/pdf', 'content-disposition': 'inline; filename="invoice.pdf"' });
  return new Uint8Array(pdf);
});
