/**
 * What is wrong with a JSON document, all of it at once: a model that writes one fixes every
 * problem in one go, where an error for the first would cost it a round for each.
 */
import {
  checkElement,
  checkText,
  childContext,
  HOST,
  type HostContext,
  type HostType,
  rootContext,
  type StyleProp,
  TemplateError,
  type TemplateIssue,
} from '@inkoxide/tree';
import { classStyle, isUnsupportedClass, withStyleProp } from '@inkoxide/tree/internal';

import { type ElementSpec, ELEMENTS, SVG_STYLE, SVG_TEXT } from './elements.ts';
import { STYLE_KEYS } from './style-keys.ts';
import { elementFor, nearest, propAdvice } from './suggest.ts';
import { at, mismatches } from './validate.ts';

/** Most problems reported for a document. */
export const MAX_ISSUES = 50;

/** How deep elements may be in each other: a document of people's needs a dozen. */
const MAX_DEPTH = 100;

const PAGE = { width: 595.28, height: 841.89 };
const FONT_SIZE = 12;

const COMPONENTS = Object.keys(ELEMENTS);
const FIELDS = ['TextField', 'Checkbox', 'Radio', 'Select', 'List', 'SignatureField'];

/** The names of the elements, as their `type` has them. */
export const COMPONENT_NAMES: readonly string[] = COMPONENTS;

/** The host type of a component: every form field is a `Field`. */
export const hostTypeOf = (component: string): HostType =>
  FIELDS.includes(component) ? HOST.Field : HOST[component as keyof typeof HOST];

export const isObject = (v: unknown): v is Record<string, unknown> =>
  typeof v === 'object' && v !== null && !Array.isArray(v);

/** An element's children as a list. */
export function childrenOf(element: Record<string, unknown>): { child: unknown; path: string }[] {
  const { children } = element;
  if (children === undefined) return [];
  return Array.isArray(children)
    ? children.map((child: unknown, i) => ({ child, path: `children[${i}]` }))
    : [{ child: children, path: 'children' }];
}

/** Every problem of the document `doc` that can be told from it alone, at most `MAX_ISSUES`. */
export function findIssues(doc: unknown): TemplateIssue[] {
  const issues: TemplateIssue[] = [];
  const add = (path: string, code: string, message: string, component?: string) => {
    if (issues.length < MAX_ISSUES)
      issues.push({ path, code, message, ...(component !== undefined && { component }) });
  };

  const placed = (check: () => void, path: string, component?: string): boolean => {
    try {
      check();
      return true;
    } catch (e) {
      if (!(e instanceof TemplateError)) throw e;
      add(path, 'WRONG_PLACE', e.message, component);
      return false;
    }
  };

  const walk = (node: unknown, ctx: HostContext, path: string, depth: number): void => {
    if (issues.length >= MAX_ISSUES || node === null || typeof node === 'boolean') return;
    if (typeof node === 'string' || typeof node === 'number') {
      if (String(node).trim() !== '') placed(() => checkText(ctx, String(node)), path);
      return;
    }
    if (!isObject(node)) {
      add(path, 'INVALID_ELEMENT', `Expected an element, a string or a number, found ${describe(node)}.`);
      return;
    }
    if (depth > MAX_DEPTH) {
      add(path, 'TOO_DEEP', `Elements are more than ${MAX_DEPTH} deep in each other.`);
      return;
    }
    const component = componentOf(node, path, add);
    const type = hostTypeOf(component);
    placed(() => checkElement(ctx, type), path, component);
    const inner = childContext(ctx, type);
    const inSvg = component === 'Text' && inner !== childContext(rootContext(undefined), type);
    const spec = inSvg ? SVG_TEXT : ELEMENTS[component as keyof typeof ELEMENTS];
    if (node.type === component) checkProps(node, component, spec, path, add);
    for (const { child, path: key } of childrenOf(node)) walk(child, inner, at(path, key), depth + 1);
  };

  if (typeof doc === 'string') {
    add('', 'INVALID_ELEMENT', 'The document is a string: parse it first (JSON.parse).');
  } else if (!isObject(doc)) {
    add('', 'INVALID_ELEMENT', `Expected a Document element, found ${describe(doc)}.`);
  } else {
    walk(doc, rootContext(undefined), '', 0);
  }
  return issues;
}

type Add = (path: string, code: string, message: string, component?: string) => void;

