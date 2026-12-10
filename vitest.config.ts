import { svelte } from '@sveltejs/vite-plugin-svelte';
import vue from '@vitejs/plugin-vue';
import { defineConfig } from 'vitest/config';

import { pdfTemplates } from './packages/vue/src/vite.ts';

const plugins = [pdfTemplates(vue()), svelte()];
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
