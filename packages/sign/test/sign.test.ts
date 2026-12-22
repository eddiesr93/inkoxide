/**
 * Signatures checked by other programs: `openssl` reads every CMS signature, and makes the keys, the
 * certificates and the timestamps; `pdfsig` reads the signed PDFs. Without them those tests skip,
 * except in CI.
 */
import { execFileSync, spawnSync } from 'node:child_process';
import { createSign } from 'node:crypto';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer, type Server } from 'node:http';
import type { AddressInfo } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { type JsonDocument, renderToBuffer } from '@inkoxide/json';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';

import { declared, undocumented } from '../../tree/test/entries.ts';
import { integer, oid, read, setOf } from '../src/der.ts';
import { SignError, type SignOptions, type SignRequest, signPdf } from '../src/index.ts';

const has = (program: string, arg: string) => spawnSync(program, [arg]).error === undefined;
const tools = has('openssl', 'version') && has('pdfsig', '-v');
if (!tools && process.env.CI) throw new Error('These tests need openssl and pdfsig.');

let dir: string;
const at = (name: string) => join(dir, name);
const text = (name: string) => readFileSync(at(name), 'utf8');
const openssl = (args: string) => execFileSync('openssl', args.split(' '), { cwd: dir, stdio: 'pipe' });

const KEYS = {
  rsa: '-algorithm RSA -pkeyopt rsa_keygen_bits:2048',
  p256: '-algorithm EC -pkeyopt ec_paramgen_curve:P-256',
  p384: '-algorithm EC -pkeyopt ec_paramgen_curve:P-384',
  p521: '-algorithm EC -pkeyopt ec_paramgen_curve:P-521',
};
type Key = keyof typeof KEYS;

const TSA = `
[ca]
basicConstraints = critical, CA:TRUE
[leaf]
basicConstraints = CA:FALSE
keyUsage = critical, digitalSignature
[tsa]
extendedKeyUsage = critical, timeStamping
[here]
serial = ./serial
signer_digest = sha256
default_policy = 1.2.3.4
digests = sha256
accuracy = secs:1
ess_cert_id_alg = sha256
`;

const identity = (key: Key): SignOptions => ({
  certificate: text(`${key}.crt`),
  privateKey: text(`${key}.key`),
});

const invoice: JsonDocument = {
  type: 'Document',
  title: 'Invoice',
  children: [{ type: 'Page', children: [{ type: 'Text', children: ['Total: 100'] }] }],
} as never;
const place = (signature = {}, more = {}) => renderToBuffer(invoice, { signature, ...more });

/** The CMS signature in `pdf`, with the zeros after it, and the bytes it signs. */
function parts(pdf: Uint8Array): { cms: Buffer; data: Buffer } {
  const bytes = Buffer.from(pdf);
  const range = /\/ByteRange\s*\[([\d ]+)\]/.exec(bytes.toString('latin1'))?.[1];
  const [, len = 0, next = 0] = (range ?? '').trim().split(/ +/).map(Number);
  return {
    cms: Buffer.from(bytes.toString('latin1', len + 1, next - 1), 'hex'),
    data: Buffer.concat([bytes.subarray(0, len), bytes.subarray(next)]),
  };
}

/** What `pdfsig` says of `pdf`, once `openssl` finds its signature valid under the test's authority. */
function check(pdf: Uint8Array): string {
  const { cms, data } = parts(pdf);
  writeFileSync(at('signed.pdf'), pdf);
  writeFileSync(at('cms.der'), read(cms.subarray(0, trimmed(cms)))[0]?.raw ?? '');
  writeFileSync(at('data'), data);
  openssl(
    'cms -verify -cades -binary -inform DER -in cms.der -content data -CAfile ca.crt -purpose any -out verified',
  );
  return execFileSync('pdfsig', ['-nocert', at('signed.pdf')], { encoding: 'utf8' });
}

/** The length of the element `cms` starts with, whose own length takes two bytes. */
const trimmed = (cms: Buffer) => {
  expect(cms[1]).toBe(0x82);
  return 4 + cms.readUInt16BE(2);
};

const failure = async (promise: Promise<unknown>): Promise<SignError> => {
  const e = await promise.then(
    () => undefined,
    (e: unknown) => e,
  );
  expect(e).toBeInstanceOf(SignError);
  return e as SignError;
};

