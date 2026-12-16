import { renderToBuffer } from '@inkoxide/react';
import type { APIGatewayProxyResultV2 } from 'aws-lambda';

import { Invoice, sample } from './invoice';

export async function handler(): Promise<APIGatewayProxyResultV2> {
  const pdf = await renderToBuffer(<Invoice invoice={sample} />);
  return {
    statusCode: 200,
    headers: { 'content-type': 'application/pdf', 'content-disposition': 'inline; filename="invoice.pdf"' },
    body: Buffer.from(pdf).toString('base64'),
    isBase64Encoded: true,
  };
}
