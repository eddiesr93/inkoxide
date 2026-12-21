import { createRenderer, RenderError } from '@inkoxide/render/browser';

import { checker } from './check-document.ts';
import { json } from './front-end.ts';

const renderer = createRenderer(json);

export const { renderToBuffer, renderToBlob, renderToResult, renderToStream, generate } = renderer;
export const checkDocument = checker(renderer.renderToResult, RenderError);
