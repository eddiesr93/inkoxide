import { appendFileSync, existsSync, readFileSync } from 'node:fs';
import { brotliCompressSync, constants, gzipSync } from 'node:zlib';

const DIST = process.argv.includes('--dist');
const BUDGET = DIST ? 1_600_000 : 1_850_000;

const mb = (n) => `${(n / 1e6).toFixed(2)} MB`;
let failed = false;
const args = process.argv.slice(2).filter((a) => !a.startsWith('--'));
const names = args.length > 0 ? args : ['inkoxide.wasm', 'inkoxide-threads.wasm'];
for (const name of names) {
  const path = new URL(`../packages/wasm/${name}`, import.meta.url);
  if (name !== 'inkoxide.wasm' && !existsSync(path)) {
    if (process.env.CI) {
      console.error(`${name} is not built: run scripts/build-wasm.sh --threads`);
      failed = true;
    } else {
      console.log(`${name} is not built; not measured`);
    }
    continue;
  }
  const wasm = readFileSync(path);
  const brotli = brotliCompressSync(wasm, {
    params: { [constants.BROTLI_PARAM_QUALITY]: 11, [constants.BROTLI_PARAM_SIZE_HINT]: wasm.length },
  }).length;
  const gzip = gzipSync(wasm, { level: 9 }).length;
  const table = [
    `| ${name} | Size |`,
    '|---|---|',
    `| raw | ${mb(wasm.length)} |`,
    `| gzip -9 | ${mb(gzip)} |`,
    `| brotli 11 | ${mb(brotli)} (budget ${mb(BUDGET)}) |`,
  ].join('\n');
  console.log(table);
  if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, `${table}\n\n`);
  if (brotli > BUDGET) {
    console.error(`wasm-size: ${name} is ${mb(brotli)} with brotli, over the budget of ${mb(BUDGET)}`);
    failed = true;
  }
}
if (failed) process.exit(1);
