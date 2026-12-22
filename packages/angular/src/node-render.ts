import { createRenderer } from '@inkoxide/render';

import { angular } from './front-end.ts';

export const { renderToBuffer, renderToFile, renderToResult, renderToStream, generate, renderTree } =
  createRenderer(angular);
