import { homedir } from 'node:os';
import { join, resolve } from 'node:path';
import { parseArgs } from 'node:util';

import type { PdfServerOptions } from './server.ts';

export const USAGE = `inkoxide-mcp: an MCP server that makes PDFs, over stdio.

  --out <folder>           Where PDFs are written (default: the folder "inkoxide" in your home folder)
  --images <folder>        Lets documents use the images in the folder, by path; may be repeated
  --remote-images <hosts>  Lets documents use images from these hosts, separated by commas
  --help                   Shows this
`;

/** The options of the command line `args`; undefined when it asks for help. Throws on a wrong one. */
export function readOptions(args: string[], home: string = homedir()): PdfServerOptions | undefined {
  const { values } = parseArgs({
    args,
    options: {
      out: { type: 'string' },
      images: { type: 'string', multiple: true },
      'remote-images': { type: 'string' },
      help: { type: 'boolean' },
    },
  });
  if (values.help) return undefined;
  const allow = (values['remote-images'] ?? '')
    .split(',')
    .map((host) => host.trim())
    .filter(Boolean);
  return {
    folder: values.out ? resolve(values.out) : join(home, 'inkoxide'),
    render: {
      localImages: { root: (values.images ?? []).map((folder) => resolve(folder)) },
      remoteImages: { allow },
    },
  };
}
