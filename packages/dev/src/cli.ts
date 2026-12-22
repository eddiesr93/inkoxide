#!/usr/bin/env node
import { spawn } from 'node:child_process';
import { parseArgs } from 'node:util';

import { type Framework, FRAMEWORKS } from './frameworks.ts';
import { startDev } from './server.ts';

const USAGE = `inkoxide-dev: shows PDF templates while you write them.

  inkoxide-dev <files or folders…>

  --port <number>       The port of the preview (4300)
  --open                Opens the preview in the browser
  --framework <name>    react, vue, svelte or json, for templates that do not tell by themselves
  --config <file>       A Vite config to compile the templates with
  --help                Shows this
`;

function read() {
  const { values, positionals } = parseArgs({
    allowPositionals: true,
    options: {
      port: { type: 'string', default: '4300' },
      open: { type: 'boolean', default: false },
      framework: { type: 'string' },
      config: { type: 'string' },
      help: { type: 'boolean', default: false },
    },
  });
  const { framework } = values;
  if (framework !== undefined && !FRAMEWORKS.includes(framework as Framework))
    throw new Error(`--framework is one of ${FRAMEWORKS.join(', ')}.`);
  const port = Number(values.port);
  if (!Number.isInteger(port) || port < 0 || port > 65_535)
    throw new Error('--port is a number from 0 to 65535.');
  return { ...values, port, framework: framework as Framework | undefined, templates: positionals };
}

function openInBrowser(url: string): void {
  const [command, ...args] =
    process.platform === 'darwin'
      ? ['open']
      : process.platform === 'win32'
        ? ['cmd', '/c', 'start', '']
        : ['xdg-open'];
  spawn(command as string, [...args, url], { stdio: 'ignore', detached: true })
    .on('error', () => {})
    .unref();
}

try {
  const { help, open, templates, port, framework, config } = read();
  if (help || templates.length === 0) {
    console.log(USAGE);
    process.exit(help ? 0 : 2);
  }
  const server = await startDev({
    templates,
    port,
    ...(framework && { framework }),
    ...(config !== undefined && { config }),
  });
  console.log(`\n  The preview is at ${server.url}\n`);
  if (open) openInBrowser(server.url);
  for (const signal of ['SIGINT', 'SIGTERM'] as const)
    process.once(signal, () => void server.close().then(() => process.exit(0)));
} catch (e) {
  console.error((e as Error).message);
  process.exit(1);
}
