import { createRenderer } from '@inkoxide/render/browser';

import { vue } from './front-end.ts';

export const browserRenderer = createRenderer(vue);

export const { renderToBuffer, renderToBlob, renderToResult, renderToStream, generate } = browserRenderer;
