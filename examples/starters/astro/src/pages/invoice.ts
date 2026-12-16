import { renderToBuffer } from '@inkoxide/react';
import type { APIRoute } from 'astro';
import { createElement } from 'react';

import { Invoice, sample } from '../pdf/invoice';

export const GET: APIRoute = async () => {
  const pdf = await renderToBuffer(createElement(Invoice, { invoice: sample }));
  return new Response(new Uint8Array(pdf), {
    headers: { 'content-type': 'application/pdf', 'content-disposition': 'inline; filename="invoice.pdf"' },
  });
};
