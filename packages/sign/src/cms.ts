import { concat, element, integer, octets, oid, sequence, setOf, TAG } from './der.ts';
import { type Certificate, type Hash, hashAlgorithm, signatureAlgorithm } from './keys.ts';

type Bytes = Uint8Array<ArrayBuffer>;

const DATA = oid('1.2.840.113549.1.7.1');
const SIGNED_DATA = oid('1.2.840.113549.1.7.2');
const CONTENT_TYPE = oid('1.2.840.113549.1.9.3');
const MESSAGE_DIGEST = oid('1.2.840.113549.1.9.4');
const SIGNING_CERTIFICATE = oid('1.2.840.113549.1.9.16.2.47');
const TIMESTAMP_TOKEN = oid('1.2.840.113549.1.9.16.2.14');
const ONE = integer(Uint8Array.of(1));

const attribute = (type: Uint8Array, value: Uint8Array): Bytes => sequence(type, setOf(value));

export interface CmsOptions {
  certificates: readonly [Certificate, ...Certificate[]];
  hash: Hash;
  sign: (data: Bytes) => Promise<Bytes>;
  timestamp?: (signature: Bytes) => Promise<Bytes>;
}

/**
 * A detached CMS signature of `data` as CAdES and PAdES have it: the certificate is signed too
 * (`signing-certificate-v2`), and the time of signing is left to the PDF and to the timestamp.
 */
export async function cmsSignature(data: Bytes, options: CmsOptions): Promise<Bytes> {
  const { certificates, hash, sign, timestamp } = options;
  const [own] = certificates;
  const [digest, ownHash] = await Promise.all([
    crypto.subtle.digest(hash, data),
    crypto.subtle.digest('SHA-256', own.raw),
  ]);
  const attributes = setOf(
    attribute(CONTENT_TYPE, DATA),
    attribute(MESSAGE_DIGEST, octets(new Uint8Array(digest))),
    attribute(SIGNING_CERTIFICATE, sequence(sequence(sequence(octets(new Uint8Array(ownHash)))))),
  );
  const signature = await sign(attributes);
  const token = await timestamp?.(signature);
  const signer = sequence(
    ONE,
    own.id,
    hashAlgorithm(hash),
    concat([Uint8Array.of(TAG.context0), attributes.subarray(1)]),
    signatureAlgorithm(own, hash),
    octets(signature),
    ...(token ? [element(TAG.context1, attribute(TIMESTAMP_TOKEN, token))] : []),
  );
  const signed = sequence(
    ONE,
    setOf(hashAlgorithm(hash)),
    sequence(DATA),
    element(TAG.context0, ...certificates.map((c) => c.raw)),
    setOf(signer),
  );
  return sequence(SIGNED_DATA, element(TAG.context0, signed));
}
