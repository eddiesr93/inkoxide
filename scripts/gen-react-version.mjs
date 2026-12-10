import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../', import.meta.url));
const { version } = JSON.parse(readFileSync(`${root}packages/react/package.json`, 'utf8'));
writeFileSync(
  `${root}packages/react/src/version.ts`,
  `/** This package's version, given to React's developer tools. */\n` +
    `export const VERSION = ${JSON.stringify(version).replaceAll('"', "'")};\n`,
);
