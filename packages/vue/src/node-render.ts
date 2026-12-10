import { createRenderer } from '@inkoxide/render';

import { vue } from './front-end.ts';

export const { renderToBuffer, renderToFile, renderToStream, generate, renderTree } = createRenderer(vue);
