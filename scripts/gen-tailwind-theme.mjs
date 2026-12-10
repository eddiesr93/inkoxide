import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../', import.meta.url));
const require = createRequire(`${root}packages/tailwind/package.json`);
const css = readFileSync(require.resolve('tailwindcss/theme.css'), 'utf8');

writeFileSync(
  `${root}packages/tailwind/src/tailwind-theme.ts`,
  `/** Tailwind's theme, what \`@import "tailwindcss/theme"\` loads. */
export const TAILWIND_THEME_CSS = ${JSON.stringify(css)};
`,
);
