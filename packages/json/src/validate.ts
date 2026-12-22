import type { PropSchema } from './elements.ts';
import { nearest } from './suggest.ts';

/** A value that does not match its schema: where in it, and why. */
export interface Mismatch {
  path: string;
  message: string;
}

/** `path` with the key or index `key`. */
export const at = (path: string, key: string | number): string =>
  typeof key === 'number' ? `${path}[${key}]` : path === '' ? key : `${path}.${key}`;

/** What `schema` takes, in words. */
export function expected(schema: PropSchema): string {
  if (schema.enum) return words(schema.enum.map((v) => JSON.stringify(v)));
  if (schema.anyOf) return words([...new Set(schema.anyOf.map(expected))]);
  switch (schema.type) {
    case 'object':
      return schema.properties ? `an object of ${words(Object.keys(schema.properties), 'and')}` : 'an object';
    case 'array':
      return `an array of ${schema.items ? several(schema.items) : 'values'}`;
    case 'integer':
      return 'a whole number';
    case undefined:
      return 'a value';
    default:
      return `a ${schema.type}`;
  }
}

/** What `schema` takes, for a list of them: `numbers or strings`. */
function several(schema: PropSchema): string {
  if (schema.enum) return expected(schema);
  if (schema.anyOf) return words(schema.anyOf.map(several));
  if (schema.type === 'object') return expected(schema).replace('an object', 'objects');
  return schema.type === 'integer' ? 'whole numbers' : `${schema.type ?? 'value'}s`;
}

export function words(items: readonly string[], join = 'or'): string {
  return items.length < 2 ? (items[0] ?? '') : `${items.slice(0, -1).join(', ')} ${join} ${items.at(-1)}`;
}

/** `value` as a message shows it. */
function shown(value: unknown): string {
  const text = JSON.stringify(value) ?? typeof value;
  return text.length > 60 ? `${text.slice(0, 60)}…` : text;
}

function hasType(value: unknown, type: PropSchema['type']): boolean {
  switch (type) {
    case 'array':
      return Array.isArray(value);
    case 'object':
      return typeof value === 'object' && value !== null && !Array.isArray(value);
    case 'integer':
      return Number.isInteger(value);
    case undefined:
      return true;
    default:
      return typeof value === type;
  }
}

/** Why `value` does not match `schema`: nothing when it does. */
export function mismatches(value: unknown, schema: PropSchema, path: string): Mismatch[] {
  const wrong = (hint = ''): Mismatch[] => [
    { path, message: `expected ${expected(schema)}, found ${shown(value)}${hint}` },
  ];
  if (schema.anyOf) {
    const branches = schema.anyOf.map((s) => ({ s, found: mismatches(value, s, path) }));
    if (branches.some((b) => b.found.length === 0)) return [];
    const meant = branches.find((b) => b.s.type !== undefined && hasType(value, b.s.type));
    return meant ? meant.found : wrong();
  }
  if (schema.enum) {
    if (schema.enum.includes(value as string)) return [];
    const near = typeof value === 'string' && nearest(value, schema.enum.map(String));
    return wrong(near ? `; did you mean ${JSON.stringify(near)}?` : '');
  }
  if (!hasType(value, schema.type)) return wrong();
  if (Array.isArray(value)) {
    const { minItems = 0, maxItems = Infinity } = schema;
    if (value.length < minItems || value.length > maxItems) {
      const count = maxItems === Infinity ? `at least ${minItems}` : `${minItems} to ${maxItems}`;
      return [{ path, message: `expected ${count} values, found ${value.length}` }];
    }
    return value.flatMap((v, i) => (schema.items ? mismatches(v, schema.items, at(path, i)) : []));
  }
  if (schema.properties) return objectMismatches(value as Record<string, unknown>, schema, path);
  return [];
}

function objectMismatches(value: Record<string, unknown>, schema: PropSchema, path: string): Mismatch[] {
  const { properties = {}, required = [] } = schema;
  const out: Mismatch[] = [];
  for (const [key, v] of Object.entries(value)) {
    if (v === null) continue;
    const own = Object.hasOwn(properties, key) ? properties[key] : undefined;
    if (own) out.push(...mismatches(v, own, at(path, key)));
    else {
      const near = nearest(key, Object.keys(properties));
      out.push({
        path: at(path, key),
        message: `unknown key "${key}"; ${near ? `did you mean "${near}"?` : `it takes ${words(Object.keys(properties), 'and')}`}`,
      });
    }
  }
  for (const key of required) {
    if (value[key] === undefined || value[key] === null)
      out.push({ path: at(path, key), message: `"${key}" is missing` });
  }
  return out;
}
