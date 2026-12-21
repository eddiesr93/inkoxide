#!/usr/bin/env node
import { serveStdio } from '@modelcontextprotocol/server/stdio';

import { readOptions, USAGE } from './options.ts';
import { createServer, type PdfServerOptions } from './server.ts';

function options(): PdfServerOptions | undefined {
  try {
    return readOptions(process.argv.slice(2));
  } catch (e) {
    console.error(`${(e as Error).message}\n\n${USAGE}`);
    process.exit(2);
  }
}

const read = options();
if (read) {
  const handle = serveStdio(() => createServer(read));
  for (const signal of ['SIGINT', 'SIGTERM'] as const) process.once(signal, () => void handle.close());
} else {
  console.error(USAGE);
}
