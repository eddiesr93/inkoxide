import {
  concat,
  type Element,
  integer,
  NULL,
  octets,
  oid,
  read,
  readOne,
  sameBytes,
  sequence,
  TAG,
} from './der.ts';
import { SignError } from './error.ts';

type Bytes = Uint8Array<ArrayBuffer>;

export type Hash = 'SHA-256' | 'SHA-384' | 'SHA-512';

const HASHES: ReadonlySet<string> = new Set<Hash>(['SHA-256', 'SHA-384', 'SHA-512']);

/** What a `sign` function is asked to sign, and how. */
export interface SignRequest {
  /** The bytes to sign. */
  data: Uint8Array<ArrayBuffer>;
  /** Their hash, for a service that signs hashes. */
  digest: Uint8Array<ArrayBuffer>;
  hash: Hash;
  /** `ECDSA` signatures may be in DER or the two numbers one after the other. */
  algorithm: 'RSASSA-PKCS1-v1_5' | 'ECDSA';
}

export type SignFunction = (request: SignRequest) => Uint8Array | Promise<Uint8Array>;

/** An X.509 certificate, and what of it a signature needs. */
export interface Certificate {
  raw: Bytes;
  /** The issuer and the serial number, which name it in a signature. */
  id: Bytes;
  /** Its public key, as `SubjectPublicKeyInfo`. */
  publicKey: Bytes;
  key: { type: 'RSA' } | { type: 'EC'; curve: Curve };
}

const RSA = oid('1.2.840.113549.1.1.1');
const EC = oid('1.2.840.10045.2.1');

interface Curve {
  name: 'P-256' | 'P-384' | 'P-521';
  oid: Bytes;
  hash: Hash;
  /** Bytes of each half of a signature. */
  size: number;
}

const CURVES: readonly Curve[] = [
  { name: 'P-256', oid: oid('1.2.840.10045.3.1.7'), hash: 'SHA-256', size: 32 },
  { name: 'P-384', oid: oid('1.3.132.0.34'), hash: 'SHA-384', size: 48 },
  { name: 'P-521', oid: oid('1.3.132.0.35'), hash: 'SHA-512', size: 66 },
];

interface Pem {
  label: string;
  bytes: Bytes;
}

/** The blocks of a PEM file. */
function pem(text: string): Pem[] {
  const blocks = text.matchAll(/-----BEGIN ([A-Z0-9 ]+)-----([\s\S]*?)-----END \1-----/g);
  return Array.from(blocks, ([, label = '', body = '']) => {
    const base64 = body.replace(/^[\w-]+:.*$/gm, '').replace(/\s+/g, '');
    return { label, bytes: Uint8Array.from(atob(base64), (c) => c.charCodeAt(0)) };
  });
}

const PEM_START = new TextEncoder().encode('-----BEGIN');

/** The text of a PEM file given as text or bytes; nothing for DER. */
function pemText(input: string | Uint8Array): string | undefined {
  if (typeof input === 'string') return input;
  const text = new TextDecoder('latin1').decode(input);
  return text.includes('-----BEGIN') || sameBytes(input.subarray(0, 10), PEM_START) ? text : undefined;
}

/** The certificates in `input`, PEM (any number of them) or DER (one), the signer's first. */
export function certificates(input: string | Uint8Array): [Certificate, ...Certificate[]] {
  const text = pemText(input);
  try {
    const found =
      text === undefined
        ? [new Uint8Array(input as Uint8Array)]
        : pem(text)
            .filter((b) => b.label === 'CERTIFICATE')
            .map((b) => b.bytes);
    const [first, ...chain] = found.map(certificate);
    if (first) return [first, ...chain];
  } catch (cause) {
    if (cause instanceof SignError) throw cause;
    throw new SignError('BAD_CERTIFICATE', 'The certificate could not be read: expected PEM or DER.', {
      cause,
    });
  }
  throw new SignError('BAD_CERTIFICATE', 'There is no certificate: expected PEM, with BEGIN CERTIFICATE.');
}