const describe = (v: unknown): string =>
  Array.isArray(v) ? 'an array' : v === null ? 'null' : v === undefined ? 'nothing' : `a ${typeof v}`;

/** The component of `node`; for an unknown one, the one it was meant to be, so its content is checked. */
function componentOf(node: Record<string, unknown>, path: string, add: Add): string {
  const { type } = node;
  if (typeof type !== 'string') {
    add(
      path,
      'UNKNOWN_ELEMENT',
      `An element needs a "type": one of ${COMPONENTS.slice(0, 12).join(', ')}, …`,
    );
    return 'View';
  }
  if (Object.hasOwn(ELEMENTS, type)) return type;
  const meant = elementFor(type, COMPONENTS);
  add(
    at(path, 'type'),
    'UNKNOWN_ELEMENT',
    `Unknown element "${type}"${meant ? `; use "${meant}"` : `; the elements are ${COMPONENTS.join(', ')}`}.`,
  );
  return meant ?? 'View';
}

/** Whether `style` on it is SVG attributes: an element inside an `Svg`. */
const isShape = (component: string, spec: ElementSpec): boolean =>
  component !== 'Svg' && Object.hasOwn(spec.props, 'stroke');

function checkProps(
  node: Record<string, unknown>,
  component: string,
  spec: ElementSpec,
  path: string,
  add: Add,
): void {
  const names = Object.keys(spec.props);
  for (const [prop, value] of Object.entries(node)) {
    if (prop === 'type' || prop === 'children' || value === null || value === undefined) continue;
    const schema = Object.hasOwn(spec.props, prop) ? spec.props[prop] : undefined;
    const where = at(path, prop);
    if (!schema) {
      const advice = propAdvice(prop, names);
      const takes = names.length > 0 ? `it takes ${names.join(', ')}` : 'it takes none';
      add(where, 'UNKNOWN_PROP', `${component} has no prop "${prop}"; ${advice ?? takes}.`, component);
    } else if (prop === 'style' && isShape(component, spec)) {
      for (const m of mismatches(value, SVG_STYLE, where))
        add(m.path, 'INVALID_STYLE', `${component} style: ${m.message}.`, component);
    } else if (prop === 'style') {
      checkStyle(value, component, where, add);
    } else {
      for (const m of mismatches(value, schema, where))
        add(m.path, 'INVALID_PROP', `${component} ${prop}: ${m.message}.`, component);
      if (prop === 'className' && typeof value === 'string') checkClasses(value, component, where, add);
    }
  }
  for (const prop of spec.required) {
    if (node[prop] === undefined || node[prop] === null)
      add(path, 'MISSING_PROP', `${component} needs "${prop}".`, component);
  }
}

/** Each class of `className` that Tailwind or the engine does not have. */
function checkClasses(className: string, component: string, path: string, add: Add): void {
  const problem = (classes: string): string | undefined => {
    try {
      classStyle(classes, { parentFontSize: FONT_SIZE, fontSize: undefined, page: PAGE });
      return undefined;
    } catch (e) {
      if (isUnsupportedClass(e)) return e.message;
      throw e;
    }
  };
  const whole = problem(className);
  if (whole === undefined) return;
  const each = new Set(className.split(/\s+/).flatMap((c) => (c && problem(c)) || []));
  for (const message of each.size > 0 ? each : [whole])
    add(path, 'UNSUPPORTED_CLASS', `${message}.`, component);
}

/** Each property of `style` that is unknown or has a wrong value. */
function checkStyle(style: unknown, component: string, path: string, add: Add): void {
  const parts = Array.isArray(style)
    ? style.map((part: unknown, i) => ({ part, path: at(path, i) }))
    : [{ part: style, path }];
  for (const { part, path } of parts) {
    if (part === null || part === false) continue;
    if (!isObject(part)) {
      add(path, 'INVALID_STYLE', `Expected an object of CSS properties, found ${describe(part)}.`, component);
      continue;
    }
    for (const [key, value] of Object.entries(part)) {
      if (value === null || value === undefined) continue;
      try {
        withStyleProp({}, { [key]: value } as StyleProp, FONT_SIZE, PAGE);
      } catch (e) {
        const near = Object.hasOwn(STYLE_KEYS, key) ? undefined : nearest(key, Object.keys(STYLE_KEYS));
        const hint = near ? `; did you mean "${near}"?` : '.';
        add(at(path, key), 'INVALID_STYLE', `${component} style: ${(e as Error).message}${hint}`, component);
      }
    }
  }
}
