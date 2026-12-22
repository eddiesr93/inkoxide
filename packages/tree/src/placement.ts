import { HOST, type HostType } from './components/index.ts';
import { TemplateError } from './errors.ts';
import { componentStack, type Container, hostName, isHostType, type Node } from './nodes.ts';
import { SVG_TAGS } from './tree/svg.ts';

export interface HostContext {
  /**
   * Host type of the nearest host ancestor (`'root'` at the top). React asks for the context of an
   * element's children before it creates the element, so this can be an unknown type (`div`):
   * its children fail first, against it.
   */
  parent: HostType | 'root' | (string & {});
}

const ROOT_CONTEXT: HostContext = { parent: 'root' };
const contexts = new Map<string, HostContext>();
export const contextFor = (parent: string): HostContext => {
  let c = contexts.get(parent);
  if (!c) {
    c = { parent };
    contexts.set(parent, c);
  }
  return c;
};

const FLOW = new Set<string>([
  HOST.View,
  HOST.Text,
  HOST.Link,
  HOST.Image,
  HOST.ImageBackground,
  HOST.Table,
  HOST.PageBreak,
  HOST.Spacer,
  HOST.Field,
  HOST.FieldSet,
  HOST.Note,
  HOST.Attachment,
  HOST.Svg,
  HOST.Canvas,
  HOST.QRCode,
  HOST.Barcode,
]);
const INLINE = new Set<string>([
  HOST.Text,
  HOST.Link,
  HOST.Image,
  HOST.Note,
  HOST.Attachment,
  HOST.PageNumber,
  HOST.TotalPages,
  HOST.PageRef,
  HOST.BookmarkTitle,
  HOST.Leader,
  HOST.Footnote,
]);
const SVG_SHAPES = new Set<string>([
  HOST.Path,
  HOST.Rect,
  HOST.Circle,
  HOST.Ellipse,
  HOST.Line,
  HOST.Polyline,
  HOST.Polygon,
]);
/**
 * What goes in an `<Svg>`, `<G>`, `<Defs>`, `<ClipPath>` or `<Marker>`: every SVG primitive but
 * `<Stop>`, `<Tspan>` and `<TextPath>`, and `<Text>`.
 */
const SVG_CONTENT = new Set<string>(
  Object.keys(SVG_TAGS).filter((t) => t !== HOST.Stop && t !== HOST.Tspan && t !== HOST.TextPath),
);
/** The context inside SVG text (a `Tspan` or a `TextPath`): strings and `Tspan`. */
const SVG_TEXT = 'ink-svg-text';
/** The context of a `Text` in an `<Svg>`: strings, `Tspan` and `TextPath`. */
const SVG_TEXT_ROOT = 'ink-svg-text-root';
const LEAF = new Set<string>([
  HOST.Image,
  HOST.PageBreak,
  HOST.Spacer,
  HOST.PageNumber,
  HOST.TotalPages,
  HOST.PageRef,
  HOST.BookmarkTitle,
  HOST.Leader,
  HOST.Field,
  HOST.Canvas,
  HOST.QRCode,
  HOST.Barcode,
  HOST.Stop,
  ...SVG_SHAPES,
]);

/** Which host types may appear directly inside which. Strings: see TEXT_PARENTS. */
function allowed(parent: HostContext['parent'], child: HostType): boolean {
  switch (parent) {
    case 'root':
      return child === HOST.Document;
    case HOST.Document:
      return child === HOST.Page || child === HOST.PdfPages;
    case HOST.Page:
      return FLOW.has(child) || child === HOST.Header || child === HOST.Footer;
    case HOST.PdfPages:
      return child === HOST.Header || child === HOST.Footer;
    case HOST.Text:
      return INLINE.has(child);
    case HOST.Footnote:
      return INLINE.has(child) && child !== HOST.Footnote;
    case HOST.Table:
      return child === HOST.Row;
    case HOST.Row:
      return child === HOST.Cell;
    case HOST.Header:
    case HOST.Footer:
    case HOST.View:
    case HOST.ImageBackground:
    case HOST.Link:
    case HOST.FieldSet:
    case HOST.Cell:
      return FLOW.has(child);
    case HOST.Svg:
    case HOST.G:
    case HOST.Defs:
    case HOST.ClipPath:
    case HOST.Marker:
      return SVG_CONTENT.has(child) || child === HOST.Text;
    case SVG_TEXT:
      return child === HOST.Tspan;
    case SVG_TEXT_ROOT:
      return child === HOST.Tspan || child === HOST.TextPath;
    case HOST.LinearGradient:
    case HOST.RadialGradient:
      return child === HOST.Stop;
    default:
      return false;
  }
}

