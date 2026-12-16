<script lang="ts">
  import { Document, Page, QRCode, SignatureField, Text, View } from '@inkoxide/svelte';

  import { type InvoiceData, money } from './invoice';

  let { invoice }: { invoice: InvoiceData } = $props();
  const total = $derived(invoice.items.reduce((sum, i) => sum + i.quantity * i.price, 0));
</script>

<Document title={`Invoice ${invoice.number}`} lang="en">
  <Page size="A4" class="p-12 text-sm text-slate-800">
    <View class="flex-row justify-between items-start">
      <View>
        <Text class="text-2xl font-bold text-slate-900">Invoice</Text>
        <Text class="text-slate-500">{invoice.number} · {invoice.date}</Text>
      </View>
      <QRCode value={`https://example.com/pay/${invoice.number}`} size={64} />
    </View>
    <Text class="mt-8 text-slate-500">Billed to</Text>
    <Text class="font-bold">{invoice.customer}</Text>
    <View class="mt-8 border-b border-slate-300 flex-row pb-1 font-bold">
      <Text class="flex-1">Description</Text>
      <Text class="w-16 text-right">Qty</Text>
      <Text class="w-24 text-right">Amount</Text>
    </View>
    {#each invoice.items as item (item.description)}
      <View class="flex-row border-b border-slate-100 py-1">
        <Text class="flex-1">{item.description}</Text>
        <Text class="w-16 text-right">{item.quantity}</Text>
        <Text class="w-24 text-right">{money(item.quantity * item.price)}</Text>
      </View>
    {/each}
    <View class="flex-row justify-end mt-2">
      <Text class="font-bold">Total {money(total)}</Text>
    </View>
    <Text class="mt-12 text-slate-500">Signature</Text>
    <SignatureField name="signature" label="Customer signature" class="h-12 w-60 border-b border-slate-400" />
  </Page>
</Document>
