import type {
  EdgesNumber,
  AttachmentDecl,
  AttachmentNode,
  BackgroundImage,
  BoxNode,
  Color as SchemaColor,
  ColumnSpec,
  Document,
  FieldNode,
  FontDecl,
  ImageNode,
  Meta,
  NoteNode,
  PageFilter,
  PageSpec,
  PdfPages,
  Node as SchemaNode,
  Style,
  TableCell,
  TableNode,
  TableRow,
  TextNode,
  TextRun,
  TextRunBookmarkTitle,
  TextRunImage,
  TextRunLeader,
  TextRunPageNumber,
  TextRunTotalPages,
} from '@inkoxide/schema';
import { parseColor, round, SVG_ONLY, type FlatStyle, type Units } from '@inkoxide/style';

/** What a note holds, as a `note` node or run takes it. */
type Note = Pick<NoteNode, 'contents' | 'author' | 'color' | 'open' | 'icon'>;
/** What an attachment's icon holds, as an `attachment` node or run takes it. */
type Attachment = Pick<AttachmentNode, 'file' | 'icon' | 'color' | 'contents'>;
/** What a run shows in place of text. */
type Shows =
  | Pick<TextRunPageNumber, 'kind' | 'of'>
  | Pick<TextRunTotalPages, 'kind'>
  | Pick<TextRunLeader, 'kind' | 'pattern'>
  | Pick<TextRunBookmarkTitle, 'kind' | 'level'>;

import { type DrawingFont, Painter } from '../canvas.ts';
import {
  aspect,
  barcodeSymbol,
  type BarcodeSymbol,
  type BarcodeType,
  type QrLevel,
  qrSymbol,
  symbolSvg,
} from '../codes/index.ts';
import {
  type AbsoluteLength,
  type AttachmentFile,
  type BookmarkProp,
  type BreakProp,
  type FieldProps,
  HOST,
  HOST_NAME,
  type HyphenationCallback,
  type Length,
  type PageInfo,
  type PageProps,
  type PageSize,
  type Style as StyleInput,
} from '../components/index.ts';
import { type Fail, TemplateError, type TemplateErrorInit } from '../errors.ts';
import type { FontRegistry } from '../fonts/registry.ts';
import { type Container, componentNames, componentStack, type Instance, type Node } from '../nodes.ts';
import { classStyle, defaultFamily, isUnsupportedClass } from '../tailwind.ts';
import { textFieldFormat } from './formats.ts';
import { ImageTable, type ImageTableOptions, type PendingImage } from './images.ts';
import {
  documentPdfA,
  documentEncryption,
  documentPdfUa,
  type OutputOptions,
  outputOptions,
} from './output.ts';
import { PRESET_NAMES, presetSize } from './page-sizes.ts';
import {
  BLOCK_ONLY,
  blockOnly,
  commonProps,
  flowOnlyProp,
  isEl,
  isFixed,
  paginates,
  toBookmark,
  toBreak,
} from './props.ts';
import {
  boxKeys,
  boxStyle,
  callbackOf,
  hasInherited,
  inherit,
  layered,
  onWhite,
  resolveColor,
  runAlignOf,
  sidesOf,
  styleBreaks,
  type TextCtx,
  textNodeStyle,
  styleFontSize,
  textOnlyKeys,
  toPt,
  usesPatterns,
  withStyleProp,
} from './style.ts';
import { base64, type SvgTextFonts, svgDataUrl, svgDocument, svgMarkup } from './svg.ts';
import { Hyphenator, transformText } from './text.ts';
import { type FlowKey, stackVariants } from './variants.ts';

export interface BuildOptions {
  /** The fonts, and the `hyphenationCallback` of every `Text` without its own. */
  fonts: FontRegistry;
  /** Record which instance produced each output object (for error paths). */
  track?: boolean;
  /** Page count from a previous render, for `render` props (1 when unknown). */
  pageCount?: number;
  /** The caller's image ids and policies, and the id table shared with the tree's rebuilds. */
  images: ImageTableOptions;
  /**
   * The front end's own: renders the `render` prop of an element for one page, in a root of its
   * own inside the element's host type, and gives the nodes it made. Without it a `render` prop is
   * an error.
   */
  renderPage?: PageContent;
}

/** See {@link BuildOptions.renderPage}. */
export type PageContent = (inst: Instance, page: PageInfo) => Node[];

/**
 * Render options a `<Document>` sets that are not part of the document tree, for the caller to
 * pass to the engine.
 */
export type { EncryptionOptions, OutputOptions, PdfALevel, PdfUaPart } from './output.ts';

export interface BuildResult {
  document: Document;
  /** Render options the `<Document>` sets (`pdfA`); not part of `document`. */
  output: OutputOptions;
  /** Image bytes referenced by generated `src` ids; pass them as the render option `images`. */
  images: Record<string, Uint8Array>;
  /** Font ids used, in registration order. */
  fonts: string[];
  /** Non-fatal problems (font fallbacks). */
  warnings: string[];
  /** Output object → the instance that produced it (only with `track`). */
  origin: Map<object, Instance> | undefined;
  /** True when a `render` prop was used: the tree depends on the page count. */
  dynamic: boolean;
  /** Remote images to fetch: image id → URL (allowed by `remoteImages`). */
  remote: Record<string, string>;
  /** Other images to load: image id → a file, a request, or a function or promise `src`. */
  pending: Record<string, PendingImage>;
}

/** A run's OpenType features: `fontVariantNumeric`'s, then `fontFeatureSettings`, which win. */
function fontFeatures(ctx: TextCtx): Record<string, number> | undefined {
  const { fontVariantNumeric: numeric, fontFeatureSettings: settings } = ctx;
  if (!numeric && !settings) return undefined;
  const out = { ...numeric, ...settings };
  return Object.keys(out).length > 0 ? out : undefined;
}

function sameFeatures(a: TextRun['fontFeatures'], b: TextRun['fontFeatures']): boolean {
  if (a === b) return true;
  if (!a || !b) return false;
  const keys = Object.keys(a);
  return keys.length === Object.keys(b).length && keys.every((k) => a[k] === b[k]);
}

function sameColor(a: SchemaColor | undefined, b: SchemaColor | undefined): boolean {
  if (a === b) return true;
  if (!a || !b || typeof a === 'string' || typeof b === 'string') return false;
  return a[0] === b[0] && a[1] === b[1] && a[2] === b[2] && a[3] === b[3];
}

/** The style of an element without classes: one object, which `withStyleProp` knows. */
const NO_STYLE: FlatStyle = Object.freeze({});

/** The elements whose children `space-*` and `divide-*` style: those that lay them out as boxes. */
const TAKES_BETWEEN: ReadonlySet<string> = new Set([
  HOST.Page,
  HOST.View,
  HOST.ImageBackground,
  HOST.Link,
  HOST.FieldSet,
  HOST.Header,
  HOST.Footer,
  HOST.Cell,
]);

/** A page's margin as the builder writes it: one value per side. */
type PageMargin = Partial<Record<'top' | 'right' | 'bottom' | 'left', number>>;

/** The size of a footnote, to the text of its page. */
const FOOTNOTE_SIZE = 0.8;
/** The size of a footnote's mark, to the text around it. */
const MARK_SIZE = 0.7;
/** How thick the line above footnotes is by default, in points. */
const FOOTNOTE_RULE = 0.5;

/** The text styles of a footnote's mark in text in `ctx`. */
const markOf = (ctx: TextCtx): TextCtx => ({
  ...ctx,
  fontSize: round(ctx.fontSize * MARK_SIZE),
  verticalAlign: 'super',
});

/** An emoji sequence (Unicode's RGI emoji); the `v` flag is built at run time for the ES2023 target. */
const EMOJI = new RegExp('\\p{RGI_Emoji}', 'gv');

/** The face a declared font is, as the text of a drawing names it. */
const faceOf = (d: FontDecl): DrawingFont => ({
  family: [d.family],
  weight: d.weight ?? 400,
  style: d.style ?? 'normal',
  stretch: d.stretch ?? 100,
});

class Builder {
  readonly imageTable: ImageTable;
  /** The document's `emojiImages`: emoji sequence (without U+FE0F) → image id. */
  readonly emoji: Record<string, string> = {};
  private readonly used = new Set<string>();
  readonly warnings: string[] = [];
  private readonly warned = new Set<string>();
  private warnedHyphenate = false;
  readonly origin: Map<object, Instance> | undefined;
  dynamic = false;
  private docLang: string | undefined;
  /** `debug` on the `<Document>`: every page outlines its elements. */
  private debugAll = false;
  private readonly hyphenator = new Hyphenator();
  /** The size of the page being built: what `vw` and `vh` are relative to. */
  private pageBox = { width: 0, height: 0 };
  /** Elements placed directly in a `<Page>`: the only ones that can be `fixed`. */
  private readonly onPage = new WeakSet<Instance>();
  /** The band being built (`'Header'` or `'Footer'`), if any. */
  private band: string | undefined;
  /** The fixed element being built (`'View'`, `'Text'`, …), if any. */
  private fixedEl: string | undefined;
  /** Whether the content of a `render` prop is being built, which each page has its own. */
  private inRender = false;
  /** Whether a footnote is being built. */
  private inFootnote = false;
  /** How many footnotes have a number so far. */
  private footnotes = 0;
  /** The text styles of the page being built, which its footnotes start from. */
  private pageText: TextCtx | undefined;
  /** How many table cells the element being built is in. */
  private inCell = 0;
  /** The names of the `<FieldSet>`s being built, each followed by `.`: `address.`. */
  private fieldPrefix = '';
  /** The bookmarks' titles, each with its element, and whether a `<BookmarkTitle>` shows them. */
  private bookmarks: Array<[string, Instance]> = [];
  private showsTitles = false;
  /** The style of each element's `className`, to tell which keys came from it. */
  private readonly classStyles = new WeakMap<Instance, FlatStyle>();
  /** What the parent's `space-*` and `divide-*` classes put under the element's own style. */
  private readonly under = new WeakMap<Instance, FlatStyle>();

  private readonly opts: BuildOptions;
  constructor(opts: BuildOptions) {
    this.opts = opts;
    this.origin = opts.track ? new Map() : undefined;
    this.imageTable = new ImageTable(opts.images);
  }

  private fail(
    inst: Instance | undefined,
    message: string,
    init: ConstructorParameters<typeof TemplateError>[1] = {},
  ): never {
    throw new TemplateError(message, { componentStack: componentStack(inst), path: inst?.path, ...init });
  }

  private mark<T extends object>(out: T, inst: Instance): T {
    this.origin?.set(out, inst);
    return out;
  }

