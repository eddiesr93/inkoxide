import type { TemplateLike } from '@inkoxide/json';
import { z } from 'zod';

const schema = z.object({ name: z.string() });

export const greeting: TemplateLike<typeof schema> = {
  meta: { id: 'greeting' },
  schema,
  Template: ({ name }) => ({
    type: 'Document',
    children: { type: 'Page', children: { type: 'Text', children: `Hello ${name}` } },
  }),
};

export const previewProps = { name: 'Ada' };
