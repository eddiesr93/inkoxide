import { renderToBuffer } from '@inkoxide/svelte';

import Invoice from '../../lib/pdf/Invoice.svelte';
import { sample } from '../../lib/pdf/invoice';

export async function GET() {
  const pdf = await renderToBuffer({ component: Invoice, props: { invoice: sample } });
  return new Response(new Uint8Array(pdf), {
    headers: { 'content-type': 'application/pdf', 'content-disposition': 'inline; filename="invoice.pdf"' },
  });
}
