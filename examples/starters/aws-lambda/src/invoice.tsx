import { Document, Page, QRCode, SignatureField, Text, View } from '@inkoxide/react';

export interface Item {
  description: string;
  quantity: number;
  price: number;
}

export interface InvoiceData {
  number: string;
  date: string;
  customer: string;
  items: Item[];
}

export const sample: InvoiceData = {
  number: 'INV-2026-0815',
  date: '16 December 2026',
  customer: 'Northwind Traders',
  items: [
    { description: 'Design system audit', quantity: 1, price: 1800 },
    { description: 'Component library, per component', quantity: 12, price: 240 },
    { description: 'Accessibility review', quantity: 1, price: 950 },
  ],
};

const money = (n: number) => `€${n.toLocaleString('en', { minimumFractionDigits: 2 })}`;

export function Invoice({ invoice }: { invoice: InvoiceData }) {
  const total = invoice.items.reduce((sum, i) => sum + i.quantity * i.price, 0);
  return (
    <Document title={`Invoice ${invoice.number}`} lang="en">
      <Page size="A4" className="p-12 text-sm text-slate-800">
        <View className="flex-row justify-between items-start">
          <View>
            <Text className="text-2xl font-bold text-slate-900">Invoice</Text>
            <Text className="text-slate-500">
              {invoice.number} · {invoice.date}
            </Text>
          </View>
          <QRCode value={`https://example.com/pay/${invoice.number}`} size={64} />
        </View>
        <Text className="mt-8 text-slate-500">Billed to</Text>
        <Text className="font-bold">{invoice.customer}</Text>
        <View className="mt-8 border-b border-slate-300 flex-row pb-1 font-bold">
          <Text className="flex-1">Description</Text>
          <Text className="w-16 text-right">Qty</Text>
          <Text className="w-24 text-right">Amount</Text>
        </View>
        {invoice.items.map((item) => (
          <View key={item.description} className="flex-row border-b border-slate-100 py-1">
            <Text className="flex-1">{item.description}</Text>
            <Text className="w-16 text-right">{item.quantity}</Text>
            <Text className="w-24 text-right">{money(item.quantity * item.price)}</Text>
          </View>
        ))}
        <View className="flex-row justify-end mt-2">
          <Text className="font-bold">Total {money(total)}</Text>
        </View>
        <Text className="mt-12 text-slate-500">Signature</Text>
        <SignatureField name="signature" label="Customer signature" className="h-12 w-60 border-b border-slate-400" />
      </Page>
    </Document>
  );
}
