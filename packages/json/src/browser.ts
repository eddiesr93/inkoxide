export * from './core.ts';
export {
  type BrowserOptions,
  type BrowserRenderOptions,
  clearCaches,
  countPages,
  type DataIssue,
  type EngineStatus,
  type EngineVersion,
  engineStatus,
  Font,
  type FontRegistration,
  type FontSource,
  type FontSrc,
  type FontWeight,
  type GenerateOptions,
  init,
  type RemoteImageOptions,
  RenderError,
  type RenderErrorCode,
  type RenderResult,
  type RenderToBufferOptions,
  type Timings,
  version,
} from '@inkoxide/render/browser';
export type { TemplateLike } from './front-end.ts';
export {
  checkDocument,
  generate,
  renderToBlob,
  renderToBuffer,
  renderToResult,
  renderToStream,
} from './browser-render.ts';