  /** The element's own style: its classes, then its `style` prop. `parent` is the inherited context. */
  private styleOf(inst: Instance, parent: TextCtx): FlatStyle {
    const className = inst.props.className as string | undefined;
    const style = inst.props.style as StyleInput | undefined;
    const invalidStyle = (e: unknown): never =>
      this.fail(inst, `Invalid style prop on <${HOST_NAME[inst.type]}>: ${(e as Error).message}`, {
        kind: 'props',
        cause: e,
      });
    let s: FlatStyle = NO_STYLE;
    if (className?.trim()) {
      let fontSize: number | undefined;
      try {
        fontSize = style && styleFontSize(style, parent.fontSize, this.pageBox);
      } catch (e) {
        invalidStyle(e);
      }
      s = this.classesOf(inst, className, parent.fontSize, fontSize);
      this.classStyles.set(inst, s);
    }
    if (style) {
      try {
        s = withStyleProp(s, style, parent.fontSize, this.pageBox);
      } catch (e) {
        invalidStyle(e);
      }
    }
    if ((s.position as string | undefined) === 'fixed') {
      this.fail(
        inst,
        `<${HOST_NAME[inst.type]}>: position: 'fixed' is not supported; to repeat an element on every page, give it the fixed prop and position: 'absolute'.`,
        { kind: 'props' },
      );
    }
    if (inst.type !== HOST.Svg) {
      for (const key of SVG_ONLY) {
        if (s[key] !== undefined) {
          const { init, from } = this.source(inst, s, key);
          this.fail(
            inst,
            `${key} (from ${from}) applies to an <Svg> and the elements inside it, not <${HOST_NAME[inst.type]}>.`,
            init,
          );
        }
      }
    }
    if (inst.type !== HOST.Image && inst.type !== HOST.ImageBackground) {
      for (const key of ['objectFit', 'objectPosition'] as const) {
        if (s[key] !== undefined) {
          this.fail(inst, `${key} applies to <Image> and <ImageBackground>, not <${HOST_NAME[inst.type]}>.`, {
            kind: 'props',
          });
        }
      }
    }
    if (s.between) {
      if (!TAKES_BETWEEN.has(inst.type)) {
        const { init, from } = this.source(inst, s, 'between');
        this.fail(
          inst,
          `space-* and divide-* style the elements in a <View>, not those in <${HOST_NAME[inst.type]}> (from ${from}).`,
          init,
        );
      }
      this.space(inst, s.between);
    }
    const under = this.under.get(inst);
    return under ? layered(under, s) : s;
  }

  /** Puts `style` under the style of every element in `parent` but the last. */
  private space(parent: Instance, style: FlatStyle): void {
    let last: Instance | undefined;
    for (const child of parent.children) {
      if (child.kind !== 'element' || child.type === HOST.Header || child.type === HOST.Footer) continue;
      if (last) this.under.set(last, style);
      last = child;
    }
  }

  /** The style of the classes `className` of `inst`, `em` being `fontSize` (else `parentFontSize`). */
  private classesOf(inst: Instance, className: string, parentFontSize: number, fontSize?: number): FlatStyle {
    let classes: FlatStyle | string;
    try {
      classes = classStyle(className, { parentFontSize, fontSize, page: this.pageBox });
    } catch (e) {
      if (isUnsupportedClass(e)) {
        this.fail(inst, `${e.message}. In className="${className}" on <${HOST_NAME[inst.type]}>.`, {
          kind: 'tailwind',
          className,
          cause: e,
        });
      }
      throw e;
    }
    if (typeof classes === 'string') {
      this.fail(inst, `className="${className}" on <${HOST_NAME[inst.type]}> needs Tailwind: ${classes}.`, {
        kind: 'tailwind',
        className,
      });
    }
    return classes;
  }

  /**
   * The engine hyphenates by language: `hyphenate` with no `lang` on the text or the document does
   * nothing, so say so, once (the engine warns for each text).
   */
  private checkHyphenateLang(ctx: TextCtx, inst: Instance): void {
    if (this.warnedHyphenate || !usesPatterns(ctx) || ctx.lang !== undefined) return;
    this.warnedHyphenate = true;
    const parent = componentNames(inst)[1];
    const where = ` (${HOST_NAME[inst.type]}${parent === undefined ? '' : ` in ${parent}`})`;
    this.warnings.push(
      `\`hyphenate\` is on but the text has no language, so its words are not hyphenated: set \`lang\` on the text or on the Document${where}.`,
    );
  }

  private font(ctx: TextCtx, inst: Instance | undefined): string {
    if (ctx.fontId !== undefined) return ctx.fontId;
    if (this.opts.fonts.ids().length === 0) {
      this.fail(
        inst,
        'No fonts are registered: add one with fonts.register({ id, family }, bytes), or pass a FontRegistry that has one as the `fonts` option.',
        { kind: 'props' },
      );
    }
    const r = this.opts.fonts.resolve(
      ctx.fontFamily,
      ctx.fontWeight,
      ctx.fontStyle,
      ctx.fontVariationSettings,
      ctx.fontStretch,
    );
    ctx.fontId = r.id;
    if (!r.exact && r.wanted && !this.warned.has(r.wanted)) {
      this.warned.add(r.wanted);
      const parent = inst ? componentNames(inst)[1] : undefined;
      const where = inst ? ` (${HOST_NAME[inst.type]}${parent === undefined ? '' : ` in ${parent}`})` : '';
      this.warnings.push(`Font "${r.wanted}" is not registered; using ${r.id}${where}.`);
    }
    this.used.add(r.id);
    return r.id;
  }

  /**
   * Where the value of `key` in an element's own style `s` came from: its `className` (with the
   * error fields that go with a class), or its `style` prop. `from` names it in a message.
   */
  private source(
    inst: Instance,
    s: FlatStyle,
    key: string,
  ): { fromClass: boolean; init: TemplateErrorInit; from: string } {
    const v = this.classStyles.get(inst)?.[key as keyof FlatStyle];
    if (v === undefined || v !== s[key as keyof FlatStyle])
      return { fromClass: false, init: { kind: 'props' }, from: 'its style' };
    const className = inst.props.className as string;
    return { fromClass: true, init: { kind: 'tailwind', className }, from: `className="${className}"` };
  }

  private onlyKeys(inst: Instance, s: FlatStyle, allowed: ReadonlySet<string>, hint: string): void {
    for (const k of boxKeys(s)) {
      if (!allowed.has(k)) {
        const { init, from } = this.source(inst, s, k);
        this.fail(inst, `<${HOST_NAME[inst.type]}> does not support "${k}" (from ${from}). ${hint}`, init);
      }
    }
  }

  /**
   * Fails on a prop of an element in the flow (`pages`, `href`, `break`, …) set on a `Page`, a
   * `Header` or `Footer`, a `Row` or a `Cell`, which would ignore it.
   */
  private noFlowProps(inst: Instance): void {
    const prop = flowOnlyProp(inst);
    if (prop === undefined) return;
    const name = HOST_NAME[inst.type];
    const band = inst.type === HOST.Header || inst.type === HOST.Footer;
    let why = 'put it on an element inside it.';
    if (inst.type === HOST.Page && prop === 'wrap') {
      why =
        'the content of a page flows onto as many pages as it needs. To keep an element on one page, give it wrap={false} or break="avoid".';
    } else if (band && (prop === 'break' || prop === 'wrap' || prop === 'minPresenceAhead')) {
      why = `a <${name}> is painted whole on every page. Remove it.`;
    } else if (
      inst.type === HOST.Row &&
      (prop === 'wrap' || prop === 'break' || prop === 'minPresenceAhead')
    ) {
      why = 'a row that does not fit moves to the next page whole. Remove it, or put breaks on the <Table>.';
    }
    const shown = prop === 'wrap' ? 'wrap={false}' : prop;
    this.fail(inst, `<${name}> does not take \`${shown}\`: ${why}`, { kind: 'props' });
  }

  /** Fails on a break in the style `s` of an element that takes no `break` prop. */
  private noBreaks(inst: Instance, s: FlatStyle): void {
    const key = (['breakBefore', 'breakAfter', 'breakInside'] as const).find((k) => s[k] !== undefined);
    if (key === undefined) return;
    const { init, from } = this.source(inst, s, key);
    this.fail(
      inst,
      `<${HOST_NAME[inst.type]}> does not take ${key} (from ${from}): put it on an element inside it.`,
      init,
    );
  }