/** Containers where bare strings are allowed (they become an anonymous text node). */
const TEXT_PARENTS = new Set<string>([
  HOST.Text,
  HOST.Footnote,
  HOST.View,
  HOST.ImageBackground,
  HOST.Link,
  HOST.FieldSet,
  HOST.Note,
  HOST.Attachment,
  HOST.Cell,
  HOST.Header,
  HOST.Footer,
  HOST.Page,
]);

/** Where a string placed in `parent`, which takes no strings, belongs instead. */
function textAdvice(parent: HostContext['parent']): string {
  switch (parent) {
    case 'root':
      return 'render a <Document> with a <Page>, and put it in the page';
    case HOST.Document:
      return 'put it in a <Page>';
    case HOST.PdfPages:
      return 'put it in its <Header> or <Footer>';
    case HOST.Table:
      return 'put it in a <Cell> of a <Row>';
    case HOST.Row:
      return 'put it in a <Cell>';
    default:
      return 'wrap it in <Text>';
  }
}

const name = (type: string): string => (type === 'root' ? 'the root' : `<${hostName(type)}>`);

function placementError(parent: HostContext['parent'], child: string): TemplateError {
  if (!isHostType(child)) {
    return new TemplateError(
      `<${child}> is not an Inkoxide component. Templates use only Inkoxide components (View, Text, Table, …), not HTML elements.`,
    );
  }
  if (LEAF.has(parent)) return new TemplateError(`${name(parent)} cannot have children.`);
  if (child === HOST.TextPath) {
    return new TemplateError('<TextPath> goes directly inside a <Text> in an <Svg>.');
  }
  if (parent === SVG_TEXT || parent === SVG_TEXT_ROOT) {
    return new TemplateError(
      `${name(child)} cannot be inside SVG text; a <Text> in an <Svg> holds strings, <Tspan> and <TextPath>.`,
    );
  }
  if (child === HOST.Tspan) {
    return new TemplateError('<Tspan> goes inside a <Text> in an <Svg>.');
  }
  if (parent === HOST.Note || parent === HOST.Attachment) {
    const article = parent === HOST.Note ? 'A' : 'An';
    return new TemplateError(
      `${article} ${name(parent)} contains only text: ${name(child)} cannot be inside it.`,
    );
  }
  if (parent === HOST.Footnote) {
    return new TemplateError(
      child === HOST.Footnote
        ? 'A <Footnote> cannot be inside another.'
        : `${name(child)} cannot be inside <Footnote>, which contains what a <Text> does.`,
    );
  }
  if (parent === HOST.Text) {
    return new TemplateError(
      `${name(child)} cannot be inside <Text>. A Text contains only strings, numbers, <Text>, <Link>, <Image>, <Note>, <Attachment>, <PageNumber>, <TotalPages>, <PageRef>, <BookmarkTitle>, <Leader> and <Footnote>.`,
    );
  }
  if (
    child === HOST.PageNumber ||
    child === HOST.TotalPages ||
    child === HOST.PageRef ||
    child === HOST.BookmarkTitle ||
    child === HOST.Leader ||
    child === HOST.Footnote
  ) {
    return new TemplateError(`${name(child)} must be inside a <Text>.`);
  }
  if (Object.hasOwn(SVG_TAGS, child)) {
    return new TemplateError(`${name(child)} is an SVG primitive: it goes inside <Svg>.`);
  }
  if (parent === HOST.Svg || SVG_CONTENT.has(parent)) {
    return new TemplateError(`${name(child)} cannot be inside ${name(parent)}; only SVG primitives can.`);
  }
  if (child === HOST.Header || child === HOST.Footer) {
    return new TemplateError(`${name(child)} must be a direct child of <Page> or <PdfPages>.`);
  }
  if (parent === HOST.PdfPages) {
    return new TemplateError(
      `${name(child)} cannot be inside <PdfPages>, which contains only a <Header> and a <Footer>.`,
    );
  }
  if (child === HOST.PdfPages) {
    return new TemplateError('<PdfPages> goes directly inside <Document>, beside the <Page>s.');
  }
  if (parent === 'root') return new TemplateError('A template must render one <Document> at the top.');
  return new TemplateError(`${name(child)} cannot be inside ${name(parent)}.`);
}

