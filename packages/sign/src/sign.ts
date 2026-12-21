import { cmsSignature } from './cms.ts';
import { concat } from './der.ts';
import { SignError } from './error.ts';
import { certificates, type SignFunction, signer } from './keys.ts';
import { type TimestampServer, timestampToken } from './timestamp.ts';

export interface SignOptions {
  /**
   * The certificate of the signer, in PEM or DER. PEM may hold the certificates that lead from it
   * to a trusted one too, after it: they go in the PDF, for viewers that do not have them.
   */
  certificate: string | Uint8Array;
  /**
   * The key of the certificate: PEM or DER (PKCS #8, and in PEM also PKCS #1 and SEC 1), not
   * encrypted; a `CryptoKey`; or a function that signs, for a key that stays in a key service or a
   * card.
   */
  privateKey: string | Uint8Array | CryptoKey | SignFunction;
  /** A timestamp server, or its URL. It gets a hash of the signature, nothing of the PDF. */
  timestamp?: string | URL | TimestampServer;
}

/** The place of a signature in a PDF: from its `<` to after its `>`. */
interface Place {
  start: number;
  end: number;
}

/** The place for a signature in `text`, the bytes of a PDF as characters. */
function findPlace(text: string): Place {
  let taken = false;
  for (const [, ...found] of text.matchAll(/\/ByteRange\s*\[\s*0\s+(\d+)\s+(\d+)\s+(\d+)\s*\]/g)) {
    const [start = 0, end = 0, rest] = found.map(Number);
    if (end + (rest ?? 0) !== text.length || text[start] !== '<' || text[end - 1] !== '>') continue;
    if (/^0+$/.test(text.slice(start + 1, end - 1))) return { start, end };
    taken = true;
  }
  if (taken) throw new SignError('ALREADY_SIGNED', 'The PDF is signed already.');
  throw new SignError(
    'NO_PLACE',
    'The PDF has no place for a signature. Render it with one: renderToBuffer(<Doc />, { signature: {} }).',
  );
}

/**
 * Signs a PDF rendered with the option `signature`: gives it with a PAdES signature of all of it,
 * of level B-B, or with a `timestamp` B-T. The bytes given are left as they are.
 */
export async function signPdf(pdf: Uint8Array, options: SignOptions): Promise<Uint8Array<ArrayBuffer>> {
  const { start, end } = findPlace(new TextDecoder('latin1').decode(pdf));
  const chain = certificates(options.certificate);
  const { timestamp } = options;
  const server = typeof timestamp === 'string' || timestamp instanceof URL ? { url: timestamp } : timestamp;
  const signature = await cmsSignature(concat([pdf.subarray(0, start), pdf.subarray(end)]), {
    certificates: chain,
    ...(await signer(chain[0], options.privateKey)),
    ...(server ? { timestamp: (s) => timestampToken(s, server) } : {}),
  });
  const room = (end - start - 2) / 2;
  if (signature.length > room) {
    throw new SignError(
      'TOO_LARGE',
      `The signature takes ${signature.length} bytes and its place has ${room}. Render with a larger one: signature: { reserve: ${2 ** Math.ceil(Math.log2(signature.length + 1))} }.`,
    );
  }
  const signed = new Uint8Array(pdf);
  let at = start + 1;
  for (const byte of signature) {
    signed[at++] = HEX.charCodeAt(byte >> 4);
    signed[at++] = HEX.charCodeAt(byte & 15);
  }
  return signed;
}

const HEX = '0123456789abcdef';
