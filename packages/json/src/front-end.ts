import type { FrontEnd, TemplateLike as AnyTemplate } from '@inkoxide/render';
import type { z } from 'zod';

import { renderTemplate } from './template.ts';
import type { JsonDocument } from './types.ts';

/** A template: a function from its data to a document. */
// oxlint-disable-next-line typescript/no-explicit-any -- whatever data the template takes.
export type JsonTemplate = (data: any) => JsonDocument;

/** A template for `generate`: a function from data to a document, and the zod schema of that data. */
export type TemplateLike<S extends z.ZodType = z.ZodType> = AnyTemplate<
  S,
  (data: z.output<S>) => JsonDocument
>;

/** JSON documents as a front end of `@inkoxide/render`. */
export const json: FrontEnd<JsonDocument, JsonTemplate> = {
  renderTemplate,
  withData: (Template, data) => Template(data),
  componentName: () => 'document',
};
