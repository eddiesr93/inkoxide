import { createRenderer, type GenerateOptions, type RenderResult } from '@inkoxide/render/browser';
import type { z } from 'zod';

import { react, type TemplateLike } from './front-end.ts';

export const browserRenderer = createRenderer(react);

export const { renderToBuffer, renderToBlob, renderToResult, renderToStream } = browserRenderer;

export const generate: <S extends z.ZodType>(
  t: TemplateLike<S>,
  data: unknown,
  opts?: GenerateOptions,
) => Promise<RenderResult> = browserRenderer.generate;
