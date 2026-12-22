import { fileURLToPath } from 'node:url';

import { svelte } from '@sveltejs/vite-plugin-svelte';
import vue from '@vitejs/plugin-vue';
import { defineConfig } from 'vitest/config';

import { pdfTemplates } from './packages/vue/src/vite.ts';

const plugins = [pdfTemplates(vue()), svelte()];
/** The dependencies of packages/react/test/react-18: the same tests on React 18. */
const react18 = fileURLToPath(new URL('./packages/react/test/react-18/node_modules', import.meta.url));
const timeouts = { testTimeout: 30_000, hookTimeout: 60_000 };

export default defineConfig({
  plugins,
  test: {
    projects: [
      {
        extends: true,
        test: {
          name: 'node',
          include: ['packages/*/test/**/*.test.{ts,tsx}'],
          exclude: ['packages/*/test/**/*.dom.test.ts'],
          environment: 'node',
          ...timeouts,
        },
      },
      {
        extends: true,
        resolve: {
          alias: [
            { find: /^(react|react-dom)(?=$|\/)/, replacement: `${react18}/$1` },
            { find: 'react-reconciler-18', replacement: `${react18}/react-reconciler` },
          ],
        },
        test: {
          name: 'react-18',
          include: ['packages/react/test/**/*.test.{ts,tsx}'],
          environment: 'node',
          ...timeouts,
        },
      },
      {
        extends: true,
        resolve: { conditions: ['browser'] },
        test: {
          name: 'dom',
          include: ['packages/*/test/**/*.dom.test.ts'],
          environment: 'happy-dom',
          ...timeouts,
        },
      },
    ],
  },
});
