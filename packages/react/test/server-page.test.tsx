/**
 * The browser helpers in a page rendered on the server by another copy of React, as Next.js does
 * with a package it leaves out of its bundle: the hooks of the application's React fail there.
 */
import { isValidElement, type ReactElement } from 'react';
import { describe, expect, it, vi } from 'vitest';

import { BlobProvider, PdfDownloadLink, PdfViewer, usePdf } from '../src/helpers.tsx';
import { Document } from '../src/index.ts';

const doc = <Document />;

describe('the browser helpers on the server', () => {
  it('gives the state before the first render, with no hook', () => {
    expect(usePdf(doc)).toMatchObject({ blob: null, url: null, loading: true, error: null });
    expect(usePdf()).toMatchObject({ url: null, loading: false });
    expect(usePdf(doc).update()).toBeUndefined();
  });

  it('shows the components as the browser first does', () => {
    const link = PdfDownloadLink({ document: doc, children: ({ loading }) => (loading ? 'Wait' : 'Get') });
    expect(isValidElement(link)).toBe(true);
    expect((link as ReactElement<object>).props).toMatchObject({ children: 'Wait', 'aria-disabled': true });
    const viewer = PdfViewer({ document: doc, fallback: 'Wait' }) as ReactElement<object>;
    expect(viewer.props).toMatchObject({ children: 'Wait' });
    const given = BlobProvider({ document: doc, children: ({ url }) => String(url) }) as ReactElement<object>;
    expect(given.props).toMatchObject({ children: 'null' });
  });
});

describe('contextOf', () => {
  it('names the setting when React is the one of server components', async () => {
    vi.resetModules();
    vi.doMock('react', () => ({ createContext: undefined }));
    const { contextOf } = await import('../src/context.ts');
    expect(() => contextOf(null)).toThrow("serverExternalPackages: ['@inkoxide/react']");
    vi.doUnmock('react');
  });
});
