export type SignErrorCode =
  /** The PDF has no place for a signature: render it with the option `signature`. */
  | 'NO_PLACE'
  /** The place for a signature is taken: the PDF is signed. */
  | 'ALREADY_SIGNED'
  /** The signature is larger than its place: render with a larger `signature.reserve`. */
  | 'TOO_LARGE'
  /** The certificate could not be read, or its key is of a kind that is not supported. */
  | 'BAD_CERTIFICATE'
  /** The private key could not be read, or is encrypted. */
  | 'BAD_KEY'
  /** The private key, or the `sign` function, is not of the certificate. */
  | 'KEY_MISMATCH'
  /** The timestamp server could not be reached, refused, or gave something else. */
  | 'TIMESTAMP_FAILED';

/** Why a PDF could not be signed. Its message never holds a key. */
export class SignError extends Error {
  override readonly name = 'SignError';
  readonly code: SignErrorCode;

  constructor(code: SignErrorCode, message: string, options?: ErrorOptions) {
    super(message, options);
    this.code = code;
  }
}
