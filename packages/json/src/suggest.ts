/** The nearest of `names` to `word`, when it is near enough to be what was meant. */
export function nearest(word: string, names: Iterable<string>): string | undefined {
  const wanted = word.toLowerCase();
  let best: string | undefined;
  let least = Math.max(1, Math.floor(word.length / 3)) + 1;
  for (const name of names) {
    const d = distance(wanted, name.toLowerCase(), least);
    if (d < least) {
      least = d;
      best = name;
    }
  }
  return best;
}

/** How many letters to add, drop, change or swap to get from `a` to `b`; `most` or more is `most`. */
function distance(a: string, b: string, most: number): number {
  if (Math.abs(a.length - b.length) >= most) return most;
  let before: number[] = [];
  let last = Array.from({ length: b.length + 1 }, (_, j) => j);
  for (let i = 1; i <= a.length; i++) {
    const row = [i];
    for (let j = 1; j <= b.length; j++) {
      const same = a[i - 1] === b[j - 1] ? 0 : 1;
      let d = Math.min((last[j] ?? 0) + 1, (row[j - 1] ?? 0) + 1, (last[j - 1] ?? 0) + same);
      if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) {
        d = Math.min(d, (before[j - 2] ?? 0) + 1);
      }
      row.push(d);
    }
    before = last;
    last = row;
  }
  return Math.min(last[b.length] ?? most, most);
}

/** The component meant by a name of HTML or of another library, in lower case. */
const ELEMENT_ALIASES: Readonly<Record<string, string>> = {
  a: 'Link',
  box: 'View',
  container: 'View',
  div: 'View',
  section: 'View',
  stack: 'View',
  column: 'View',
  hr: 'View',
  divider: 'View',
  p: 'Text',
  span: 'Text',
  paragraph: 'Text',
  heading: 'Text',
  title: 'Text',
  h1: 'Text',
  h2: 'Text',
  h3: 'Text',
  h4: 'Text',
  h5: 'Text',
  h6: 'Text',
  strong: 'Text',
  b: 'Text',
  img: 'Image',
  tr: 'Row',
  tablerow: 'Row',
  td: 'Cell',
  th: 'Cell',
  tablecell: 'Cell',
  input: 'TextField',
  textinput: 'TextField',
  signature: 'SignatureField',
  dropdown: 'Select',
  qr: 'QRCode',
};

/** The component `name` was meant to be. */
export function elementFor(name: string, components: Iterable<string>): string | undefined {
  const alias = name.toLowerCase();
  return Object.hasOwn(ELEMENT_ALIASES, alias) ? ELEMENT_ALIASES[alias] : nearest(name, components);
}

/** What to write instead of a prop of another library, by its name. */
const PROP_ADVICE: Readonly<Record<string, string>> = {
  props: 'write the props on the element itself, next to "type"',
  class: 'use "className"',
  content: 'use "children"',
  text: 'use "children"',
  value: 'use "children"',
  render: 'a JSON document has no functions; use PageNumber and TotalPages for page numbers',
};

/** What to write instead of the unknown prop `prop` of an element that takes `props`. */
export function propAdvice(prop: string, props: readonly string[]): string | undefined {
  if (Object.hasOwn(PROP_ADVICE, prop)) return PROP_ADVICE[prop];
  const near = nearest(prop, [...props, 'children']);
  return near && `did you mean "${near}"?`;
}