function certificate(raw: Bytes): Certificate {
  const [body] = read(readOne(raw, TAG.sequence).content);
  const fields = read((body as { content: Bytes }).content);
  const [serial, , issuer, , , publicKey] = fields[0]?.tag === TAG.context0 ? fields.slice(1) : fields;
  if (!serial || !issuer || !publicKey) throw new Error('not a certificate');
  const [algorithm] = read(publicKey.content);
  const [kind, curveId] = read(algorithm?.content ?? new Uint8Array());
  const curve = CURVES.find((c) => curveId && sameBytes(c.oid, curveId.raw));
  let key: Certificate['key'];
  if (kind && sameBytes(kind.raw, RSA)) key = { type: 'RSA' };
  else if (kind && sameBytes(kind.raw, EC) && curve) key = { type: 'EC', curve };
  else {
    throw new SignError(
      'BAD_CERTIFICATE',
      'The key of the certificate is of another kind than RSA, P-256, P-384 and P-521.',
    );
  }
  return { raw, id: sequence(issuer.raw, serial.raw), publicKey: publicKey.raw, key };
}

/** How `cert` signs with `privateKey`: a hash, and the function that signs. */
export async function signer(
  cert: Certificate,
  privateKey: string | Uint8Array | CryptoKey | SignFunction,
): Promise<{ hash: Hash; sign: (data: Bytes) => Promise<Bytes> }> {
  const algorithm = cert.key.type === 'RSA' ? 'RSASSA-PKCS1-v1_5' : 'ECDSA';
  let hash: Hash = cert.key.type === 'EC' ? cert.key.curve.hash : 'SHA-256';
  let make: (data: Bytes) => Promise<Uint8Array>;
  if (typeof privateKey === 'function') {
    make = async (data) => {
      const digest = new Uint8Array(await crypto.subtle.digest(hash, data));
      return privateKey({ data, digest, hash, algorithm });
    };
  } else {
    const key = isCryptoKey(privateKey) ? privateKey : await importKey(cert, algorithm, privateKey);
    const own = (key.algorithm as RsaHashedKeyAlgorithm).hash?.name ?? hash;
    if (key.algorithm.name !== algorithm || !HASHES.has(own)) {
      throw new SignError(
        'BAD_KEY',
        `The certificate needs a CryptoKey for ${algorithm} with SHA-256, SHA-384 or SHA-512, not ${key.algorithm.name} with ${own}.`,
      );
    }
    hash = own as Hash;
    make = async (data) => {
      return new Uint8Array(await crypto.subtle.sign({ name: algorithm, hash }, key, data));
    };
  }
  const publicKey = await crypto.subtle.importKey('spki', cert.publicKey, params(cert, hash), false, [
    'verify',
  ]);
  return {
    hash,
    sign: async (data) => {
      const made = new Uint8Array(await make(data));
      const plain = cert.key.type === 'EC' ? (derToPair(made, cert.key.curve.size) ?? made) : made;
      if (!(await crypto.subtle.verify({ name: algorithm, hash }, publicKey, plain, data))) throw mismatch();
      return cert.key.type === 'EC' ? pairToDer(plain) : plain;
    },
  };
}

const mismatch = (): SignError =>
  new SignError(
    'KEY_MISMATCH',
    "What the private key signs does not verify with the certificate: it is another certificate's, or the signer's certificate is not the first.",
  );

const isCryptoKey = (key: unknown): key is CryptoKey =>
  typeof key === 'object' && key !== null && 'algorithm' in key && 'usages' in key;

const params = (cert: Certificate, hash: Hash): RsaHashedImportParams | EcKeyImportParams =>
  cert.key.type === 'RSA'
    ? { name: 'RSASSA-PKCS1-v1_5', hash }
    : { name: 'ECDSA', namedCurve: cert.key.curve.name };

