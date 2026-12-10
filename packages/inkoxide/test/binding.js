export const pooled = process.env.INKOXIDE_BINDING === 'wasm-threads';
export const wasm = process.env.INKOXIDE_BINDING === 'wasm' || pooled;

const ink = wasm ? await import('../../wasm/index.js') : await import('../index.js');
if (wasm) {
  await ink.init(undefined, pooled ? { threads: 3 } : undefined);
  if (ink.threadCount() !== (pooled ? 3 : 1)) throw new Error(`${ink.threadCount()} threads`);
  await ink.loadHyphenation(['en']);
}

export default ink;
