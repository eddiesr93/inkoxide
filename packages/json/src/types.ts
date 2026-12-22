import type { AttachmentFile, ImageRequest, PropsByComponent, SvgTextProps, TextProps } from '@inkoxide/tree';

/** Every key of a type, also those only some members of a union have. */
export type AllKeys<T> = T extends unknown ? keyof T : never;

type OmitEach<T, K extends PropertyKey> = T extends unknown ? Omit<T, K> : never;

/**
 * The components a JSON document does not have: `Canvas` draws with a function, and `Field` and
 * `TextInput` are other names of the field components.
 */
type NotInJson = 'Canvas' | 'Field' | 'TextInput';

/** The components of a JSON document, by the `type` of their element. */
export type JsonComponent = Exclude<keyof PropsByComponent, NotInJson>;

/** Props that are functions or bytes, which JSON has not. */
type NotJson = 'children' | 'render' | 'hyphenationCallback';

/** A file a `Document` carries. */
export interface JsonAttachment extends Omit<AttachmentFile, 'data'> {
  /** The text of the file or, with `encoding: 'base64'`, its bytes. */
  data: string;
  encoding?: 'base64';
}

/** What replaces the props that take more than JSON has. */
interface JsonOnly {
  Document: { entropy?: boolean; attachments?: readonly JsonAttachment[] };
  Image: { src: string | ImageRequest };
  ImageBackground: { src: string | ImageRequest };
  PdfPages: { src: string | ImageRequest };
  /** `type` names the element, so what a barcode encodes with is `symbology`. */
  Barcode: { symbology: PropsByComponent['Barcode']['type'] };
}

type Replaced<K extends JsonComponent> = K extends keyof JsonOnly
  ? keyof JsonOnly[K] | (K extends 'Barcode' ? 'type' : never)
  : never;

/** The props of a component in a JSON document: those of the front ends, without functions and bytes. */
export type JsonProps<K extends JsonComponent> = (K extends 'PageNumber' | 'TotalPages'
  ? unknown
  : K extends 'Text'
    ? OmitEach<TextProps, NotJson> | OmitEach<SvgTextProps, NotJson>
    : OmitEach<PropsByComponent[K], NotJson | Replaced<K>>) &
  (K extends keyof JsonOnly ? JsonOnly[K] : unknown);

/** What an element holds. `null`, `true` and `false` render nothing, as in JSX. */
export type JsonChild = JsonElement | string | number | boolean | null;

/** An element of a JSON document: its component's name, its props and its children. */
export type JsonElement = {
  [K in JsonComponent]: { type: K; children?: JsonChild | JsonChild[] } & JsonProps<K>;
}[JsonComponent];

/** A whole document: its top element. */
export type JsonDocument = Extract<JsonElement, { type: 'Document' }>;
