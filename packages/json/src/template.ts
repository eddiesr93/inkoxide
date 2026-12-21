import type { Document } from '@inkoxide/schema';
import {
  type Instance,
  loadTailwind,
  type Node,
  TemplateError,
  type TemplateIssue,
  templateFunctions,
  type TreeOptions,
  type TreeResult,
} from '@inkoxide/tree';

import { childrenOf, findIssues, hostTypeOf, isObject, MAX_ISSUES } from './check.ts';
import type { JsonDocument } from './types.ts';
import { at } from './validate.ts';

/** The field components' `kind`, by their name. */
const KINDS: Readonly<Record<string, string>> = {
  TextField: 'text',
  Checkbox: 'checkbox',
  Radio: 'radio',
  Select: 'select',
  List: 'list',
  SignatureField: 'signature',
};

/** An element and the ones it is in, for the component stacks of errors. */
interface Origin {
  component: string;
  parent: Origin | undefined;
}

function trace(origin: unknown): string[] {
  const names: string[] = [];
  for (let o = origin as Origin | undefined; o; o = o.parent) names.push(o.component);
  return names;
}

/** A file of a `Document`, with its bytes when its `data` is base64. */
function attachmentOf({ encoding, data, ...file }: Record<string, unknown>): object {
  if (encoding === undefined) return { ...file, data };
  let text: string;
  try {
    text = atob(String(data));
  } catch {
    throw new TemplateError(`<Document attachments> (${String(file.name)}): data is not base64.`, {
      kind: 'props',
    });
  }
  return { ...file, data: Uint8Array.from(text, (c) => c.charCodeAt(0)) };
}

/** The host nodes of `value`, an element or what it holds. The document has been checked. */
function nodesOf(value: unknown, parent: Origin | undefined, path: string): Node[] {
  if (typeof value === 'string' || typeof value === 'number') {
    return [{ kind: 'text', text: String(value), origin: parent, trace, path }];
  }
  if (!isObject(value)) return [];
  const { type, children: _, symbology, ...rest } = value;
  const component = String(type);
  const origin: Origin = { component, parent };
  const props = Object.fromEntries(Object.entries(rest).filter(([, v]) => v !== null));
  if (symbology !== undefined) props.type = symbology;
  if (Object.hasOwn(KINDS, component)) props.kind = KINDS[component];
  if (component === 'Document' && Array.isArray(props.attachments)) {
    props.attachments = props.attachments.map(attachmentOf);
  }
  const children = childrenOf(value).flatMap(({ child, path: key }) => nodesOf(child, origin, at(path, key)));
  const element: Instance = {
    kind: 'element',
    type: hostTypeOf(component),
    props,
    children,
    origin,
    trace,
    path,
  };
  return [element];
}

const functions = templateFunctions<unknown>((doc) => ({ children: nodesOf(doc, undefined, '') }));

/** The error of a document with `issues`: its first, and all of them. */
function issuesError(issues: readonly TemplateIssue[], cause?: unknown): TemplateError {
  const [first] = issues;
  const where = first?.path ? ` (at ${first.path})` : '';
  const more = issues.length - 1;
  const others = more > 0 ? ` And ${more} more ${more === 1 ? 'problem' : 'problems'}: see issues.` : '';
  return new TemplateError(`${first?.message ?? 'The document is not valid.'}${where}${others}`, {
    kind: 'props',
    path: first?.path,
    issues,
    cause,
  });
}

/**
 * The document tree of a JSON document. Every problem it has is in the `issues` of the
 * TemplateError it throws. Synchronous, so `init` or `renderToTree` has to have loaded Tailwind.
 */
export function renderTemplate(doc: JsonDocument, opts: TreeOptions = {}): TreeResult {
  const issues = findIssues(doc);
  if (issues.length > 0) throw issuesError(issues);
  try {
    return functions.renderTemplate(doc, opts);
  } catch (e) {
    if (!(e instanceof TemplateError) || e.path === undefined) throw e;
    throw issuesError(buildIssues(doc, opts, e), e);
  }
}

/** The element at `path` in `doc`, and what replaces it there. */
function slotOf(doc: unknown, path: string): { element: unknown; set: (v: unknown) => void } | undefined {
  let element = doc;
  let set: ((v: unknown) => void) | undefined;
  for (const [, key, index] of path.matchAll(/(children)(?:\[(\d+)\])?/g)) {
    if (!isObject(element) || key === undefined) return undefined;
    const holder = element;
    const { children } = holder;
    if (index === undefined) {
      element = children;
      set = (v) => {
        holder.children = v;
      };
    } else {
      if (!Array.isArray(children)) return undefined;
      const i = Number(index);
      element = children[i];
      set = (v) => {
        children[i] = v;
      };
    }
  }
  return set && { element, set };
}

/**
 * The problems only building the tree finds (a class an element does not take), `first` and those
 * after it: the element of each is taken out of a copy of the document, which is built again.
 */
function buildIssues(doc: unknown, opts: TreeOptions, first: TemplateError): TemplateIssue[] {
  const issues: TemplateIssue[] = [];
  const copy: unknown = structuredClone(doc);
  const emptied = new Set<string>();
  let error: unknown = first;
  while (error instanceof TemplateError && error.path !== undefined && issues.length < MAX_ISSUES) {
    const { path, message } = error;
    const [component] = trace(slotOrigin(copy, path));
    issues.push({ path, message, code: 'INVALID_ELEMENT', ...(component && { component }) });
    const slot = slotOf(copy, path);
    if (!slot || !isObject(slot.element) || emptied.has(path)) break;
    emptied.add(path);
    const { type, children } = slot.element;
    slot.set(type === 'Page' ? { type, children } : null);
    try {
      functions.renderTemplate(copy, opts).dispose();
      break;
    } catch (e) {
      error = e;
    }
    const again = error instanceof TemplateError ? error.path : undefined;
    if (again !== undefined && [...emptied].some((p) => p !== again && p.startsWith(`${again}.`))) break;
  }
  return issues;
}

function slotOrigin(doc: unknown, path: string): Origin | undefined {
  const element = path === '' ? doc : slotOf(doc, path)?.element;
  return isObject(element) ? { component: String(element.type), parent: undefined } : undefined;
}

/** The document tree of a JSON document, after loading Tailwind when it is installed. */
export async function renderToTree(doc: JsonDocument, opts?: TreeOptions): Promise<Document> {
  await loadTailwind();
  const tree = renderTemplate(doc, opts);
  tree.dispose();
  return tree.document;
}
