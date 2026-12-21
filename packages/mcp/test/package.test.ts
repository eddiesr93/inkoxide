import { readFileSync } from 'node:fs';

import { expect, it } from 'vitest';

const read = (file: string) => JSON.parse(readFileSync(new URL(`../${file}`, import.meta.url), 'utf8'));

it('describes the package to the MCP Registry as it is published', () => {
  const pkg = read('package.json');
  const server = read('server.json');
  expect(server.name).toBe(pkg.mcpName);
  expect(server.version).toBe(pkg.version);
  expect(server.packages).toMatchObject([{ identifier: pkg.name, version: pkg.version }]);
  expect(server.description.length).toBeLessThanOrEqual(100);
});
