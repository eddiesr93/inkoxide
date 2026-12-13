import { DEFAULT_SANS } from '@inkoxide/style/internal';

/** A font family as a CSS value: quoted when it has a space. */
const cssFamily = (family: string) => (/\s/.test(family) ? `"${family}"` : family);

/**
 * The default theme: Tailwind's, with font stacks that name the families registered with the
 * engine (FontRegistry in @inkoxide/react). A project can pass its own CSS to
 * initTailwind({ css }); keep these families in it.
 *
 * A string rather than a .css file so it survives bundling.
 */
export const DEFAULT_THEME_CSS = `@import "tailwindcss/theme";

@theme {
  --font-sans: ${DEFAULT_SANS.map(cssFamily).join(', ')};
  --font-serif: "Noto Sans";
  --font-mono: "Roboto Mono";
  --font-display: "Inter Display", Inter;
}
`;
