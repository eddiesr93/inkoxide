import { createRenderer } from '@inkoxide/render/browser';

import { angular } from './front-end.ts';

export const browserRenderer = createRenderer(angular);

export const { renderToBuffer, renderToBlob, renderToResult, renderToStream, generate } = browserRenderer;
