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

export const money = (n: number) => `€${n.toLocaleString('en', { minimumFractionDigits: 2 })}`;
