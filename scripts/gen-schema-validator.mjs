import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../', import.meta.url));
const require = createRequire(`${root}packages/tree/package.json`);
const { Ajv2020 } = require('ajv/dist/2020.js');
const standalone = require('ajv/dist/standalone').default;
const addFormats = require('ajv-formats');

const schema = JSON.parse(readFileSync(`${root}packages/schema/document.v1.json`, 'utf8'));
const ajv = new Ajv2020({
  discriminator: true,
  strict: false,
  allErrors: false,
  code: { source: true, esm: true, optimize: true },
});
addFormats(ajv, ['date-time']);
let code = standalone(ajv, ajv.compile(schema));

const replace = (from, to) => {
  if (!code.includes(from)) throw new Error(`gen-schema-validator: ajv's output has no ${from}`);
  code = code.replaceAll(from, to);
};
replace('require("ajv/dist/runtime/ucs2length").default', 'ucs2length');
replace('require("ajv-formats/dist/formats").fullFormats["date-time"]', "fullFormats['date-time']");
replace('"use strict";export const validate = validate20;export default validate20;', '');
if (/require\(/.test(code)) throw new Error('gen-schema-validator: ajv refers to another module');

writeFileSync(
  `${root}packages/tree/src/tree/schema-validator.ts`,
  `// @ts-nocheck
import { fullFormats } from 'ajv-formats/dist/formats.js';

/** The length of a string in code points, as JSON Schema counts it (ajv's ucs2length). */
function ucs2length(str) {
  let n = 0;
  for (const _ of str) n++;
  return n;
}

${code}

/** Whether \`data\` is a valid document; its problems are then in \`validate.errors\`. */
export const validate = validate20;
`,
);
