import { createRenderer, type GenerateOptions, type RenderOpts, type RenderResult } from '@inkoxide/render';
import type { TreeResult } from '@inkoxide/tree';
import type { z } from 'zod';

import { react, type TemplateLike } from './front-end.ts';

const renderer = createRenderer(react);

export const { renderToBuffer, renderToFile, renderToResult, renderToStream } = renderer;

export const generate: <S extends z.ZodType>(
  t: TemplateLike<S>,
  data: unknown,
  opts?: GenerateOptions,
) => Promise<RenderResult> = renderer.generate;
export const renderTree: <S extends z.ZodType>(
  t: TemplateLike<S>,
  data: unknown,
  opts?: RenderOpts,
) => TreeResult = renderer.renderTree;