/**
 * The context of the children of an element of `type` in `parent`. A Link inside a Text is an
 * inline run: its content follows the rules of Text (and in a Footnote, of the Footnote). A Text in SVG content is SVG text, and so is
 * a Tspan.
 */
export function childContext(parent: HostContext, type: string): HostContext {
  if (type === HOST.Link && (parent.parent === HOST.Text || parent.parent === HOST.Footnote)) {
    return parent;
  }
  const inSvg = parent.parent === HOST.Svg || SVG_CONTENT.has(parent.parent);
  if (type === HOST.Text && inSvg) return contextFor(SVG_TEXT_ROOT);
  if (type === HOST.Tspan || type === HOST.TextPath) return contextFor(SVG_TEXT);
  return contextFor(type);
}

/** The context at the top of a root: inside `parent` for a `render` prop's content. */
export function rootContext(parent: HostType | undefined): HostContext {
  return parent ? contextFor(parent) : ROOT_CONTEXT;
}

/** Throws the TemplateError of an element of `type` that cannot go in `ctx`. */
export function checkElement(ctx: HostContext, type: string): asserts type is HostType {
  if (!isHostType(type) || !allowed(ctx.parent, type)) throw placementError(ctx.parent, type);
}

/** Throws the TemplateError of a string that cannot go in `ctx`. */
export function checkText(ctx: HostContext, text: string): void {
  if (ctx.parent === SVG_TEXT || ctx.parent === SVG_TEXT_ROOT) return;
  if (ctx.parent === HOST.Svg || SVG_CONTENT.has(ctx.parent)) {
    throw new TemplateError('Text inside <Svg> goes in a <Text>: <Text x={10} y={20}>…</Text>.');
  }
  if (!TEXT_PARENTS.has(ctx.parent)) {
    const shown = `Text "${text.length > 40 ? `${text.slice(0, 40)}…` : text}"`;
    if (ctx.parent !== 'root' && !isHostType(ctx.parent)) throw placementError('root', ctx.parent);
    if (LEAF.has(ctx.parent)) throw new TemplateError(`${shown}: ${name(ctx.parent)} cannot have children.`);
    throw new TemplateError(
      `${shown} cannot be directly inside ${name(ctx.parent)}; ${textAdvice(ctx.parent)}.`,
    );
  }
}

/**
 * Checks a whole tree, for a front end that cannot check nodes as it creates them: the first node
 * in the wrong place throws its TemplateError, with the node's component stack.
 */
export function checkTree(container: Container): void {
  const walk = (nodes: readonly Node[], ctx: HostContext): void => {
    for (const node of nodes) {
      try {
        if (node.kind === 'text') checkText(ctx, node.text);
        else checkElement(ctx, node.type);
      } catch (e) {
        if (e instanceof TemplateError) {
          e.componentStack ??= componentStack(node);
          e.path ??= node.path;
        }
        throw e;
      }
      if (node.kind === 'element') walk(node.children, childContext(ctx, node.type));
    }
  };
  walk(container.children, rootContext(container.parent));
}
