import { init, renderToBuffer } from '@inkoxide/react/browser';
import wasm from '@inkoxide/wasm/inkoxide.wasm';

import { Invoice, sample } from './invoice';

interface Env {
  ASSETS: Fetcher;
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const url = new URL(request.url);
    if (url.pathname !== '/invoice') {
      return new Response('<p><a href="/invoice">/invoice</a> is an invoice rendered by this Worker.</p>', {
        headers: { 'content-type': 'text/html; charset=utf-8' },
      });
    }
    await init({
      wasm,
      assets: async (path) => {
        const res = await env.ASSETS.fetch(new URL(`/inkoxide/${path}`, request.url));
        return res.ok ? res.arrayBuffer() : undefined;
      },
    });
    const pdf = await renderToBuffer(<Invoice invoice={sample} />);
    return new Response(pdf, {
      headers: { 'content-type': 'application/pdf', 'content-disposition': 'inline; filename="invoice.pdf"' },
    });
  },
} satisfies ExportedHandler<Env>;
