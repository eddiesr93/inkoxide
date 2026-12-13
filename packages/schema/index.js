import schema from './document.v2.json' with { type: 'json' };

export { schema };

export const SCHEMA_VERSION = 2;

export const enginePath = (error) => {
  let path = '';
  for (const raw of error.instancePath.split('/').slice(1)) {
    const seg = raw.replace(/~1/g, '/').replace(/~0/g, '~');
    path += /^\d+$/.test(seg) ? `[${seg}]` : path ? `.${seg}` : seg;
  }
  const extra =
    error.keyword === 'additionalProperties'
      ? error.params?.additionalProperty
      : error.keyword === 'required'
        ? error.params?.missingProperty
        : undefined;
  if (typeof extra === 'string') path += path ? `.${extra}` : extra;
  return path;
};
