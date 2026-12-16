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
const muted = '#64748b';
const row = { flexDirection: 'row', borderBottomWidth: 0.75, paddingTop: 3, paddingBottom: 3 } as const;

export function Invoice({ invoice }: { invoice: InvoiceData }) {
  const total = invoice.items.reduce((sum, i) => sum + i.quantity * i.price, 0);
  return (
    <Document title={`Invoice ${invoice.number}`} lang="en">
      <Page size="A4" style={{ padding: 36, fontSize: 10.5, color: '#1e293b' }}>
        <View style={{ flexDirection: 'row', justifyContent: 'space-between', alignItems: 'flex-start' }}>
          <View>
            <Text style={{ fontSize: 18, fontWeight: 700, color: '#0f172a' }}>Invoice</Text>
            <Text style={{ color: muted }}>
              {invoice.number} · {invoice.date}
            </Text>
          </View>
          <QRCode value={`https://example.com/pay/${invoice.number}`} size={64} />
        </View>
        <Text style={{ marginTop: 24, color: muted }}>Billed to</Text>
        <Text style={{ fontWeight: 700 }}>{invoice.customer}</Text>
        <View style={{ ...row, marginTop: 24, borderColor: '#cbd5e1', fontWeight: 700 }}>
          <Text style={{ flex: 1 }}>Description</Text>
          <Text style={{ width: 48, textAlign: 'right' }}>Qty</Text>
          <Text style={{ width: 72, textAlign: 'right' }}>Amount</Text>
        </View>
        {invoice.items.map((item) => (
          <View key={item.description} style={{ ...row, borderColor: '#f1f5f9' }}>
            <Text style={{ flex: 1 }}>{item.description}</Text>
            <Text style={{ width: 48, textAlign: 'right' }}>{item.quantity}</Text>
            <Text style={{ width: 72, textAlign: 'right' }}>{money(item.quantity * item.price)}</Text>
          </View>
        ))}
        <View style={{ flexDirection: 'row', justifyContent: 'flex-end', marginTop: 6 }}>
          <Text style={{ fontWeight: 700 }}>Total {money(total)}</Text>
        </View>
        <Text style={{ marginTop: 36, color: muted }}>Signature</Text>
        <SignatureField
          name="signature"
          label="Customer signature"
          style={{ height: 36, width: 180, borderBottomWidth: 0.75, borderColor: '#94a3b8' }}
        />
      </Page>
    </Document>
  );
}
