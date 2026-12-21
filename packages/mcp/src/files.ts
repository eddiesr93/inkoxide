import { mkdir, writeFile } from 'node:fs/promises';
import { join } from 'node:path';

/** Most files of one name before saving gives up. */
const MAX_COPIES = 1000;

/** Writes `bytes` to a new file in `folder`: `name.pdf`, or `name-2.pdf` and so on when it exists. */
export async function saveNew(folder: string, name: string, bytes: Uint8Array): Promise<string> {
  await mkdir(folder, { recursive: true });
  for (let copy = 1; copy <= MAX_COPIES; copy++) {
    const file = join(folder, `${copy === 1 ? name : `${name}-${copy}`}.pdf`);
    try {
      await writeFile(file, bytes, { flag: 'wx' });
      return file;
    } catch (e) {
      if ((e as NodeJS.ErrnoException).code !== 'EEXIST') throw e;
    }
  }
  throw new Error(`${folder} already has ${MAX_COPIES} files named ${name}.`);
}
