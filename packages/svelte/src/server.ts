import { render } from 'svelte/server';

import { readHtml } from './markup.ts';
import { type Mounter, svelteTemplates } from './template.ts';

const serverMounter: Mounter = (component, props, context, table) =>
  readHtml(render(component, { props, context }).body, table);

export const templates = svelteTemplates(serverMounter);
export const { renderTemplate, renderToTree } = templates;