  /**
   * The elements that stand for a text take one prop at most: the `<Text>` around them has the
   * style. A `data-*` attribute is let through, as on every element: build tools (Sentry's, say)
   * write them on each element of a file.
   */
  private onlyProp(inst: Instance, prop?: string): void {
    const key = Object.keys(inst.props).find(
      (k) => k !== prop && k !== 'children' && !k.startsWith('data-') && inst.props[k] !== undefined,
    );
    if (key === undefined) return;
    this.fail(
      inst,
      `<${HOST_NAME[inst.type]}> takes ${prop ? `only \`${prop}\`` : 'no props'}, so \`${key}\` has no effect. Style the <Text> around it.`,
      { kind: 'props' },
    );
  }

  /**
   * `verticalAlign` places the content of a `<Cell>` (`top`, `middle`, `bottom`) or a run on its line
   * (`super`, `sub`, `baseline`): on a box, or on a `<Text>` with a cell's value, it would do nothing.
   */
  private noCellAlign(inst: Instance, s: FlatStyle): void {
    const v = s.verticalAlign;
    if (v === undefined || (inst.type === HOST.Text && runAlignOf(s) !== undefined)) return;
    const { init, from } = this.source(inst, s, 'verticalAlign');
    const name = HOST_NAME[inst.type];
    this.fail(
      inst,
      inst.type === HOST.Text
        ? `verticalAlign "${v}" (from ${from}) applies to a <Cell>, not <Text>: a <Text> takes 'super', 'sub' or 'baseline'.`
        : `verticalAlign "${v}" (from ${from}) applies to a <Cell> or to a run in a <Text>, not <${name}>.`,
      init,
    );
  }

  private noTextOnly(inst: Instance, s: FlatStyle): void {
    const [k, ...more] = textOnlyKeys(s);
    if (k === undefined) return;
    const { fromClass, init } = this.source(inst, s, k);
    const name = HOST_NAME[inst.type];
    this.fail(
      inst,
      fromClass
        ? `truncate and line-clamp-* apply to <Text>, not <${name}> (className="${init.className}").`
        : `${[k, ...more].join(' and ')} ${more.length > 0 ? 'apply' : 'applies'} to <Text>, not <${name}> (from its style).`,
      init,
    );
  }

  /** What the `<Document>` sets besides the tree; filled by `build`. */
  readonly output: OutputOptions = outputOptions();

  build(container: Container): Document {
    const [root, ...extra] = container.children.filter((c) => !(c.kind === 'text' && c.text.trim() === ''));
    if (!isEl(root, HOST.Document) || extra.length > 0) {
      throw new TemplateError('A template must render exactly one <Document> at the top.');
    }
    const p = root.props;
    for (const [key, why] of [
      ['pdfVersion', 'the engine writes the PDF version the document needs'],
      ['onRender', 'the render functions resolve when the PDF is ready'],
    ] as const) {
      if (p[key] !== undefined)
        this.fail(root, `<Document ${key}> is not supported: ${why}.`, { kind: 'props' });
    }
    for (const key of ['className', 'style', 'id'] as const) {
      if (p[key] !== undefined) {
        this.fail(
          root,
          `<Document> does not take \`${key}\`: it is not an element with a box. Put it on a <Page> or an element inside one.`,
          { kind: 'props' },
        );
      }
    }
    const meta: Meta = {};
    for (const k of [
      'title',
      'author',
      'subject',
      'keywords',
      'creator',
      'producer',
      'lang',
      'creationDate',
    ] as const) {
      const v = p[k];
      if (typeof v === 'string') meta[k] = v;
    }
    const fail: Fail = (message, init) => this.fail(root, message, { kind: 'props', ...init });
    const pdfA = documentPdfA(p.pdfA, fail);
    if (pdfA !== undefined) this.output.pdfA = pdfA;
    if (p.tagged === true) this.output.tagged = true;
    const pdfUA = documentPdfUa(p.pdfUA, fail);
    if (pdfUA !== undefined) this.output.pdfUA = pdfUA;
    if (p.flattenAlpha === true) this.output.flattenAlpha = true;
    const encryption = documentEncryption(p, fail);
    if (encryption) this.output.encryption = encryption;
    if (typeof p.pageMode === 'string') meta.pageMode = p.pageMode as Meta['pageMode'];
    if (typeof p.pageLayout === 'string') meta.pageLayout = p.pageLayout as Meta['pageLayout'];
    if (p.xmpExtensions !== undefined) meta.xmpExtensions = p.xmpExtensions as Meta['xmpExtensions'];
    const attachments = this.attachments(root);
    this.docLang = meta.lang;
    this.debugAll = p.debug === true;
    const ctx: TextCtx = {
      fontFamily: defaultFamily(),
      fontWeight: 400,
      fontStyle: 'normal',
      fontSize: 12,
      color: [0, 0, 0, 1],
      lang: meta.lang,
      hyphenation: this.opts.fonts.hyphenationCallback,
      link: undefined,
    };
    const pages = root.children
      .filter((c): c is Instance => c.kind === 'element')
      .map((pg) => (pg.type === HOST.PdfPages ? this.pdfPages(pg, ctx) : this.page(pg, ctx)));
    if (pages.length === 0) this.fail(root, '<Document> needs at least one <Page>.');
    if (this.showsTitles) for (const [title, owner] of this.bookmarks) this.emojiOf(title, owner);

    const fallback = (p.fallbackFonts as string[] | undefined) ?? ['NotoSans-Regular'];
    const fallbackFonts = fallback.filter((id) => this.opts.fonts.has(id));
    for (const id of fallbackFonts) this.used.add(id);
    const fontIds = this.fontIds();
    const doc: Document = {
      version: 2,
      ...(Object.keys(meta).length > 0 ? { meta } : {}),
      fonts: fontIds.map((id) => this.opts.fonts.decl(id)),
      ...(fallbackFonts.length > 0 ? { fallbackFonts } : {}),
      ...(Object.keys(this.emoji).length > 0 ? { emojiImages: this.emoji } : {}),
      ...(attachments.length > 0 ? { attachments } : {}),
      pages: pages as [PageSpec, ...PageSpec[]],
    };
    return this.mark(doc, root);
  }

  /** The fonts the tree uses, in the order they were registered, each face before its instances. */
  fontIds(): string[] {
    const fonts = this.opts.fonts;
    return fonts
      .ids()
      .flatMap((id) => [id, ...fonts.instancesOf(id).sort()])
      .filter((id) => this.used.has(id))
      .flatMap((id) => [id, ...fonts.partsOf(id)]);
  }

  private page(inst: Instance, parent: TextCtx): PageSpec {
    let size = this.pageSize(inst, (inst.props.size as PageSize | undefined) ?? 'A4');
    const orientation = inst.props.orientation as 'portrait' | 'landscape' | undefined;
    if (
      (orientation === 'landscape' && size.height > size.width) ||
      (orientation === 'portrait' && size.width > size.height)
    ) {
      size = { width: size.height, height: size.width };
    }
    this.pageBox = size;
    if (inst.props.id !== undefined) {
      this.fail(inst, '<Page> does not take `id`: put it on an element inside it.', { kind: 'props' });
    }
    this.noFlowProps(inst);
    const own = this.styleOf(inst, parent);
    this.noTextOnly(inst, own);
    this.onlyKeys(
      inst,
      own,
      new Set(['backgroundColor', 'paddingTop', 'paddingRight', 'paddingBottom', 'paddingLeft']),
      'A Page takes text styles, a background and padding (its margin).',
    );
    const ctx = inherit(parent, own);
    this.pageText = ctx;
    const units = this.units(own, parent);
    const spec: PageSpec = { size };
    const rule = this.footnoteRule(inst, ctx, units);
    if (rule) spec.footnoteRule = rule;
    const m = inst.props.margin as PageProps['margin'];
    let margin: PageMargin | undefined;
    if (m !== undefined && m !== null) {
      margin = {};
      const sides = sidesOf(m);
      for (const k of ['top', 'right', 'bottom', 'left'] as const) {
        const v = sides[k];
        if (v !== undefined) margin[k] = this.length(inst, 'margin', v, units);
      }
    }
    const pad = {
      top: own.paddingTop,
      right: own.paddingRight,
      bottom: own.paddingBottom,
      left: own.paddingLeft,
    };
    for (const k of ['top', 'right', 'bottom', 'left'] as const) {
      const v = pad[k];
      if (v === undefined || margin?.[k] !== undefined) continue;
      const pt = typeof v === 'number' ? v : round((Number.parseFloat(v) * size.width) / 100);
      margin = { ...margin, [k]: pt };
    }
    if (margin) spec.margin = margin;
    if (own.backgroundColor !== undefined) {
      spec.backgroundColor = onWhite(resolveColor(own.backgroundColor, ctx.color));
    }
    if (this.debugAll || inst.props.debug === true) spec.debug = true;
    const flow = this.bands(inst, spec, ctx, margin);
    for (const child of flow) if (child.kind === 'element') this.onPage.add(child);
    const children = this.children(flow, ctx, inst);
    if (children.length > 0) spec.children = children;
    return this.mark(spec, inst);
  }

  /** Puts the header and the footer among the children of `inst` in `spec`; returns the others. */
  private bands(inst: Instance, spec: PageSpec, ctx: TextCtx, margin?: PageMargin): Node[] {
    const flow: Node[] = [];
    for (const child of inst.children) {
      if (!isEl(child, HOST.Header) && !isEl(child, HOST.Footer)) {
        flow.push(child);
        continue;
      }
      const key = child.type === HOST.Header ? 'header' : 'footer';
      if (spec[key]) {
        this.fail(child, `A <${HOST_NAME[inst.type]}> can have only one <${HOST_NAME[child.type]}>.`);
      }
      this.band = HOST_NAME[child.type];
      try {
        const reserve = child.props.reserve === true;
        if (reserve && spec.pdf) {
          this.fail(
            child,
            `<${HOST_NAME[child.type]} reserve>: the pages of a PDF have no content to make room in.`,
            {
              kind: 'props',
            },
          );
        }
        if (reserve) spec[`${key}Reserve`] = true;
        const own = this.styleOf(child, ctx);
        const placed = reserve
          ? reservedPlace(margin, key, own)
          : { ...bandDefaults(margin, key, own), ...own };
        spec[key] = this.box(child, ctx, child.children, placed);
      } finally {
        this.band = undefined;
      }
    }
    return flow;
  }

  /** `<PdfPages>`: the pages of a PDF file, with a header and a footer over them. */
  private pdfPages(inst: Instance, ctx: TextCtx): PageSpec {
    const p = inst.props;
    const fail: Fail = (msg, init) => this.fail(inst, msg, { kind: 'props', ...init });
    for (const key of ['className', 'style', 'id', 'size', 'margin'] as const) {
      if (p[key] !== undefined) {
        fail(`<PdfPages> does not take \`${key}\`: its pages are as the file has them.`);
      }
    }
    const src = this.imageTable.resolve(p.src, fail, 'PdfPages');
    const pdf: PdfPages = 'data' in src ? { data: src.data } : { src: src.src };
    if (p.from !== undefined) pdf.from = p.from as number;
    if (p.to !== undefined) pdf.to = p.to as number;
    this.alt(pdf, inst);
    const spec: PageSpec = { pdf };
    if (this.debugAll || p.debug === true) spec.debug = true;
    this.pageText = ctx;
    this.bands(inst, spec, ctx);
    return this.mark(spec, inst);
  }

  /** A `<Page footnoteRule>`: `false` draws none, and what it leaves out is as by default. */
  private footnoteRule(inst: Instance, ctx: TextCtx, units: Units): PageSpec['footnoteRule'] {
    const v = inst.props.footnoteRule as PageProps['footnoteRule'] | null;
    if (v === undefined || v === null) return undefined;
    if (v === false) return { width: 0 };
    const fail = (why: string): never => this.fail(inst, `<Page footnoteRule>: ${why}`, { kind: 'props' });
    if (typeof v !== 'object') return fail('use { width, color }, or false for no line.');
    const out: NonNullable<PageSpec['footnoteRule']> = {
      width: v.width === undefined ? FOOTNOTE_RULE : this.length(inst, 'footnoteRule', v.width, units),
    };
    try {
      if (v.color !== undefined) {
        out.color = resolveColor(typeof v.color === 'string' ? parseColor(v.color) : v.color, ctx.color);
      }
    } catch (e) {
      return fail(`${(e as Error).message}.`);
    }
    return out;
  }

  /**
   * A page `size` in points: a preset (`'A4'`, `'letter-landscape'`), `[width, height]`,
   * `[width]` or a bare length (both square), or `{ width, height }`.
   */
  private pageSize(inst: Instance, size: PageSize): { width: number; height: number } {
    if (Array.isArray(size)) {
      const [w, h, ...extra] = size as AbsoluteLength[];
      if (w === undefined || extra.length > 0) {
        this.fail(inst, `<Page size>: use [width, height] or [width], not ${size.length} values.`, {
          kind: 'props',
        });
      }
      const width = this.length(inst, 'size', w);
      return { width, height: h === undefined ? width : this.length(inst, 'size', h) };
    }
    if (typeof size === 'number') {
      const side = this.length(inst, 'size', size);
      return { width: side, height: side };
    }
    if (typeof size === 'string') {
      const preset = presetSize(size);
      if (preset) return preset;
      let side: unknown;
      try {
        side = toPt('size', size);
      } catch {}
      if (typeof side === 'number') return { width: side, height: side };
      this.fail(
        inst,
        `Unknown page size "${size}". Use a preset (${PRESET_NAMES}), optionally with "-landscape", a length, [width, height] or { width, height }.`,
        { kind: 'props' },
      );
    }
    for (const side of ['width', 'height'] as const) {
      if (size?.[side] == null) {
        this.fail(
          inst,
          `<Page size>: { width, height } needs both, and ${side} is missing. A square page takes one length: size={200}.`,
          { kind: 'props' },
        );
      }
    }
    return { width: this.length(inst, 'size', size.width), height: this.length(inst, 'size', size.height) };
  }

  /** Block children; runs of bare strings become one anonymous text node. */
  private children(nodes: Node[], ctx: TextCtx, parent: Instance): SchemaNode[] {
    const out: SchemaNode[] = [];
    let pending: Node[] | undefined;
    const flush = () => {
      if (!pending) return;
      if (pending.some((n) => n.kind !== 'text' || n.text.trim() !== '')) {
        const node: TextNode = { type: 'text', runs: [] };
        this.runs(pending, ctx, node.runs, parent);
        const style = textNodeStyle(undefined, {}, ctx, this.docLang);
        if (style) node.style = style;
        out.push(this.mark(node, parent));
      }
      pending = undefined;
    };
    for (const n of nodes) {
      if (n.kind === 'text') {
        pending ??= [];
        pending.push(n);
        continue;
      }
      flush();
      out.push(this.blockNode(n, ctx));
    }
    flush();
    return out;
  }

  /** What `em`, `vw` and `vh` in an element's length props are relative to. */
  private units(own: FlatStyle, parent: TextCtx): Units {
    return { em: own.fontSize ?? parent.fontSize, page: this.pageBox };
  }

  /** Points from the length prop `prop` (`12`, `'20mm'`); `em`, `vw` and `vh` need `units`. */
  private length(inst: Instance, prop: string, v: Length, units?: Units): number {
    try {
      return toPt(prop, v, units);
    } catch (e) {
      return this.fail(inst, `<${HOST_NAME[inst.type]}>: ${(e as Error).message}.`, { kind: 'props' });
    }
  }

  /** An element's `role` prop, onto `node`: what it is in tagged output. */
  private role(node: { role?: BoxNode['role'] }, inst: Instance): void {
    if (typeof inst.props.role === 'string') node.role = inst.props.role as BoxNode['role'];
  }

  /**
   * The props of an element in the flow. A per-page wrapper (`stackVariants`) takes the ones in
   * `FlowKey` from its variants, so a prop written here belongs there or with `style` and `debug`.
   */
  private flowProps(
    node: Partial<Pick<BoxNode, FlowKey>> & { style?: Style; debug?: boolean },
    inst: Instance,
    own: FlatStyle,
  ): void {
    const p = inst.props;
    commonProps(node, inst);
    if (p.pages !== undefined) node.pages = p.pages as PageFilter;
    const br = p.break === true ? 'page-before' : p.break === false ? undefined : p.break;
    let b = toBreak(br as BreakProp | undefined);
    const styled = styleBreaks(own);
    if (styled) b = { ...styled, ...b };
    if (p.wrap === false) b = { ...b, inside: 'avoid' };
    if (typeof p.minPresenceAhead === 'number') b = { ...b, minPresenceAhead: p.minPresenceAhead };
    const name = HOST_NAME[inst.type];
    const within = this.repeatedContainer();
    if (isFixed(inst)) {
      this.checkFixed(inst, node.style);
      if (paginates(b)) {
        this.fail(
          inst,
          `<${name} fixed>: break, wrap={false} and minPresenceAhead do nothing on a fixed element, which is painted whole on every page. Remove them.`,
          { kind: 'props' },
        );
      }
      b = { ...b, fixed: true };
    } else if (paginates(b) && within) {
      this.fail(
        inst,
        `<${name}>: break, wrap={false} and minPresenceAhead do nothing inside ${within}. Remove them.`,
        { kind: 'props' },
      );
    }
    if (b) node.break = b;
    const href = inst.type === HOST.Link ? this.target(inst) : p.href;
    if (typeof href === 'string') node.link = href;
    const slop = inst.type === HOST.Link ? this.slop(inst) : undefined;
    if (slop) node.linkSlop = slop;
    const bm = toBookmark(p.bookmark as BookmarkProp | undefined);
    if (bm) {
      node.bookmark = bm;
      this.bookmarks.push([bm.title, inst]);
    }
  }

  /**
   * The band or fixed element being built, for messages: "a <Header>, which is painted whole on
   * every page".
   */
  private repeatedContainer(): string | undefined {
    const within = this.band ? `a <${this.band}>` : this.fixedEl ? `a fixed <${this.fixedEl}>` : undefined;
    return within && `${within}, which is painted whole on every page`;
  }

  /**
   * `fixed` repeats an element on every page of its `<Page>`: it must be placed directly in the
   * page and positioned absolutely, against the page content box, so it is in the same place on
   * every page and takes no space. Content that needs room on every page belongs in `<Header>` or
   * `<Footer>`.
   */
  private checkFixed(inst: Instance, style: Style | undefined): void {
    const name = HOST_NAME[inst.type];
    const fail = (why: string) => this.fail(inst, `<${name} fixed>: ${why}`, { kind: 'props' });
    if (this.band) {
      fail(`a <${this.band}> is already on every page, so nothing inside it can be fixed. Remove \`fixed\`.`);
    }
    if (this.inCell > 0) {
      fail('an element in a <Table> cannot be fixed. Put it directly in the <Page>.');
    }
    if (!this.onPage.has(inst)) {
      fail(
        'only an element placed directly in a <Page> can be fixed, not one inside another element. Move it out, next to the page content.',
      );
    }
    if (inst.type === HOST.Field) fail('a form field cannot be fixed.');
    if (style?.position !== 'absolute') {
      fail(
        "a fixed element needs position: 'absolute' (or the class absolute); it is placed against the page content box on every page and takes no space. For content that needs room on every page, use <Header> or <Footer>.",
      );
    }
  }

  /** A `<Link>`'s target, `href`. */
  private target(inst: Instance): string {
    const href = inst.props.href;
    if (typeof href !== 'string' || href === '') {
      const was = inst.props.src === undefined ? '' : ' (src was its other name before 2.0)';
      this.fail(inst, `<Link> needs an href: https://…, mailto:… or #id${was}.`, { kind: 'props' });
    }
    return href;
  }

  /** A `<Link>`'s `hitSlop` as the four sides of `linkSlop`; nothing when every side is 0. */
  private slop(inst: Instance): EdgesNumber | undefined {
    const v = inst.props.hitSlop as unknown;
    if (v === undefined || v === null) return undefined;
    const sides = ['top', 'right', 'bottom', 'left'] as const;
    const length = (n: unknown): n is number => typeof n === 'number' && Number.isFinite(n) && n >= 0;
    const given: Record<string, unknown> =
      typeof v === 'number'
        ? { top: v, right: v, bottom: v, left: v }
        : typeof v === 'object'
          ? { ...v }
          : { bad: v };
    const out: EdgesNumber = {};
    for (const [k, n] of Object.entries(given)) {
      if (n === undefined) continue;
      if (!sides.includes(k as (typeof sides)[number]) || !length(n)) {
        this.fail(inst, '<Link hitSlop>: a number of points, at least 0, or { top, right, bottom, left }.', {
          kind: 'props',
        });
      }
      if (n > 0) out[k as (typeof sides)[number]] = n;
    }
    return Object.keys(out).length > 0 ? out : undefined;
  }

  /** The id a `<PageRef>` names: its `to`, the `#id` a link to the same element has. */
  private pageOf(inst: Instance): string {
    this.onlyProp(inst, 'to');
    const to = inst.props.to;
    if (typeof to !== 'string' || !to.startsWith('#') || to.length < 2) {
      this.fail(
        inst,
        '<PageRef> needs a `to`: the id of an element, written like a link to it (to="#totals").',
        {
          kind: 'props',
        },
      );
    }
    return to.slice(1);
  }

  /** What a `<Leader>` repeats: its `pattern`, or a dot and a space. */
  private leaderPattern(inst: Instance): string {
    this.onlyProp(inst, 'pattern');
    const pattern = inst.props.pattern ?? '. ';
    if (
      typeof pattern !== 'string' ||
      [...pattern].length < 1 ||
      [...pattern].length > 8 ||
      /\p{Cc}/u.test(pattern)
    ) {
      this.fail(inst, '<Leader> takes a `pattern` of 1 to 8 characters, such as ". " or "_".', {
        kind: 'props',
      });
    }
    return pattern;
  }

  /** The level of the bookmarks whose title a `<BookmarkTitle>` shows: its `level`, or 1. */
  private bookmarkLevel(inst: Instance): number {
    this.onlyProp(inst, 'level');
    const level = inst.props.level ?? 1;
    if (typeof level !== 'number' || !Number.isInteger(level) || level < 1 || level > 32) {
      this.fail(inst, '<BookmarkTitle> takes a `level` from 1 to 32: the level of the bookmarks it shows.', {
        kind: 'props',
      });
    }
    return level;
  }

  /** A block element's node, remembering the outermost fixed element while its content is built. */
  private blockNode(inst: Instance, ctx: TextCtx): SchemaNode {
    if (this.fixedEl === undefined && isFixed(inst)) {
      this.fixedEl = HOST_NAME[inst.type];
      try {
        return this.nodeForType(inst, ctx);
      } finally {
        this.fixedEl = undefined;
      }
    }
    return this.nodeForType(inst, ctx);
  }

  /** The node of a block element, built by the method for its type. */
  private nodeForType(inst: Instance, ctx: TextCtx): SchemaNode {
    if (inst.props.render !== undefined) {
      const takesRender = inst.type === HOST.View || inst.type === HOST.Text || inst.type === HOST.FieldSet;
      const name = HOST_NAME[inst.type];
      if (!takesRender) {
        this.fail(
          inst,
          `<${name}> does not take \`render\`: it works on <View> and <Text>. Put the <${name}> in a <View render={…}>.`,
          { kind: 'props' },
        );
      }
      if (typeof inst.props.render !== 'function') {
        this.fail(inst, `<${name} render> must be a function: render={({ pageNumber, totalPages }) => …}.`, {
          kind: 'props',
        });
      }
      if (inst.type === HOST.FieldSet) return this.fieldSet(inst, () => this.perPage(inst, ctx));
      return this.perPage(inst, ctx);
    }
    switch (inst.type) {
      case HOST.View:
      case HOST.ImageBackground:
      case HOST.Link:
        return this.box(inst, ctx);
      case HOST.FieldSet:
        return this.fieldSet(inst, () => this.box(inst, ctx));
      case HOST.Note:
        return this.note(inst, ctx);
      case HOST.Attachment:
        return this.attachment(inst, ctx);
      case HOST.Text:
        return this.text(inst, ctx);
      case HOST.Field:
        return this.field(inst, ctx);
      case HOST.Svg:
      case HOST.Canvas:
        return this.drawing(inst, ctx);
      case HOST.QRCode:
      case HOST.Barcode:
        return this.barcode(inst, ctx);
      case HOST.Table:
        return this.table(inst, ctx);
      case HOST.Image:
        return this.image(inst, ctx);
      case HOST.PageBreak: {
        const within = this.repeatedContainer();
        if (within) this.fail(inst, `<PageBreak> does nothing inside ${within}.`);
        const n: SchemaNode = { type: 'pageBreak' };
        if (typeof inst.props.id === 'string') n.id = inst.props.id;
        return this.mark(n, inst);
      }
      case HOST.Spacer: {
        for (const [was, is] of [
          ['h', 'height'],
          ['w', 'width'],
        ] as const) {
          if (inst.props[was] !== undefined) {
            this.fail(inst, `<Spacer ${was}> is <Spacer ${is}> since 2.0.`, { kind: 'props' });
          }
        }
        const own = this.styleOf(inst, ctx);
        this.noTextOnly(inst, own);
        const s: Style = { ...boxStyle(own, ctx.color) };
        const units = this.units(own, ctx);
        if (inst.props.height !== undefined) {
          s.height = this.length(inst, 'height', inst.props.height as Length, units);
        }
        if (inst.props.width !== undefined)
          s.width = this.length(inst, 'width', inst.props.width as Length, units);
        const n: SchemaNode = { type: 'spacer' };
        if (Object.keys(s).length > 0) n.style = s;
        this.flowProps(n, inst, own);
        return this.mark(n, inst);
      }
      default:
        throw new Error(`Internal error: the reconciler let <${inst.type}> into the flow.`);
    }
  }

  private box(
    inst: Instance,
    parent: TextCtx,
    content: Node[] = inst.children,
    own: FlatStyle = this.styleOf(inst, parent),
  ): SchemaNode {
    this.noTextOnly(inst, own);
    this.noCellAlign(inst, own);
    const ctx = inherit(parent, own);
    const node: BoxNode = { type: 'box' };
    let style = boxStyle(own, ctx.color);
    if (style && (style.columnCount ?? style.columnWidth) !== undefined && own.columnGap === undefined) {
      style = { ...style, columnGap: ctx.fontSize };
    }
    if (style) node.style = style;
    if (inst.type === HOST.ImageBackground) node.backgroundImage = this.backgroundImage(inst, own);
    if (
      inst.type === HOST.View ||
      inst.type === HOST.ImageBackground ||
      inst.type === HOST.Link ||
      inst.type === HOST.FieldSet
    ) {
      this.flowProps(node, inst, own);
      this.role(node, inst);
      if (typeof inst.props.alt === 'string') node.alt = inst.props.alt;
    } else {
      if (isFixed(inst)) {
        const name = HOST_NAME[inst.type];
        this.fail(inst, `<${name} fixed>: a <${name}> is already on every page. Remove \`fixed\`.`, {
          kind: 'props',
        });
      }
      this.noFlowProps(inst);
      this.noBreaks(inst, own);
      commonProps(node, inst);
    }
    const children = this.children(content, ctx, inst);
    if (children.length > 0) node.children = children;
    return this.mark(node, inst);
  }

  private text(inst: Instance, parent: TextCtx, content: readonly Node[] = inst.children): TextNode {
    const own = this.styleOf(inst, parent);
    this.noCellAlign(inst, own);
    const p = inst.props;
    const ctx = inherit(parent, own, {
      verticalAlign: runAlignOf(own),
      lang: p.lang as string | undefined,
      hyphenate: p.hyphenate as boolean | undefined,
      hyphenation: p.hyphenationCallback as HyphenationCallback | null | undefined,
      direction: p.dir as TextCtx['direction'],
      orphans: p.orphans as number | undefined,
      widows: p.widows as number | undefined,
      hyphenationPenalty: p.hyphenationPenalty as number | undefined,
    });
    const node: TextNode = { type: 'text', runs: [] };
    this.checkHyphenateLang(ctx, inst);
    this.runs(content, ctx, node.runs, inst);
    const style = textNodeStyle(boxStyle(own, ctx.color), own, ctx, this.docLang);
    if (style) node.style = style;
    this.flowProps(node, inst, own);
    this.role(node, inst);
    return this.mark(node, inst);
  }

  /**
   * Flattens inline content into runs, merging neighbours with the same resolved style. `para`
   * is whether the paragraph uses the engine's patterns, and its language; a run that differs
   * says so itself. Runs carry no language, so a run in another language never uses the
   * patterns: they would be the paragraph's.
   */
  private runs(
    nodes: readonly Node[],
    ctx: TextCtx,
    out: TextRun[],
    owner: Instance,
    para: { patterns: boolean; lang: string | undefined } = { patterns: usesPatterns(ctx), lang: ctx.lang },
  ): void {
    for (let i = 0; i < nodes.length; i++) {
      const n = nodes[i] as Node;
      if (n.kind === 'text') {
        let raw = n.text;
        for (let next = nodes[i + 1]; next?.kind === 'text'; next = nodes[i + 1]) {
          raw += next.text;
          i++;
        }
        if (raw === '') continue;
        const text = transformText(raw, ctx.textTransform, ctx.lang);
        const cb = ctx.whiteSpace === 'pre' || ctx.whiteSpace === 'nowrap' ? undefined : callbackOf(ctx);
        const patterns = usesPatterns(ctx) && ctx.lang === para.lang;
        const hyphenate = patterns === para.patterns ? undefined : patterns;
        const shown = cb ? this.hyphenator.apply(text, cb, (msg, init) => this.fail(owner, msg, init)) : text;
        this.push(out, shown, ctx, owner, hyphenate);
        continue;
      }
      switch (n.type) {
        case HOST.Text:
        case HOST.Link: {
          if (isFixed(n)) {
            this.fail(
              n,
              `<${HOST_NAME[n.type]} fixed>: an inline run inside a <Text> cannot be fixed. Put \`fixed\` on an element placed directly in the <Page>.`,
              { kind: 'props' },
            );
          }
          const what = n.type === HOST.Link ? 'A <Link> inside <Text>' : 'A nested <Text>';
          const prop = BLOCK_ONLY.find((k) => blockOnly(n.props, k));
          if (prop) {
            this.fail(
              n,
              `${what} is an inline run of the paragraph, so \`${prop}\` has nothing to apply to. Put it on the outer <Text>, or make this text a <Text> of its own.`,
              { kind: 'props' },
            );
          }
          const own = this.styleOf(n, ctx);
          const align = runAlignOf(own);
          const bad = [...boxKeys(own), ...textOnlyKeys(own)].filter(
            (k) => k !== 'verticalAlign' || align === undefined,
          );
          if (bad[0] !== undefined) {
            const { fromClass, init } = this.source(n, own, bad[0]);
            this.fail(
              n,
              fromClass
                ? `${what} is an inline run: only text utilities apply, not "${bad.join(', ')}" (className="${init.className}").`
                : `${what} is an inline run: only text styles apply, not "${bad.join(', ')}" (from its style).`,
              init,
            );
          }
          const href = n.type === HOST.Link ? this.target(n) : (n.props.href as string | undefined);
          const inner =
            hasInherited(own) ||
            align !== undefined ||
            href !== undefined ||
            n.props.lang !== undefined ||
            n.props.hyphenate !== undefined ||
            n.props.hyphenationCallback !== undefined
              ? inherit(ctx, own, {
                  link: href,
                  linkSlop: n.type === HOST.Link ? this.slop(n) : undefined,
                  verticalAlign: align,
                  lang: n.props.lang as string | undefined,
                  hyphenate: n.props.hyphenate as boolean | undefined,
                  hyphenation: n.props.hyphenationCallback as HyphenationCallback | null | undefined,
                })
              : ctx;
          this.checkHyphenateLang(inner, n);
          this.runs(n.children, inner, out, n, para);
          break;
        }
        case HOST.Image:
          out.push(this.inlineImage(n, ctx));
          break;
        case HOST.Note:
          out.push(this.inlineNote(n, ctx));
          break;
        case HOST.Attachment:
          out.push(this.inlineAttachment(n, ctx));
          break;
        case HOST.PageNumber:
        case HOST.TotalPages:
          this.onlyProp(n);
          this.push(out, undefined, ctx, n, undefined, {
            kind: n.type === HOST.PageNumber ? 'pageNumber' : 'totalPages',
          });
          break;
        case HOST.PageRef:
          this.push(out, undefined, ctx, n, undefined, { kind: 'pageNumber', of: this.pageOf(n) });
          break;
        case HOST.Leader:
          this.push(out, undefined, ctx, n, undefined, { kind: 'leader', pattern: this.leaderPattern(n) });
          break;
        case HOST.BookmarkTitle:
          this.showsTitles = true;
          this.push(out, undefined, ctx, n, undefined, {
            kind: 'bookmarkTitle',
            level: this.bookmarkLevel(n),
          });
          break;
        case HOST.Footnote:
          this.footnote(n, ctx, out);
          break;
        default:
          throw new Error(`Internal error: the reconciler let <${n.type}> into a <Text>.`);
      }
    }
  }

  /**
   * A `<Footnote>` in a `<Text>`: a run with its mark, a number unless it has its own, which holds
   * the note. The note is a paragraph that starts with the mark. It has the text styles of the
   * page, smaller, whatever those of the text it is in.
   */
  private footnote(n: Instance, ctx: TextCtx, out: TextRun[]): void {
    const init = { kind: 'props' } as const;
    if (this.inFootnote) this.fail(n, 'A <Footnote> cannot be inside another.', init);
    if (this.inRender) {
      this.fail(
        n,
        'A <Footnote> cannot be inside a render prop, whose content is made again for each page. Put it in the text of the page.',
        init,
      );
    }
    const within = this.repeatedContainer();
    if (within) this.fail(n, `A <Footnote> cannot be inside ${within}.`, init);
    this.noFlowProps(n);
    const given = n.props.mark;
    if (given !== undefined && (typeof given !== 'string' || given.trim() === '')) {
      this.fail(n, '<Footnote mark> is a string that is not empty, such as "*".', init);
    }
    const mark = given === undefined ? String(++this.footnotes) : (given as string);

    const page = this.pageText ?? ctx;
    const base: TextCtx = { ...page, fontSize: round(page.fontSize * FOOTNOTE_SIZE) };
    if (page.lineHeight && 'pt' in page.lineHeight) {
      base.lineHeight = { pt: round(page.lineHeight.pt * FOOTNOTE_SIZE) };
    }
    const own = this.styleOf(n, base);
    this.noCellAlign(n, own);
    this.noBreaks(n, own);
    const text = inherit(base, own, { lang: n.props.lang as string | undefined });
    this.checkHyphenateLang(text, n);
    const note: TextNode = { type: 'text', runs: [] };
    this.push(note.runs, mark, markOf(text), n);
    this.inFootnote = true;
    try {
      this.runs([{ kind: 'text', text: ' ' } as Node, ...n.children], text, note.runs, n);
    } finally {
      this.inFootnote = false;
    }
    const style = textNodeStyle(boxStyle(own, text.color), own, text, this.docLang);
    if (style) note.style = style;
    commonProps(note, n);

    const last = out.at(-1);
    if (last?.footnote) this.push(out, ',', markOf(ctx), n);
    this.push(out, mark, markOf(ctx), n, undefined, undefined, this.mark(note, n));
  }

  /**
   * An `<Image>` in a `<Text>`: a run of its own with the image in place of text, sized by its
   * `width` and `height` (points or em; with neither, 1em high), placed by `verticalAlign`.
   */
  private inlineImage(n: Instance, ctx: TextCtx): TextRun {
    const init = { kind: 'props' } as const;
    const prop =
      BLOCK_ONLY.find((k) => blockOnly(n.props, k)) ??
      (['fixed', 'href', 'page'] as const).find((k) => n.props[k] !== undefined);
    if (prop) {
      this.fail(
        n,
        `An <Image> inside <Text> is part of the line, so \`${prop}\` does not apply to it.${prop === 'href' ? ' Wrap it in a <Link>.' : ''}`,
        init,
      );
    }
    const own = this.styleOf(n, ctx);
    const allowed = new Set(['width', 'height', 'verticalAlign']);
    const bad = [...boxKeys(own), ...textOnlyKeys(own)].filter((k) => !allowed.has(k));
    if (bad[0] !== undefined) {
      const { init: at, from } = this.source(n, own, bad[0]);
      this.fail(
        n,
        `An <Image> inside <Text> is part of the line: it takes width, height, objectFit, objectPosition and verticalAlign, not "${bad.join(', ')}" (from ${from}).`,
        at,
      );
    }
    const run: TextRunImage = {
      kind: 'image',
      ...this.placedImage(n, own, (msg) => this.fail(n, msg, init)),
      font: this.font(ctx, n),
      size: ctx.fontSize,
    };
    for (const side of ['width', 'height'] as const) {
      const v = own[side];
      if (v === undefined || v === 'auto') continue;
      if (typeof v !== 'number') {
        this.fail(
          n,
          `An <Image> inside <Text> takes its ${side} in points or em, not ${String(v)}: a line has no size to take a percentage of.`,
          init,
        );
      }
      run[side] = v;
    }
    this.alt(run, n);
    const align = own.verticalAlign ?? ctx.verticalAlign;
    if (align !== undefined && align !== 'baseline') run.verticalAlign = align as TextRun['verticalAlign'];
    if (ctx.link !== undefined) run.link = ctx.link;
    if (ctx.linkSlop !== undefined) run.linkSlop = ctx.linkSlop;
    return this.mark(run, n);
  }

  /**
   * A `<Note>` in a `<Text>`: a run of its own that takes no room, its icon hanging from the top
   * of the line where it is. Its `backgroundColor` is its colour.
   */
  private inlineNote(n: Instance, ctx: TextCtx): TextRun {
    const note = this.noteOf(n, this.inlineIconColor(n, ctx, 'A <Note>'));
    return this.mark({ kind: 'note', ...note, font: this.font(ctx, n), size: ctx.fontSize }, n);
  }

  /** An `<Attachment>` in a `<Text>`: a run that takes no room, as a `<Note>` in a line is. */
  private inlineAttachment(n: Instance, ctx: TextCtx): TextRun {
    const attachment = this.attachmentOf(n, this.inlineIconColor(n, ctx, 'An <Attachment>'));
    return this.mark({ kind: 'attachment', ...attachment, font: this.font(ctx, n), size: ctx.fontSize }, n);
  }

  /**
   * The colour of an icon in a line (`what`, a `<Note>` or an `<Attachment>`): its
   * `backgroundColor`, the only style that applies to it.
   */
  private inlineIconColor(n: Instance, ctx: TextCtx, what: string): SchemaColor | undefined {
    const prop =
      BLOCK_ONLY.find((k) => blockOnly(n.props, k)) ??
      (['fixed', 'href'] as const).find((k) => n.props[k] !== undefined);
    if (prop) {
      this.fail(n, `${what} inside <Text> is part of the line, so \`${prop}\` does not apply to it.`, {
        kind: 'props',
      });
    }
    const own = this.styleOf(n, ctx);
    const bad = [...boxKeys(own), ...textOnlyKeys(own)].filter((k) => k !== 'backgroundColor');
    if (bad[0] !== undefined) {
      const { init, from } = this.source(n, own, bad[0]);
      this.fail(
        n,
        `${what} inside <Text> is part of the line: it takes only backgroundColor, its colour, not "${bad.join(', ')}" (from ${from}).`,
        init,
      );
    }
    return boxStyle(own, ctx.color)?.backgroundColor;
  }

  /**
   * With an emoji source registered, the image of each emoji sequence in `text` (by its sequence
   * without U+FE0F) goes to the document's `emojiImages`, resolved like an `<Image src>`.
   */
  private emojiOf(text: string, owner: Instance): void {
    const source = this.opts.fonts.emojiSource;
    if (!source || !/[\u0080-\u{10FFFF}]/u.test(text)) return;
    for (const [sequence] of text.matchAll(EMOJI)) {
      const key = sequence.replaceAll('\uFE0F', '');
      if (Object.hasOwn(this.emoji, key)) continue;
      const points = (s: string) => [...s].map((c) => c.codePointAt(0)?.toString(16)).join('-');
      let src: unknown;
      if ('builder' in source) {
        src = source.builder(points(key));
      } else {
        const named = source.withVariationSelectors ? sequence : key;
        src = `${source.url}${points(named)}.${source.format ?? 'png'}`;
      }
      const fail = (msg: string): never =>
        this.fail(owner, `Font.registerEmojiSource, for ${sequence}: ${msg}`, { kind: 'props' });
      let image = this.imageTable.resolve(src, fail);
      if ('data' in image) {
        const body = /;base64,(.*)$/s.exec(image.data)?.[1]?.replace(/\s/g, '');
        if (body === undefined || !/^[A-Za-z0-9+/]*={0,2}$/.test(body)) {
          return fail('a data: URL that is not valid base64 (`data:<type>;base64,…`)');
        }
        image = this.imageTable.resolve(
          Uint8Array.from(atob(body), (c) => c.charCodeAt(0)),
          fail,
        );
      }
      if ('src' in image) this.emoji[key] = image.src;
    }
  }

  private push(
    out: TextRun[],
    text: string | undefined,
    ctx: TextCtx,
    owner: Instance,
    hyphenate?: boolean,
    /** What the run shows in place of text. */
    shows?: Shows,
    /** The note the run is the mark of. */
    footnote?: SchemaNode,
  ): void {
    if (text !== undefined) this.emojiOf(text, owner);
    const font = this.font(ctx, owner);
    const size = ctx.fontSize;
    const ls = ctx.letterSpacing;
    const letterSpacing = ls === undefined ? 0 : 'em' in ls ? round(ls.em * size) : ls.pt;
    const decoration = ctx.textDecoration === 'none' ? undefined : ctx.textDecoration;
    const decoColor = decoration ? ctx.decorationColor : undefined;
    const decoThickness = decoration ? ctx.decorationThickness : undefined;
    const decoStyle = decoration && ctx.decorationStyle !== 'solid' ? ctx.decorationStyle : undefined;
    const verticalAlign = ctx.verticalAlign === 'baseline' ? undefined : ctx.verticalAlign;
    const features = fontFeatures(ctx);
    const last = out[out.length - 1];
    if (
      text !== undefined &&
      footnote === undefined &&
      last &&
      last.footnote === undefined &&
      last.text !== undefined &&
      last.font === font &&
      last.size === size &&
      sameColor(last.color, ctx.color) &&
      (last.letterSpacing ?? 0) === letterSpacing &&
      last.decoration === decoration &&
      sameColor(last.decorationColor, decoColor) &&
      last.decorationThickness === decoThickness &&
      last.decorationStyle === decoStyle &&
      last.link === ctx.link &&
      last.linkSlop === ctx.linkSlop &&
      last.hyphenate === hyphenate &&
      last.verticalAlign === verticalAlign &&
      sameFeatures(last.fontFeatures, features)
    ) {
      last.text += text;
      return;
    }
    const run: TextRun = shows ? { ...shows, font, size } : { text: text ?? '', font, size };
    run.color = ctx.color;
    if (letterSpacing !== 0) run.letterSpacing = letterSpacing;
    if (decoration) run.decoration = decoration;
    if (decoColor) run.decorationColor = decoColor;
    if (decoThickness !== undefined) run.decorationThickness = decoThickness;
    if (decoStyle) run.decorationStyle = decoStyle;
    if (ctx.link !== undefined) run.link = ctx.link;
    if (ctx.linkSlop !== undefined) run.linkSlop = ctx.linkSlop;
    if (hyphenate !== undefined) run.hyphenate = hyphenate;
    if (verticalAlign !== undefined) run.verticalAlign = verticalAlign;
    if (features !== undefined) run.fontFeatures = features;
    if (footnote) run.footnote = footnote;
    out.push(this.mark(run, owner));
  }

  private table(inst: Instance, parent: TextCtx): TableNode {
    const own = this.styleOf(inst, parent);
    this.noTextOnly(inst, own);
    const ctx = inherit(parent, own);
    const cols = inst.props.columns as Array<number | string> | undefined;
    if (!Array.isArray(cols) || cols.length === 0) {
      this.fail(inst, '<Table> needs a columns prop, e.g. columns={["2fr", "1fr", 80]}.', { kind: 'props' });
    }
    const columns = cols.map((c): ColumnSpec => ({ width: c }));
    const node: TableNode = { type: 'table', columns: columns as [ColumnSpec, ...ColumnSpec[]], rows: [] };
    const style = boxStyle(own, ctx.color);
    if (style) node.style = style;
    const headerRows = inst.props.headerRows as number | undefined;
    if (headerRows !== undefined) node.headerRows = headerRows;
    this.flowProps(node, inst, own);
    const rowAllowed = new Set(['backgroundColor', 'minHeight']);
    for (const r of inst.children) {
      if (r.kind !== 'element') continue;
      this.noFlowProps(r);
      const rOwn = this.styleOf(r, ctx);
      this.noTextOnly(r, rOwn);
      this.onlyKeys(
        r,
        rOwn,
        rowAllowed,
        'A Row takes a background, a minimum height and text styles; style the cells instead.',
      );
      const rctx = inherit(ctx, rOwn);
      const row: TableRow = { cells: [] };
      commonProps(row, r);
      let minHeight = r.props.minHeight as number | undefined;
      if (minHeight === undefined && typeof rOwn.minHeight === 'number') minHeight = rOwn.minHeight;
      else if (minHeight === undefined && typeof rOwn.minHeight === 'string' && rOwn.minHeight !== 'auto') {
        const { init, from } = this.source(r, rOwn, 'minHeight');
        this.fail(
          r,
          `<Row>: a minimum height of ${rOwn.minHeight} (from ${from}) has no table height to be a percentage of; use a length.`,
          init,
        );
      }
      if (minHeight !== undefined) row.style = { minHeight };
      if (rOwn.backgroundColor !== undefined) {
        row.style = { ...row.style, backgroundColor: resolveColor(rOwn.backgroundColor, rctx.color) };
      }
      for (const c of r.children) {
        if (c.kind !== 'element') continue;
        row.cells.push(this.cell(c, rctx));
      }
      node.rows.push(this.mark(row, r));
    }
    return this.mark(node, inst);
  }

  private cell(inst: Instance, parent: TextCtx): TableCell {
    this.noFlowProps(inst);
    const own = this.styleOf(inst, parent);
    this.noTextOnly(inst, own);
    this.noBreaks(inst, own);
    const ctx = inherit(parent, own);
    const cell: TableCell = {};
    const p = inst.props;
    commonProps(cell, inst);
    if (typeof p.colSpan === 'number' && p.colSpan !== 1) cell.colSpan = p.colSpan;
    if (typeof p.rowSpan === 'number' && p.rowSpan !== 1) cell.rowSpan = p.rowSpan;
    if (p.header === true) cell.header = true;
    if (runAlignOf(own) !== undefined) {
      const { init, from } = this.source(inst, own, 'verticalAlign');
      this.fail(
        inst,
        `<Cell>: verticalAlign "${own.verticalAlign}" (from ${from}) places text on its line; a Cell takes top, middle or bottom.`,
        init,
      );
    }
    const align = typeof p.verticalAlign === 'string' ? p.verticalAlign : own.verticalAlign;
    if (align !== undefined) cell.verticalAlign = align as TableCell['verticalAlign'];
    const style = boxStyle(own, ctx.color);
    if (style) cell.style = style;
    this.inCell++;
    let children: SchemaNode[];
    try {
      children = this.children(inst.children, ctx, inst);
    } finally {
      this.inCell--;
    }
    if (children.length > 0) cell.children = children;
    return this.mark(cell, inst);
  }

  /** An `<ImageBackground>`'s image: its `src`, with `objectFit` and `objectPosition` from its props and style. */
  private backgroundImage(inst: Instance, own: FlatStyle): BackgroundImage {
    const fail = (msg: string): never => this.fail(inst, msg, { kind: 'props' });
    if (inst.props.page !== undefined) {
      fail('<ImageBackground> shows the first page of a PDF; for another, put an <Image page> behind.');
    }
    for (const key of ['source', 'imageStyle', 'srcSet']) {
      if (inst.props[key] !== undefined) {
        fail(
          `<ImageBackground> does not take ${key}: pass the image as src, and place it with fit and objectPosition (style or object-* classes).`,
        );
      }
    }
    return this.placedImage(inst, own, fail, 'ImageBackground');
  }

  /**
   * An image's source and placement, as an image node, an image run and a background image take
   * them: its `src` prop (resolved), and `objectFit` and `objectPosition` from its props and style.
   */
  private placedImage(inst: Instance, own: FlatStyle, fail: Fail, component?: string): BackgroundImage {
    const src = this.imageTable.resolve(inst.props.src, fail, component);
    const image: BackgroundImage = 'data' in src ? { data: src.data } : { src: src.src };
    const fit = (inst.props.fit as BackgroundImage['objectFit']) ?? own.objectFit;
    if (fit) image.objectFit = fit;
    if (own.objectPosition) image.objectPosition = own.objectPosition;
    return image;
  }

  private image(inst: Instance, ctx: TextCtx): ImageNode {
    const own = this.styleOf(inst, ctx);
    this.noTextOnly(inst, own);
    const node: ImageNode = { type: 'image' };
    const style = boxStyle(own, ctx.color);
    if (style) node.style = style;
    Object.assign(
      node,
      this.placedImage(inst, own, (msg) => this.fail(inst, msg, { kind: 'props' })),
    );
    if (inst.props.page !== undefined) node.page = inst.props.page as number;
    this.alt(node, inst);
    this.role(node, inst);
    this.flowProps(node, inst, own);
    return this.mark(node, inst);
  }

  /**
   * An image's `alt` prop, onto `image` (a node or a run's image). `""` is kept: in tagged
   * output it makes the image decoration.
   */
  private alt(image: { alt?: string }, inst: Instance): void {
    if (typeof inst.props.alt === 'string') image.alt = inst.props.alt;
  }

  private field(inst: Instance, parent: TextCtx): FieldNode {
    const own = this.styleOf(inst, parent);
    this.noTextOnly(inst, own);
    const ctx = inherit(parent, own);
    const p = inst.props as unknown as FieldProps;
    if (typeof p.name !== 'string' || p.name === '') {
      this.fail(inst, '<Field> needs a name.', { kind: 'props' });
    }
    const node: FieldNode = { type: 'field', name: this.fieldPrefix + p.name, kind: p.kind };
    switch (p.kind) {
      case 'text':
        if (p.value !== undefined) node.value = p.value;
        if (p.multiline) node.multiline = true;
        if (p.password) node.password = true;
        if (p.maxLength !== undefined) node.maxLength = p.maxLength;
        if (p.format !== undefined)
          node.format = textFieldFormat(p.format, (m, init) => this.fail(inst, m, init));
        if (p.noSpell) node.noSpell = true;
        if (p.align !== undefined) node.align = p.align;
        break;
      case 'checkbox':
        if (p.checked) node.checked = true;
        if (p.value !== undefined) node.value = p.value;
        if (p.mark !== undefined) node.mark = p.mark;
        break;
      case 'radio':
        node.value = p.value;
        if (p.checked) node.checked = true;
        break;
      case 'select':
      case 'list':
        node.options = (p.options ?? p.select) as [string, ...string[]];
        if (p.sort) node.sort = true;
        if (p.align !== undefined) node.align = p.align;
        if (p.kind === 'select') {
          if (p.edit) node.edit = true;
          if (p.noSpell) node.noSpell = true;
        } else {
          if (p.multiSelect) node.multiSelect = true;
          if (Array.isArray(p.value) && !p.multiSelect) {
            this.fail(inst, '<List value={[…]}>: several selected options need multiSelect.', {
              kind: 'props',
            });
          }
        }
        if (p.value !== undefined) node.value = p.value;
        break;
      case 'signature':
        break;
      default:
        this.fail(
          inst,
          `<Field kind="${String((p as { kind: unknown }).kind)}">: use text, checkbox, radio, select, list or signature.`,
          {
            kind: 'props',
          },
        );
    }
    if (p.readOnly) node.readOnly = true;
    if (p.required) node.required = true;
    if (typeof p.label === 'string') node.label = p.label;
    if (p.kind === 'text' || p.kind === 'select' || p.kind === 'list') node.font = this.font(ctx, inst);
    if (ctx.fontSize !== 10) node.size = ctx.fontSize;
    if (!sameColor(ctx.color, [0, 0, 0, 1])) node.color = ctx.color;
    const style = boxStyle(own, ctx.color);
    if (style) node.style = style;
    this.flowProps(node, inst, own);
    return this.mark(node, inst);
  }

  /**
   * What the text of a drawing in `ctx` needs: the text style around it, and the registered face
   * for a font, which the document then declares.
   */
  private svgText(ctx: TextCtx): SvgTextFonts {
    return {
      font: {
        family: ctx.fontFamily,
        weight: ctx.fontWeight,
        style: ctx.fontStyle,
        stretch: ctx.fontStretch ?? 100,
      },
      size: ctx.fontSize,
      color: ctx.color,
      face: (font, inst) => {
        const own = {
          ...ctx,
          fontFamily: font.family,
          fontWeight: font.weight,
          fontStyle: font.style,
          fontStretch: font.stretch ?? 100,
        };
        return faceOf(this.opts.fonts.decl(this.font({ ...own, fontId: undefined }, inst)));
      },
      classes: (inst, className) => this.classesOf(inst, className, ctx.fontSize),
      fail: (inst, message) => this.fail(inst, message, { kind: 'props' }),
    };
  }

  /** A `<Note>`: its text children are its contents, and its background colour its colour. */
  private note(inst: Instance, ctx: TextCtx): NoteNode {
    return this.iconNode(inst, ctx, (color) => ({ type: 'note', ...this.noteOf(inst, color) }));
  }

  /** An `<Attachment>`: an icon that takes no room, at the top-left corner of its box. */
  private attachment(inst: Instance, ctx: TextCtx): AttachmentNode {
    return this.iconNode(inst, ctx, (color) => ({ type: 'attachment', ...this.attachmentOf(inst, color) }));
  }

  /** The node `make` gives an icon, with its background colour; its box takes the rest of its style. */
  private iconNode<N extends NoteNode | AttachmentNode>(
    inst: Instance,
    ctx: TextCtx,
    make: (color: SchemaColor | undefined) => N,
  ): N {
    const own = this.styleOf(inst, ctx);
    this.noTextOnly(inst, own);
    const { backgroundColor, ...style } = boxStyle(own, ctx.color) ?? {};
    const node = make(backgroundColor);
    if (Object.keys(style).length > 0) node.style = style;
    this.flowProps(node, inst, own);
    return this.mark(node, inst);
  }

  /** `<Document attachments>`: each file with its bytes inline, so the document renders alone. */
  private attachments(root: Instance): AttachmentDecl[] {
    const files = root.props.attachments as readonly AttachmentFile[] | undefined;
    if (files === undefined) return [];
    if (!Array.isArray(files))
      this.fail(root, '<Document attachments> takes an array of files.', { kind: 'props' });
    return files.map((f, i) => {
      if (typeof f !== 'object' || f === null || typeof f.name !== 'string') {
        this.fail(root, `<Document attachments>[${i}] needs a name.`, { kind: 'props' });
      }
      const bytes = typeof f.data === 'string' ? new TextEncoder().encode(f.data) : f.data;
      if (!(bytes instanceof Uint8Array)) {
        this.fail(root, `<Document attachments>[${i}] (${f.name}): data is a Uint8Array or a string.`, {
          kind: 'props',
        });
      }
      const decl: AttachmentDecl = { name: f.name, data: base64(bytes) };
      if (f.mimeType !== undefined) decl.mimeType = f.mimeType;
      if (f.description !== undefined) decl.description = f.description;
      if (f.relationship !== undefined) decl.relationship = f.relationship;
      if (f.modified !== undefined) decl.modified = f.modified;
      return decl;
    });
  }

  /** What an `<Attachment>` holds: `file`, `icon`, its text children and `color`. */
  private attachmentOf(inst: Instance, color: SchemaColor | undefined): Attachment {
    const p = inst.props;
    if (typeof p.file !== 'string' || p.file === '') {
      this.fail(inst, '<Attachment> needs file: the name of a file in <Document attachments>.', {
        kind: 'props',
      });
    }
    const out: Attachment = { file: p.file };
    if (typeof p.icon === 'string') out.icon = p.icon as Attachment['icon'];
    const contents = inst.children.map((c) => (c.kind === 'text' ? c.text : '')).join('');
    if (contents !== '') out.contents = contents;
    if (color) out.color = color;
    return out;
  }

  /** What a `<Note>` holds: its text children, `author`, `open`, and `color`. */
  private noteOf(inst: Instance, color: SchemaColor | undefined): Note {
    const contents = inst.children.map((c) => (c.kind === 'text' ? c.text : '')).join('');
    if (contents === '') {
      this.fail(inst, '<Note> needs text: <Note>Check the totals</Note>.', { kind: 'props' });
    }
    const p = inst.props;
    const note: Note = { contents };
    if (typeof p.author === 'string') note.author = p.author;
    if (p.open) note.open = true;
    if (typeof p.icon === 'string') note.icon = p.icon as Note['icon'];
    if (color) note.color = color;
    return note;
  }

  /**
   * A `<FieldSet>`: a box, made by `build`, whose name goes in front of the names of the fields
   * inside it.
   */
  private fieldSet(inst: Instance, build: () => SchemaNode): SchemaNode {
    const name = inst.props.name;
    if (typeof name !== 'string' || name === '') {
      this.fail(inst, '<FieldSet> needs a name: the group its fields are in.', { kind: 'props' });
    }
    const outer = this.fieldPrefix;
    this.fieldPrefix = `${outer}${name}.`;
    try {
      return build();
    } finally {
      this.fieldPrefix = outer;
    }
  }

  /** `<Svg>` and `<Canvas>`: an SVG image of the drawing, sized by `width` and `height`. */
  private drawing(inst: Instance, ctx: TextCtx): ImageNode {
    const own = this.styleOf(inst, ctx);
    this.noTextOnly(inst, own);
    const around = inherit(ctx, own);
    const p = inst.props;
    const name = HOST_NAME[inst.type];
    if (p.width === undefined || p.height === undefined) {
      this.fail(inst, `<${name}> needs width and height.`, { kind: 'props' });
    }
    const units = this.units(own, ctx);
    const w = this.length(inst, 'width', p.width as Length, units);
    const h = this.length(inst, 'height', p.height as Length, units);
    let markup: string;
    if (inst.type === HOST.Canvas) {
      const paint = p.paint as ((painter: Painter, w: number, h: number) => void) | undefined;
      if (typeof paint !== 'function') this.fail(inst, '<Canvas> needs a paint function.', { kind: 'props' });
      const text = this.svgText(around);
      const painter = new Painter({
        font: text.font,
        byId: (id) => {
          if (!this.opts.fonts.has(id)) return undefined;
          return faceOf(this.opts.fonts.decl(id));
        },
        face: (font) => text.face(font, inst),
      });
      try {
        paint(painter, w, h);
      } catch (e) {
        this.fail(inst, `<Canvas> paint threw: ${(e as Error).message}`, { kind: 'render', cause: e });
      }
      markup = svgDocument(w, h, painter.toSvgBody());
    } else {
      markup = svgMarkup(inst, w, h, this.svgText(around), own);
    }
    const node: ImageNode = { type: 'image', data: svgDataUrl(markup) };
    const style: Style = { width: w, height: h, ...boxStyle(own, around.color) };
    node.style = style;
    this.alt(node, inst);
    this.role(node, inst);
    this.flowProps(node, inst, own);
    return this.mark(node, inst);
  }

  /** A `<QRCode>` or a `<Barcode>`: its symbol as an SVG image of paths in the text colour. */
  private barcode(inst: Instance, ctx: TextCtx): ImageNode {
    const own = this.styleOf(inst, ctx);
    this.noTextOnly(inst, own);
    const around = inherit(ctx, own);
    const p = inst.props;
    const name = HOST_NAME[inst.type];
    const fail = (message: string): never => this.fail(inst, `<${name}> ${message}`, { kind: 'props' });
    if (typeof p.value !== 'string' || p.value === '') fail('needs a value: the text it holds.');
    const units = this.units(own, ctx);
    let symbol: BarcodeSymbol;
    let w: number;
    let h: number;
    try {
      if (inst.type === HOST.QRCode) {
        const level = p.level ?? 'M';
        if (!['L', 'M', 'Q', 'H'].includes(level as string)) {
          fail(`level must be 'L', 'M', 'Q' or 'H', not ${JSON.stringify(level)}.`);
        }
        if (p.size === undefined) fail('needs a size.');
        symbol = qrSymbol(p.value as string, level as QrLevel);
        w = h = this.length(inst, 'size', p.size as Length, units);
      } else {
        if (p.width === undefined) fail('needs a width.');
        symbol = barcodeSymbol(p.type as BarcodeType, p.value as string);
        w = this.length(inst, 'width', p.width as Length, units);
        h =
          p.height === undefined
            ? round(symbol.stretch ? w / 3 : w / aspect(symbol))
            : this.length(inst, 'height', p.height as Length, units);
      }
    } catch (e) {
      if (e instanceof TemplateError) throw e;
      return fail(`${(e as Error).message}.`);
    }
    const [r, g, b, a] = around.color;
    const fill = `rgba(${Math.round(r * 255)},${Math.round(g * 255)},${Math.round(b * 255)},${a})`;
    const node: ImageNode = { type: 'image', data: svgDataUrl(symbolSvg(symbol, w, h, fill)) };
    node.style = { width: w, height: h, ...boxStyle(own, around.color) };
    node.alt = typeof p.alt === 'string' ? p.alt : (p.value as string);
    this.role(node, inst);
    this.flowProps(node, inst, own);
    return this.mark(node, inst);
  }

  /**
   * A `render` prop: the content for each page (from the previous pass's page count), grouped by
   * identical output. One group is a plain node; several become variants stacked in one grid
   * cell, each painted only on its pages.
   */
  private perPage(inst: Instance, ctx: TextCtx): SchemaNode {
    this.dynamic = true;
    const renderPage = this.opts.renderPage;
    if (!renderPage)
      this.fail(inst, `The render prop of <${HOST_NAME[inst.type]}> needs a front end that renders it.`);
    const total = this.opts.pageCount ?? 1;
    const groups = new Map<string, { node: SchemaNode; pages: number[] }>();
    for (let n = 1; n <= total; n++) {
      const content = renderPage(inst, { pageNumber: n, totalPages: total });
      const outer = this.inRender;
      this.inRender = true;
      let node: SchemaNode;
      try {
        node = inst.type === HOST.Text ? this.text(inst, ctx, content) : this.box(inst, ctx, content);
      } finally {
        this.inRender = outer;
      }
      const key = JSON.stringify(node);
      const g = groups.get(key);
      if (g) g.pages.push(n);
      else groups.set(key, { node, pages: [n] });
    }
    const all = [...groups.values()];
    if (all.length === 1 && all[0]) return all[0].node;
    return this.mark(stackVariants(all), inst);
  }
}

