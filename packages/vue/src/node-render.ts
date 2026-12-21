import { createRenderer } from '@inkoxide/render';

import { vue } from './front-end.ts';

export const { renderToBuffer, renderToFile, renderToResult, renderToStream, generate, renderTree } =
  createRenderer(vue);
