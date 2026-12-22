export * from './core.ts';
export {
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
  type LocalImageOptions,
  type RemoteImageOptions,
  RenderError,
  type RenderErrorCode,
  type RenderResult,
  type RenderToBufferOptions,
  type Timings,
  version,
} from '@inkoxide/render';
export type { TemplateLike } from './front-end.ts';
export {
  checkDocument,
  generate,
  renderToBuffer,
  renderToFile,
  renderToResult,
  renderToStream,
} from './node-render.ts';
