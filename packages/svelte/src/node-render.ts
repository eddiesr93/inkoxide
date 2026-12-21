import { createRenderer } from '@inkoxide/render';

import { svelteFrontEnd } from './front-end.ts';
import { templates } from './server.ts';

export const { renderToBuffer, renderToFile, renderToResult, renderToStream, generate, renderTree } =
  createRenderer(svelteFrontEnd(templates));
