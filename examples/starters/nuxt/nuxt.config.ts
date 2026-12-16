export default defineNuxtConfig({
  compatibilityDate: '2026-12-01',
  nitro: {
    externals: {
      external: ['inkoxide', '@inkoxide/vue', '@inkoxide/render', '@inkoxide/tailwind', '@inkoxide/wasm'],
      trace: false,
    },
  },
});
