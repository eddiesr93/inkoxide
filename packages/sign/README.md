# @inkoxide/sign

Digital signatures for PDFs made with [Inkoxide](https://github.com/eddiesr93/inkoxide): PAdES, with
your own key or one that stays in a key service, and timestamps. It runs in Node, in browsers and on
edge runtimes, and has no dependencies.

```sh
npm install @inkoxide/sign
```

Render with a place for the signature, then sign:

```tsx
import { readFile, writeFile } from 'node:fs/promises';
import { renderToBuffer } from '@inkoxide/react';
import { signPdf } from '@inkoxide/sign';

const pdf = await renderToBuffer(<Contract />, { signature: { reason: 'Approved' } });

const signed = await signPdf(pdf, {
  certificate: await readFile('certificate.pem'),
  privateKey: await readFile('key.pem'),
});
await writeFile('contract.pdf', signed);
```

The signature covers the whole file: a viewer shows any change made after it. Whether a viewer
trusts the signer depends on the certificate, which comes from an authority the viewer knows.

## The place

`signature` is a render option of every front end:

| | |
|---|---|
| `field` | The name of the `<SignatureField>` to sign. By default the first of the document, or without one a field that no page shows |
| `name`, `reason`, `location`, `contact` | What the signature says about itself |
| `date` | When it is signed: a `Date` or an RFC 3339 string. By default now |
| `reserve` | Bytes for the signature, 16,384 by default |

A signature draws nothing. To show who signed, draw it on the page like anything else, over the
`<SignatureField>` or beside it.

A PDF takes one signature. It can be encrypted, PDF/A or PDF/UA, and stays so.

## The key

`signPdf(pdf, options)` takes `SignOptions`:

| `SignOptions` | |
|---|---|
| `certificate` | The signer's certificate, PEM or DER. PEM may hold the rest of its chain after it |
| `privateKey` | The key: PEM or DER, a `CryptoKey`, or a function that signs |
| `timestamp` | A timestamp server, or its URL |

RSA, P-256, P-384 and P-521 keys work. An encrypted key does not: decrypt it first, with
`openssl pkey -in key.pem -out plain.pem`. From a `.p12` or `.pfx` file:

```sh
openssl pkcs12 -in signer.p12 -nodes -nocerts -out key.pem
openssl pkcs12 -in signer.p12 -nokeys -out certificate.pem
```

For a key that never leaves a key service or a card, give a function, a `SignFunction`. It gets a
`SignRequest`: the `data` to sign, its `digest` for a service that signs hashes, the `hash` (a `Hash`,
such as `SHA-256`) and the `algorithm`, `RSASSA-PKCS1-v1_5` or `ECDSA`. It returns the signature. With AWS KMS:

```ts
const signed = await signPdf(pdf, {
  certificate,
  privateKey: async ({ digest }) => {
    const { Signature } = await kms.send(
      new SignCommand({
        KeyId: 'alias/contracts',
        Message: digest,
        MessageType: 'DIGEST',
        SigningAlgorithm: 'RSASSA_PKCS1_V1_5_SHA_256',
      }),
    );
    return Signature!;
  },
});
```

## Timestamps

Without a timestamp, the time of signing is only what the signer's clock said, and the signature may
stop being valid when the certificate expires. With one, a server attests the time (RFC 3161):

```ts
await signPdf(pdf, { certificate, privateKey, timestamp: 'https://timestamp.example.com' });
```

The server gets a hash of the signature, nothing of the document. A `TimestampServer`,
`{ url, headers, timeoutMs }`, adds headers and a time limit, 10 seconds by default.

The signature is PAdES B-B, and B-T with a timestamp. The levels for long-term validation (B-LT and
B-LTA) are not written.

## Errors

What goes wrong is a `SignError`, with a `code` (`SignErrorCode`):

| `code` | |
|---|---|
| `NO_PLACE` | The PDF was not rendered with `signature` |
| `ALREADY_SIGNED` | The PDF is signed |
| `TOO_LARGE` | The signature needs a larger `signature.reserve` |
| `BAD_CERTIFICATE`, `BAD_KEY` | It could not be read, or is of a kind that is not supported |
| `KEY_MISMATCH` | The key is not the certificate's |
| `TIMESTAMP_FAILED` | The timestamp server could not be reached or refused |

## Licence

MIT.