async function importKey(
  cert: Certificate,
  algorithm: string,
  input: string | Uint8Array,
): Promise<CryptoKey> {
  const bytes = pkcs8(input);
  try {
    return await crypto.subtle.importKey('pkcs8', bytes, params(cert, 'SHA-256'), false, ['sign']);
  } catch (cause) {
    throw new SignError(
      'BAD_KEY',
      `The private key could not be read as the ${algorithm === 'ECDSA' ? 'EC' : 'RSA'} key the certificate is for.`,
      { cause },
    );
  }
}

/** A private key as PKCS #8, from PEM or DER. */
function pkcs8(input: string | Uint8Array): Bytes {
  const text = pemText(input);
  if (text === undefined) return wrapped(new Uint8Array(input as Uint8Array));
  const blocks = pem(text);
  const key = blocks.find((b) => b.label.endsWith('PRIVATE KEY'));
  if (!key) throw new SignError('BAD_KEY', 'There is no private key: expected PEM, with BEGIN PRIVATE KEY.');
  if (/^DEK-Info:/m.test(text)) throw encrypted();
  return wrapped(key.bytes);
}

const encrypted = (): SignError =>
  new SignError(
    'BAD_KEY',
    'The private key is encrypted. Decrypt it first: openssl pkey -in key.pem -out plain.pem',
  );

/**
 * `key` as PKCS #8, told apart by what it holds: PKCS #8 names its algorithm after the version,
 * PKCS #1 goes on with a number and SEC 1 with the key itself. OpenSSL 3.0 writes the older two
 * when it is asked for DER.
 */
function wrapped(key: Bytes): Bytes {
  let parts: Element[];
  try {
    parts = read(readOne(key, TAG.sequence).content);
  } catch {
    return key;
  }
  if (parts[0]?.tag === TAG.sequence) throw encrypted();
  const version = integer(new Uint8Array(1));
  if (parts[1]?.tag === TAG.integer) return sequence(version, sequence(RSA, NULL), octets(key));
  if (parts[1]?.tag === TAG.octets) {
    const curve = parts.find((e) => e.tag === TAG.context0);
    if (!curve) throw new SignError('BAD_KEY', 'The EC private key does not name its curve.');
    return sequence(version, sequence(EC, curve.content), octets(key));
  }
  return key;
}

/** An ECDSA signature as WebCrypto gives it, two numbers, in the form a CMS signature has. */
function pairToDer(pair: Uint8Array): Bytes {
  const half = pair.length / 2;
  return sequence(integer(pair.subarray(0, half)), integer(pair.subarray(half)));
}

/** The reverse of `pairToDer`; nothing for what is not in DER. */
function derToPair(der: Uint8Array, size: number): Bytes | undefined {
  try {
    const numbers = read(readOne(der, TAG.sequence).content).map(({ content }) => {
      const digits = content.subarray(Math.max(0, content.length - size));
      return concat([new Uint8Array(size - digits.length), digits]);
    });
    return numbers.length === 2 ? concat(numbers) : undefined;
  } catch {
    return undefined;
  }
}

/** The CMS name of signing with the key of `cert` and `hash`. */
export function signatureAlgorithm(cert: Certificate, hash: Hash): Bytes {
  const bits = hash.slice(4) as '256' | '384' | '512';
  if (cert.key.type === 'RSA') {
    const last = { 256: 11, 384: 12, 512: 13 }[bits];
    return sequence(oid(`1.2.840.113549.1.1.${last}`), NULL);
  }
  const last = { 256: 2, 384: 3, 512: 4 }[bits];
  return sequence(oid(`1.2.840.10045.4.3.${last}`));
}

/** The CMS name of `hash`. */
export function hashAlgorithm(hash: Hash): Bytes {
  const last = { 'SHA-256': 1, 'SHA-384': 2, 'SHA-512': 3 }[hash];
  return sequence(oid(`2.16.840.1.101.3.4.2.${last}`));
}