/** Builds the schema document from rendered host instances. */
export function buildTree(container: Container, opts: BuildOptions): BuildResult {
  const b = new Builder(opts);
  const document = b.build(container);
  return {
    document,
    output: b.output,
    images: b.imageTable.images,
    fonts: b.fontIds(),
    warnings: b.warnings,
    origin: b.origin,
    dynamic: b.dynamic,
    remote: b.imageTable.remote,
    pending: b.imageTable.pending,
  };
}

/**
 * The style `own` of a header or a footer that reserves its room: inside the page's margins, with
 * its own margins added to them, so that the content starts after it.
 */
function reservedPlace(margin: PageMargin | undefined, key: 'header' | 'footer', own: FlatStyle): FlatStyle {
  const out: FlatStyle = { ...own };
  const add = (side: 'marginTop' | 'marginRight' | 'marginBottom' | 'marginLeft', page = 0) => {
    const v = own[side] ?? 0;
    if (page && typeof v === 'number') out[side] = page + v;
  };
  add('marginLeft', margin?.left);
  add('marginRight', margin?.right);
  if (key === 'header') add('marginTop', margin?.top);
  else add('marginBottom', margin?.bottom);
  return out;
}

/**
 * Header and footer are laid out at the full page width in the page margin.
 * Unless they say otherwise, they line up with the page content (left and
 * right padding = the page margin) and are centred vertically in their band
 * (the top margin for the header, the bottom one for the footer).
 */
function bandDefaults(margin: PageMargin | undefined, key: 'header' | 'footer', own: FlatStyle): FlatStyle {
  const out: FlatStyle = {};
  if (margin?.left) out.paddingLeft = margin.left;
  if (margin?.right) out.paddingRight = margin.right;
  const band = key === 'header' ? margin?.top : margin?.bottom;
  const row = own.flexDirection === 'row' || own.flexDirection === 'row-reverse';
  const vertical = row ? 'alignItems' : 'justifyContent';
  const placed = ['paddingTop', 'paddingBottom', 'height', 'minHeight', vertical].some(
    (k) => own[k as keyof FlatStyle] !== undefined,
  );
  if (band && !placed) {
    out.minHeight = band;
    out[vertical] = 'center';
  }
  return out;
}
