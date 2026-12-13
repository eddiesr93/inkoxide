import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

import { compile } from 'json-schema-to-typescript';

const root = fileURLToPath(new URL('../', import.meta.url));
const raw = readFileSync(`${root}packages/schema/document.v2.json`, 'utf8');
const schema = JSON.parse(raw);

const input = structuredClone(schema);
input.title = 'Document';
for (const [name, def] of Object.entries(input.$defs)) def.title = name;
input.$defs.Node = { title: 'Node', oneOf: input.$defs.Node.oneOf };
for (const def of Object.values(input.$defs)) {
  if (def.oneOf?.every((b) => b.required && !b.$ref && !b.type)) delete def.oneOf;
}
const isObject = (b) => b.type === 'object' && b.properties;
for (const def of Object.values(input.$defs)) {
  if (!def.oneOf) continue;
  def.oneOf = def.oneOf.flatMap((b) => {
    const target = b.$ref && input.$defs[b.$ref.split('/').pop()];
    return target?.oneOf?.some(isObject) ? structuredClone(target.oneOf) : [b];
  });
  const objects = def.oneOf.filter(isObject);
  if (objects.length < 2) continue;
  for (const o of objects) {
    for (const other of objects) {
      for (const k of Object.keys(other.properties)) o.properties[k] ??= { tsType: 'never' };
    }
  }
}
for (const def of Object.values(input.$defs)) {
  if (!def.oneOf?.length || !def.oneOf.every((b) => b.$ref)) continue;
  const targets = def.oneOf.map((b) => input.$defs[b.$ref.split('/').pop()]);
  if (!targets.every((t) => isObject(t) && t.properties.kind)) continue;
  for (const o of targets) {
    for (const other of targets) {
      for (const k of Object.keys(other.properties)) o.properties[k] ??= { tsType: 'never' };
    }
  }
}
(function tuples(v) {
  if (Array.isArray(v)) return v.forEach(tuples);
  if (!v || typeof v !== 'object') return;
  if (v.prefixItems) {
    v.items = v.prefixItems;
    delete v.prefixItems;
  }
  Object.values(v).forEach(tuples);
})(input);
(function wrapRefs(v) {
  if (Array.isArray(v)) return v.forEach(wrapRefs);
  if (!v || typeof v !== 'object') return;
  for (const k of Object.keys(v)) {
    const c = v[k];
    if (c && typeof c === 'object' && !Array.isArray(c) && c.$ref && Object.keys(c).length > 1) {
      const { $ref, ...rest } = c;
      v[k] = { ...rest, allOf: [{ $ref }] };
    }
    wrapRefs(v[k]);
  }
})(input);

const types = await compile(input, 'Document', {
  bannerComment: '',
  unreachableDefinitions: true,
  strictIndexSignatures: true,
  style: { singleQuote: true, printWidth: 100 },
});

const exports = `
/** The document \`version\` this schema describes. */
export declare const SCHEMA_VERSION: 2;
/** The JSON Schema (draft 2020-12), for client-side validation with e.g. ajv. */
export declare const schema: Record<string, unknown>;
/**
 * The engine's error path (\`pages[0].children[3].font\`) for an ajv error.
 * For \`additionalProperties\` and \`required\` errors the offending
 * property is appended, as the engine does.
 */
export declare function enginePath(error: {
  instancePath: string;
  keyword?: string;
  params?: Record<string, unknown>;
}): string;
`;

writeFileSync(`${root}packages/schema/index.d.ts`, types + exports);
