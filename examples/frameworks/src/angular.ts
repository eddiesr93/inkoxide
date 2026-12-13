import '@angular/compiler';
import { Component, provideZonelessChangeDetection } from '@angular/core';
import { bootstrapApplication } from '@angular/platform-browser';
import { engineStatus, InkPdfDownloadLink, InkPdfViewer, renderToBuffer } from '@inkoxide/angular/browser';

import { Invoice } from '../../../packages/conformance/angular/examples.ts';
import { expose, OPTIONS } from './hooks.ts';
import { sample } from './sample.ts';

const invoice = { component: Invoice, inputs: sample };
expose(() => renderToBuffer(invoice, OPTIONS), engineStatus);

class App {
  readonly invoice = invoice;
  readonly options = OPTIONS;
}
Component({
  selector: 'app-root',
  imports: [InkPdfViewer, InkPdfDownloadLink],
  template: `
    <header>
      <h1>Inkoxide with Angular</h1>
      <a id="download" [inkPdfDownloadLink]="invoice" inkPdfDownloadLinkFileName="invoice.pdf" [inkPdfDownloadLinkOptions]="options" #link="inkPdfDownloadLink">
        <span [attr.data-state]="link.pdf.error() ? 'failed' : link.pdf.loading() || !link.pdf.url() ? 'loading' : 'ready'">Download</span>
      </a>
    </header>
    <iframe id="viewer" [inkPdfViewer]="invoice" [inkPdfViewerOptions]="options" title="The invoice"></iframe>
  `,
})(App);

const root = document.querySelector('#root') as HTMLElement;
root.append(document.createElement('app-root'));
void bootstrapApplication(App, { providers: [provideZonelessChangeDetection()] });
