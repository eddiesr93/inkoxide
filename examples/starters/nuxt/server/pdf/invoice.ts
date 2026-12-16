import { Document, Page, QRCode, SignatureField, Text, View } from '@inkoxide/vue';
import { defineComponent, h, type PropType } from 'vue';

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

/**
 * The invoice as a render function: Nitro builds the server routes without compiling `.vue` files,
 * so the server's templates are written with `h`.
 */
export const Invoice = defineComponent({
  props: { invoice: { type: Object as PropType<InvoiceData>, required: true } },
  setup(props) {
    return () => {
      const { invoice } = props;
      const total = invoice.items.reduce((sum, i) => sum + i.quantity * i.price, 0);
      return h(Document, { title: `Invoice ${invoice.number}`, lang: 'en' }, () =>
        h(Page, { size: 'A4', class: 'p-12 text-sm text-slate-800' }, () => [
          h(View, { class: 'flex-row justify-between items-start' }, () => [
            h(View, null, () => [
              h(Text, { class: 'text-2xl font-bold text-slate-900' }, () => 'Invoice'),
              h(Text, { class: 'text-slate-500' }, () => `${invoice.number} · ${invoice.date}`),
            ]),
            h(QRCode, { value: `https://example.com/pay/${invoice.number}`, size: 64 }),
          ]),
          h(Text, { class: 'mt-8 text-slate-500' }, () => 'Billed to'),
          h(Text, { class: 'font-bold' }, () => invoice.customer),
          h(View, { class: 'mt-8 border-b border-slate-300 flex-row pb-1 font-bold' }, () => [
            h(Text, { class: 'flex-1' }, () => 'Description'),
            h(Text, { class: 'w-16 text-right' }, () => 'Qty'),
            h(Text, { class: 'w-24 text-right' }, () => 'Amount'),
          ]),
          ...invoice.items.map((item) =>
            h(View, { key: item.description, class: 'flex-row border-b border-slate-100 py-1' }, () => [
              h(Text, { class: 'flex-1' }, () => item.description),
              h(Text, { class: 'w-16 text-right' }, () => String(item.quantity)),
              h(Text, { class: 'w-24 text-right' }, () => money(item.quantity * item.price)),
            ]),
          ),
          h(View, { class: 'flex-row justify-end mt-2' }, () => h(Text, { class: 'font-bold' }, () => `Total ${money(total)}`)),
          h(Text, { class: 'mt-12 text-slate-500' }, () => 'Signature'),
          h(SignatureField, {
            name: 'signature',
            label: 'Customer signature',
            class: 'h-12 w-60 border-b border-slate-400',
          }),
        ]),
      );
    };
  },
});
