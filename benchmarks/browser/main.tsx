import * as ink from '@inkoxide/react/browser';

import { Invoice } from '../documents/invoice.tsx';
import { Report } from '../documents/report.tsx';
import invoice from '../invoice.json';
import { measure } from './measure.ts';

await ink.init({ threads: Number(new URLSearchParams(location.search).get('threads') ?? 1) });

const logo = new Uint8Array(await (await fetch(new URL('../logo.jpg', import.meta.url))).arrayBuffer());
const options = { validate: false };

await measure({
  invoice: () => ink.renderToBuffer(<Invoice logo={logo} {...invoice} />, options),
  report: () => ink.renderToBuffer(<Report />, options),
});
