import { renderToBuffer } from '@inkoxide/react';

import { Invoice, sample } from '../../pdf/invoice';

export async function loader() {
  const pdf = await renderToBuffer(<Invoice invoice={sample} />);
  return new Response(new Uint8Array(pdf), {
    headers: { 'content-type': 'application/pdf', 'content-disposition': 'inline; filename="invoice.pdf"' },
  });
}
