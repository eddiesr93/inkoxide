import { Component } from '@angular/core';
import { InkBlobProvider, InkPdfDownloadLink, InkPdfViewer } from '@inkoxide/angular/browser';

import { Receipt } from './receipt.ts';

@Component({
  selector: 'app-preview',
  imports: [InkPdfViewer, InkPdfDownloadLink, InkBlobProvider],
  template: `
    <iframe
      [inkPdfViewer]="receipt"
      [inkPdfViewerShowToolbar]="false"
      #viewer="inkPdfViewer"
      title="Receipt"
    ></iframe>
    <p>{{ viewer.pdf.loading() }}</p>
    <a [inkPdfDownloadLink]="receipt" inkPdfDownloadLinkFileName="receipt.pdf" #link="inkPdfDownloadLink">
      {{ link.pdf.loading() ? 'Rendering' : 'Download' }}
    </a>
    <p *inkBlobProvider="receipt; let pdf">{{ pdf.url() }}</p>
  `,
})
export class Preview {
  readonly receipt = { component: Receipt, inputs: { customer: 'Ada Lovelace', lines: [] } };
}
