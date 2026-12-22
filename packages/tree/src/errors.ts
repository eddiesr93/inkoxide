/** What went wrong while turning a template into a document tree. */
export type TemplateErrorKind =
  /** A component in the wrong place (`<View>` inside `<Text>`, a string inside `<Table>`). */
  | 'structure'
  /** An exception thrown by template code. */
  | 'render'
  /** A class the Tailwind mapper rejects, or one the element does not take. */
  | 'tailwind'
  /** A prop with an invalid value (bad page size, remote image URL, a style key the element does not take, …). */
  | 'props'
  /** The built tree does not match the engine's JSON Schema (dev only). */
  | 'schema';

/** One problem of a template, of several an error carries. */
export interface TemplateIssue {
  /** Where it is: the path in the document it was read from, or the engine's (`pages[0].children[3]`). */
  path: string;
  message: string;
  /** What kind of problem it is, for programs. */
  code: string;
  /** The component at the path (`Text`). */
  component?: string;
}

export interface TemplateErrorInit {
  kind?: TemplateErrorKind;
  componentStack?: string;
  className?: string;
  path?: string;
  issues?: readonly TemplateIssue[];
  cause?: unknown;
}

/** Throws the template error of a prop (or whatever the caller checks), with `message`. */
export type Fail = (message: string, init?: TemplateErrorInit) => never;

/**
 * An error in a template, with the React component stack that leads to the offending element
 * and, for Tailwind problems, the class string.
 */
export class TemplateError extends Error {
  override readonly name = 'TemplateError';
  kind: TemplateErrorKind;
  componentStack: string | undefined;
  className: string | undefined;
  /**
   * The path of the node, when known: in the document it was read from, or the engine's
   * (`pages[0].children[3]`).
   */
  path: string | undefined;
  /** Every problem found, this error's first, from a front end that looks for them all. */
  issues: readonly TemplateIssue[] | undefined;

  constructor(message: string, init: TemplateErrorInit = {}) {
    super(message, init.cause === undefined ? undefined : { cause: init.cause });
    this.kind = init.kind ?? 'structure';
    this.componentStack = init.componentStack;
    this.className = init.className;
    this.path = init.path;
    this.issues = init.issues;
  }

  /** The message followed by the component stack, as React prints it. */
  get detail(): string {
    return `${this.message}${this.componentStack ?? ''}`;
  }
}
