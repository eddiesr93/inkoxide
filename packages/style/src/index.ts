import * as internal from './internal.ts';

export {
  FONT_STRETCHES,
  type FontFeatures,
  type FontFeatureSettings,
  type FontStretch,
  type FontStretchName,
  type FontVariations,
  type FontVariationSettings,
  parseFontFeatureSettings,
  parseFontStretch,
  parseFontVariantNumeric,
  parseFontVariationSettings,
} from './features.ts';
export {
  parseObjectPosition,
  parseOrigin,
  parseShape,
  parseTransform,
  UnsupportedValueError,
} from './reader.ts';
export * from './types.ts';
export {
  PT_PER_PX,
  PT_PER_REM,
  PT_PER_UNIT,
  parseColor,
  parseFlex,
  round,
  splitTopLevel,
  type Units,
  ValueError,
} from './values.ts';

/** @deprecated Internal to Inkoxide's packages, and will be removed from this entry. */
export const ENUMS = internal.ENUMS;
/** @deprecated Internal to Inkoxide's packages, and will be removed from this entry. */
export type EnumKey = internal.EnumKey;
/** @deprecated Internal to Inkoxide's packages, and will be removed from this entry. */
export const Reader = internal.Reader;
/** @deprecated Internal to Inkoxide's packages, and will be removed from this entry. */
export type Reader = internal.Reader;
/** @deprecated Internal to Inkoxide's packages, and will be removed from this entry. */
export const evalDim = internal.evalDim;
/** @deprecated Internal to Inkoxide's packages, and will be removed from this entry. */
export type Dim = internal.Dim;
/** @deprecated Internal to Inkoxide's packages, and will be removed from this entry. */
export const substituteVars = internal.substituteVars;
/** @deprecated Internal to Inkoxide's packages, and will be removed from this entry. */
export const parseFontFamily = internal.parseFontFamily;
