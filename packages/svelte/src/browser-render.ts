import { createRenderer } from '@inkoxide/render/browser';

import { templates } from './dom.ts';
import { svelteFrontEnd } from './front-end.ts';

export const browserRenderer = createRenderer(svelteFrontEnd(templates));

export const { renderToBuffer, renderToBlob, renderToResult, renderToStream, generate } = browserRenderer;