describe.runIf(tools)('signPdf', () => {
  beforeAll(() => {
    dir = mkdtempSync(join(tmpdir(), 'inkoxide-sign-'));
    writeFileSync(at('extensions'), TSA);
    writeFileSync(at('serial'), '01');
    openssl(`genpkey ${KEYS.p256} -out ca.key`);
    openssl('req -new -x509 -key ca.key -out ca.crt -days 2 -subj /CN=Authority');
    for (const [name, key] of [...Object.entries(KEYS), ['tsa', KEYS.rsa]] as [string, string][]) {
      openssl(`genpkey ${key} -out ${name}.key`);
      openssl(`req -new -key ${name}.key -out ${name}.csr -subj /CN=${name}`);
      openssl(
        `x509 -req -in ${name}.csr -CA ca.crt -CAkey ca.key -days 2 -out ${name}.crt -extfile extensions -extensions ${name === 'tsa' ? 'tsa' : 'leaf'}`,
      );
    }
  }, 60_000);
  afterAll(() => rmSync(dir, { recursive: true, force: true }));

  it.each(['rsa', 'p256', 'p384', 'p521'] as const)('signs with a key of kind %s', async (key) => {
    const pdf = await place({ reason: 'Approved', location: 'Cluj' });
    const before = pdf.slice();
    const signed = await signPdf(pdf, identity(key));
    expect(pdf).toEqual(before);
    expect(signed).toHaveLength(pdf.length);
    const report = check(signed);
    expect(report).toContain('Signature Validation: Signature is Valid.');
    expect(report).toContain('Total document signed');
    expect(report).toContain('ETSI.CAdES.detached');
    const written = Buffer.from(signed).toString('latin1');
    expect(written).toContain('/Reason (Approved)');
    expect(written).toContain('/Location (Cluj)');
  });

  it('finds the signature not valid once the PDF changes', async () => {
    const signed = await signPdf(await place(), identity('p256'));
    const at = Buffer.from(signed).indexOf('/Producer') + 12;
    signed[at] = (signed[at] as number) ^ 1;
    expect(() => check(signed)).toThrow('verif');
  });

  it('signs an encrypted PDF', async () => {
    const pdf = await place({}, { encryption: { ownerPassword: 'owner' } });
    expect(check(await signPdf(pdf, identity('rsa')))).toContain('Signature is Valid');
  });

  it('puts the chain after the certificate in the PDF', async () => {
    const { certificate, privateKey } = identity('p256');
    const chain = `Subject: a line some tools write\n${certificate as string}\n${text('ca.crt')}`;
    const signed = await signPdf(await place(), { certificate: chain, privateKey });
    check(signed);
    const names = openssl('pkcs7 -inform DER -in cms.der -print_certs -noout').toString();
    expect(names.match(/subject=.*/g)).toHaveLength(2);
    expect((await failure(signPdf(await place(), { certificate: text('ca.crt'), privateKey }))).code).toBe(
      'KEY_MISMATCH',
    );
  });

  it('takes keys in the older forms, in PEM and in DER', async () => {
    openssl('pkey -in rsa.key -traditional -out rsa1.key');
    openssl('pkey -in p384.key -traditional -out sec1.key');
    openssl('pkey -in p256.key -outform DER -out p256.key.der');
    openssl('x509 -in p256.crt -outform DER -out p256.crt.der');
    expect(text('rsa1.key')).toContain('BEGIN RSA PRIVATE KEY');
    expect(text('sec1.key')).toContain('BEGIN EC PRIVATE KEY');
    check(await signPdf(await place(), { certificate: text('rsa.crt'), privateKey: text('rsa1.key') }));
    check(await signPdf(await place(), { certificate: text('p384.crt'), privateKey: text('sec1.key') }));
    const der = (name: string) => Buffer.from(text(name).replace(/-----.*-----|\s/g, ''), 'base64');
    check(await signPdf(await place(), { certificate: text('rsa.crt'), privateKey: der('rsa1.key') }));
    check(await signPdf(await place(), { certificate: text('p384.crt'), privateKey: der('sec1.key') }));
    check(
      await signPdf(await place(), {
        certificate: readFileSync(at('p256.crt.der')),
        privateKey: readFileSync(at('p256.key.der')),
      }),
    );
  });

  it('takes a CryptoKey, with the hash it has', async () => {
    const der = Uint8Array.from(atob(text('rsa.key').replace(/-----.*-----|\s/g, '')), (c) =>
      c.charCodeAt(0),
    );
    const key = (hash: string, name = 'RSASSA-PKCS1-v1_5') =>
      crypto.subtle.importKey('pkcs8', der, { name, hash }, false, ['sign']);
    const certificate = text('rsa.crt');
    const signed = await signPdf(await place(), { certificate, privateKey: await key('SHA-512') });
    expect(check(signed)).toContain('SHA-512');
    for (const other of [await key('SHA-1'), await key('SHA-256', 'RSA-PSS')]) {
      expect((await failure(signPdf(await place(), { certificate, privateKey: other }))).code).toBe(
        'BAD_KEY',
      );
    }
  });

  it.each([
    ['rsa', 'RSASSA-PKCS1-v1_5', 'SHA-256', 32, 'der'],
    ['p384', 'ECDSA', 'SHA-384', 48, 'der'],
    ['p521', 'ECDSA', 'SHA-512', 64, 'ieee-p1363'],
  ] as const)('signs with a function: %s, %s', async (key, algorithm, hash, size, dsaEncoding) => {
    const asked: SignRequest[] = [];
    const signed = await signPdf(await place(), {
      certificate: text(`${key}.crt`),
      privateKey: async (request) => {
        asked.push(request);
        return createSign(hash)
          .update(request.data)
          .sign({ key: text(`${key}.key`), dsaEncoding });
      },
    });
    check(signed);
    expect(asked).toHaveLength(1);
    expect(asked[0]).toMatchObject({ algorithm, hash });
    expect(asked[0]?.digest).toHaveLength(size);
  });

  it('says what is wrong with a key or a certificate, and never shows the key', async () => {
    openssl('pkey -in rsa.key -aes256 -passout pass:secret -out encrypted.key');
    openssl('pkcs8 -topk8 -in rsa.key -passout pass:secret -outform DER -out encrypted.der');
    openssl('genpkey -algorithm ED25519 -out ed.key');
    openssl('req -new -x509 -key ed.key -out ed.crt -days 2 -subj /CN=ed');
    const pdf = await place();
    const good = identity('rsa');
    for (const [options, code, message] of [
      [{ ...good, privateKey: text('encrypted.key') }, 'BAD_KEY', 'openssl pkey'],
      [{ ...good, privateKey: readFileSync(at('encrypted.der')) }, 'BAD_KEY', 'openssl pkey'],
      [{ ...good, privateKey: new Uint8Array([0x30, 5, 1]) }, 'BAD_KEY', 'could not be read'],
      [{ ...good, privateKey: text('p256.key') }, 'BAD_KEY', 'RSA key'],
      [{ ...good, privateKey: text('rsa.crt') }, 'BAD_KEY', 'BEGIN PRIVATE KEY'],
      [{ ...good, privateKey: text('tsa.key') }, 'KEY_MISMATCH', 'does not verify'],
      [{ ...good, privateKey: () => new Uint8Array(3) }, 'KEY_MISMATCH', 'does not verify'],
      [{ ...good, certificate: text('rsa.key') }, 'BAD_CERTIFICATE', 'BEGIN CERTIFICATE'],
      [{ ...good, certificate: new Uint8Array([0x30, 5, 1]) }, 'BAD_CERTIFICATE', 'could not be read'],
      [{ ...good, certificate: text('ed.crt') }, 'BAD_CERTIFICATE', 'P-256'],
    ] as [SignOptions, string, string][]) {
      const e = await failure(signPdf(pdf, options));
      expect(e.code).toBe(code);
      expect(e.message).toContain(message);
      expect(e.message).not.toMatch(/MII|secret/);
    }
  });

  it('needs a place that is free and large enough', async () => {
    const none = await failure(signPdf(await renderToBuffer(invoice), identity('rsa')));
    expect(none).toMatchObject({ code: 'NO_PLACE', message: expect.stringContaining('signature: {}') });
    const signed = await signPdf(await place(), identity('rsa'));
    expect((await failure(signPdf(signed, identity('rsa')))).code).toBe('ALREADY_SIGNED');
    const small = await failure(signPdf(await place({ reserve: 1024 }), identity('rsa')));
    expect(small).toMatchObject({ code: 'TOO_LARGE', message: expect.stringContaining('reserve: 2048') });
    check(await signPdf(await place({ reserve: 2048 }), identity('rsa')));
  });

  describe('with a timestamp server', () => {
    let server: Server;
    let url: string;
    let answer: (query: Buffer) => { status?: number; body: Uint8Array };
    let headers: Record<string, unknown>;
    const stamp = (query: Buffer) => {
      writeFileSync(at('query.tsq'), query);
      openssl(
        'ts -reply -config extensions -section here -queryfile query.tsq -signer tsa.crt -inkey tsa.key -out reply.tsr',
      );
      return { body: readFileSync(at('reply.tsr')) };
    };

    beforeAll(async () => {
      server = createServer((request, response) => {
        const chunks: Buffer[] = [];
        headers = request.headers;
        request.on('data', (c: Buffer) => chunks.push(c));
        request.on('end', () => {
          const { status = 200, body } = answer(Buffer.concat(chunks));
          response.writeHead(status).end(body);
        });
      });
      await new Promise<void>((done) => server.listen(0, '127.0.0.1', done));
      url = `http://127.0.0.1:${(server.address() as AddressInfo).port}/`;
    });
    afterAll(() => server.close());

    it('puts the time of the server in the signature', async () => {
      answer = stamp;
      const signed = await signPdf(await place(), {
        ...identity('p256'),
        timestamp: { url, headers: { authorization: 'Bearer token' } },
      });
      expect(check(signed)).toContain('Signature is Valid');
      expect(headers).toMatchObject({
        'content-type': 'application/timestamp-query',
        authorization: 'Bearer token',
      });
      const printed = openssl('cms -cmsout -print -inform DER -in cms.der').toString();
      expect(printed).toContain('id-smime-aa-timeStampToken');
      openssl('ts -reply -in reply.tsr -token_out -out token.der');
      openssl('ts -verify -queryfile query.tsq -in reply.tsr -CAfile ca.crt');
      expect(readFileSync(at('cms.der')).includes(readFileSync(at('token.der')))).toBe(true);
    });

    it('refuses an answer that is not the timestamp of the signature', async () => {
      const old = stamp(readFileSync(at('query.tsq')));
      for (const [reply, message] of [
        [() => old, 'something else'],
        [() => ({ status: 503, body: new Uint8Array() }), 'HTTP 503'],
        [() => ({ body: new TextEncoder().encode('<html>') }), 'could not be read'],
        [() => ({ body: Uint8Array.of(0x30, 5, 0x30, 3, 2, 1, 2) }), 'refused'],
      ] as [typeof answer, string][]) {
        answer = reply;
        const e = await failure(signPdf(await place(), { ...identity('p256'), timestamp: url }));
        expect(e.code).toBe('TIMESTAMP_FAILED');
        expect(e.message).toContain(message);
      }
      const nobody = signPdf(await place(), { ...identity('p256'), timestamp: 'http://127.0.0.1:1/' });
      expect((await failure(nobody)).message).toContain('could not be reached');
    });
  });
});

describe('DER', () => {
  const hex = (bytes: Uint8Array) => Buffer.from(bytes).toString('hex');

  it('writes the shortest form', () => {
    expect(hex(integer(Uint8Array.of(0, 0, 0x80)))).toBe('02020080');
    expect(hex(integer(new Uint8Array(4)))).toBe('020100');
    expect(hex(oid('1.2.840.113549.1.7.2'))).toBe('06092a864886f70d010702');
    expect(hex(setOf(oid('1.2.3'), oid('1.2'), integer(Uint8Array.of(5))))).toBe('310a02010506012a06022a03');
  });

  it('refuses what is cut short', () => {
    for (const bytes of [[0x30], [0x30, 2, 1], [0x30, 0x80, 0], [0x30, 0x84, 0xff, 0xff, 0xff, 0xff]]) {
      expect(() => read(Uint8Array.from(bytes))).toThrow('not DER');
    }
  });
});

it('has every export in its README', () => {
  const names = declared(new URL('../src/', import.meta.url), 'index.ts');
  expect(undocumented(names, [new URL('../README.md', import.meta.url)])).toEqual([]);
});
