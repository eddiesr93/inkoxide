import { element, integer, NULL, octets, oid, read, readOne, sameBytes, sequence, TAG } from './der.ts';
import { SignError } from './error.ts';

type Bytes = Uint8Array<ArrayBuffer>;

/** A server that says when a signature was made (RFC 3161). */
export interface TimestampServer {
  url: string | URL;
  /** More headers, such as `Authorization`. */
  headers?: Record<string, string>;
  /** Ends the request after this many ms: 10 000 by default. */
  timeoutMs?: number;
}

const SHA256 = sequence(oid('2.16.840.1.101.3.4.2.1'), NULL);
const MAX_RESPONSE = 1 << 20;

const failed = (why: string, cause?: unknown): SignError =>
  new SignError('TIMESTAMP_FAILED', `The timestamp server ${why}.`, { cause });

/** The timestamp token of `server` for `signature`. */
export async function timestampToken(signature: Bytes, server: TimestampServer): Promise<Bytes> {
  const digest = new Uint8Array(await crypto.subtle.digest('SHA-256', signature));
  const nonce = integer(crypto.getRandomValues(new Uint8Array(8)));
  const imprint = sequence(SHA256, octets(digest));
  const query = sequence(
    integer(Uint8Array.of(1)),
    imprint,
    nonce,
    element(TAG.boolean, Uint8Array.of(0xff)),
  );
  let answer: Bytes;
  try {
    const response = await fetch(server.url, {
      method: 'POST',
      headers: { 'content-type': 'application/timestamp-query', ...server.headers },
      body: query,
      signal: AbortSignal.timeout(server.timeoutMs ?? 10_000),
    });
    if (!response.ok) throw failed(`answered HTTP ${response.status}`);
    answer = new Uint8Array(await response.arrayBuffer());
  } catch (e) {
    throw e instanceof SignError ? e : failed('could not be reached', e);
  }
  if (answer.length > MAX_RESPONSE) throw failed('answered with more than 1 MB');
  let token: Bytes | undefined;
  let matches = false;
  try {
    const [status, content] = read(readOne(answer, TAG.sequence).content);
    const code = read(status?.content ?? new Uint8Array())[0]?.content;
    if (code?.length === 1 && (code[0] as number) <= 1) token = content?.raw;
    matches = token !== undefined && answers(token, digest, nonce);
  } catch (e) {
    throw failed('gave an answer that could not be read', e);
  }
  if (!token) throw failed('refused');
  if (!matches) throw failed('gave the timestamp of something else');
  return token;
}

/** Whether `token` is the timestamp of `digest`, for the request of `nonce`. */
function answers(token: Bytes, digest: Bytes, nonce: Bytes): boolean {
  const [, signed] = read(readOne(token, TAG.sequence).content);
  const fields = read(readOne(signed?.content ?? new Uint8Array(), TAG.sequence).content);
  const [, content] = read(fields[2]?.content ?? new Uint8Array());
  const info = readOne(content?.content ?? new Uint8Array(), TAG.octets).content;
  const [, , imprint, , , ...rest] = read(readOne(info, TAG.sequence).content);
  const [, hashed] = read(imprint?.content ?? new Uint8Array());
  const sent = rest.find((e) => e.tag === TAG.integer);
  return !!hashed && sameBytes(hashed.content, digest) && !!sent && sameBytes(sent.raw, nonce);
}
