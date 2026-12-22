import { readdirSync, statSync } from 'node:fs';
import { extname, join, relative, resolve, sep } from 'node:path';

import { EXTENSIONS } from './frameworks.ts';

const isTemplateFile = (name: string): boolean =>
  EXTENSIONS.includes(extname(name)) && !/(\.d\.ts|\.(test|spec|stories|config)\.\w+)$/.test(name);

/** Names of JSON files that configure a project. */
const CONFIG = /^(package(-lock)?|tsconfig.*|jsconfig|components|vercel|turbo)\.json$/;

/** The template files `paths` name: files as they are, and those directly in folders. Absolute. */
export function templateFiles(paths: readonly string[], root: string): string[] {
  const files = paths.flatMap((path) => {
    const full = resolve(root, path);
    if (!statSync(full, { throwIfNoEntry: false })) throw new Error(`${path} does not exist.`);
    if (!statSync(full).isDirectory()) {
      if (!EXTENSIONS.includes(extname(full)))
        throw new Error(`${path} is not a template: templates are ${EXTENSIONS.join(', ')} files.`);
      return [full];
    }
    return readdirSync(full, { withFileTypes: true })
      .filter((entry) => entry.isFile() && isTemplateFile(entry.name) && !CONFIG.test(entry.name))
      .map((entry) => join(full, entry.name))
      .sort();
  });
  if (files.length === 0) throw new Error(`There are no templates in ${paths.join(', ')}.`);
  return [...new Set(files)];
}

/** `file` as the page shows it: relative to the project, with forward slashes. */
export const nameOf = (file: string, root: string): string => relative(root, file).split(sep).join('/');
