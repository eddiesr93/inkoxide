import { Document, Page, Text } from '@inkoxide/react';

import { total } from '@/total';

export default function Invoice({ amounts }: { amounts: number[] }) {
  return (
    <Document title="Invoice">
      <Page size="A6" className="p-8">
        <Text className="text-lg font-bold">Total {total(amounts)}</Text>
      </Page>
    </Document>
  );
}

export const previewProps = { amounts: [1, 2.5] };
