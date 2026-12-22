import { checkElement, checkText, childContext, type HostContext, rootContext } from '@inkoxide/tree';

import { COMPONENT_NAMES, hostTypeOf } from './check.ts';
import { type ElementSpec, ELEMENTS, SVG_TEXT } from './elements.ts';
import { STYLE_KEYS } from './style-keys.ts';

const passes = (check: () => void): boolean => {
  try {
    check();
    return true;
  } catch {
    return false;
  }
};

/** The definition of an element in a drawing or in the page's flow: `Text` has one for each. */
const refTo = (name: string) => ({ $ref: `#/$defs/${name}` });

/** A context for each place an element's children can be in, by the definition's name. */
function places(): Map<string, { component: string; spec: ElementSpec; inner: HostContext }> {
  const top = rootContext(undefined);
  const out = new Map<string, { component: string; spec: ElementSpec; inner: HostContext }>();
  for (const component of COMPONENT_NAMES) {
    const spec = ELEMENTS[component as keyof typeof ELEMENTS];
    out.set(component, { component, spec, inner: childContext(top, hostTypeOf(component)) });
  }
  const svg = childContext(top, hostTypeOf('Svg'));
  out.set('SvgText', { component: 'Text', spec: SVG_TEXT, inner: childContext(svg, hostTypeOf('Text')) });
  const text = childContext(top, hostTypeOf('Text'));
  const link = ELEMENTS.Link;
  out.set('TextLink', { component: 'Link', spec: link, inner: childContext(text, hostTypeOf('Link')) });
  return out;
}

/** What may be directly in `ctx`, as references to definitions. */
function childRefs(ctx: HostContext): object[] {
  const refs: object[] = COMPONENT_NAMES.filter((c) => passes(() => checkElement(ctx, hostTypeOf(c)))).map(
    (c) => {
      const inner = childContext(ctx, hostTypeOf(c));
      const elsewhere = inner !== childContext(rootContext(undefined), hostTypeOf(c));
      return refTo(elsewhere && c === 'Text' ? 'SvgText' : elsewhere && c === 'Link' ? 'TextLink' : c);
    },
  );
  if (passes(() => checkText(ctx, 'text'))) refs.unshift({ type: 'string' }, { type: 'number' });
  return refs;
}

let made: Record<string, unknown> | undefined;

/**
 * The JSON Schema (2020-12) of a JSON document: the elements, the props of each and what it may
 * hold. For editors and for tools that take a schema. It is recursive, which the strict modes of
 * model providers do not take: give those the schema of a template's data.
 */
export function documentSchema(): Record<string, unknown> {
  made ??= makeSchema();
  return structuredClone(made);
}

function makeSchema(): Record<string, unknown> {
  const $defs: Record<string, unknown> = {
    Style: {
      type: 'object',
      description: 'CSS properties in camelCase. Lengths are points, or strings with a unit.',
      properties: Object.fromEntries(Object.keys(STYLE_KEYS).map((key) => [key, true])),
      patternProperties: { '^@media ': refTo('Style') },
      additionalProperties: false,
    },
  };
  for (const [name, { component, spec, inner }] of places()) {
    const children = childRefs(inner);
    const isDrawing = name === 'SvgText' || (component !== 'Svg' && Object.hasOwn(spec.props, 'stroke'));
    const props = Object.entries(spec.props).map(([prop, schema]) => [
      prop,
      prop === 'style' && !isDrawing
        ? { anyOf: [refTo('Style'), { type: 'array', items: refTo('Style') }] }
        : schema,
    ]);
    $defs[name] = {
      type: 'object',
      description: spec.description,
      properties: {
        type: { const: component },
        ...Object.fromEntries(props),
        ...(children.length > 0 && {
          children: { anyOf: [...children, { type: 'array', items: { anyOf: children } }] },
        }),
      },
      required: ['type', ...spec.required],
      additionalProperties: false,
    };
  }
  return {
    $schema: 'https://json-schema.org/draft/2020-12/schema',
    title: 'Inkoxide JSON document',
    ...refTo('Document'),
    $defs,
  };
}
