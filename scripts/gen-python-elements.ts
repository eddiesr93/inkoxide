/** Writes packages/python/src/inkoxide/elements.py: a function for each element of a JSON document. */
import { writeFileSync } from 'node:fs';

import { ELEMENTS, type PropSchema, SVG_TEXT } from '../packages/json/src/elements.ts';

const OUT = new URL('../packages/python/src/inkoxide/elements.py', import.meta.url);
const WIDTH = 110;

/** Python's keywords that are names of props; PEP 8 puts an underscore after them. */
const KEYWORDS = new Set(['from', 'break', 'in', 'is', 'as', 'for', 'class', 'with', 'or', 'and', 'not']);

/** `className` as Python names it, `class_name`; `pdfUA` is `pdf_ua`. */
function pythonName(prop: string): string {
  const name = prop.replace(/([a-z0-9])([A-Z])/g, '$1_$2').toLowerCase();
  return KEYWORDS.has(name) ? `${name}_` : name;
}

function typesOf(schema: PropSchema): string[] {
  if (schema.enum) return [`Literal[${schema.enum.map(literal).join(', ')}]`];
  if (schema.anyOf) return schema.anyOf.flatMap(typesOf);
  if (schema.type === 'array') return [`Sequence[${typeOf(schema.items ?? {})}]`];
  const type = {
    string: 'str',
    number: 'float',
    integer: 'int',
    boolean: 'bool',
    object: 'Mapping[str, Any]',
  };
  return [schema.type ? type[schema.type] : 'Any'];
}

const literal = (value: string | number | boolean): string =>
  typeof value === 'boolean' ? (value ? 'True' : 'False') : JSON.stringify(value);

const typeOf = (schema: PropSchema): string => [...new Set(typesOf(schema))].join(' | ');

function propTypes(prop: string, schema: PropSchema): string[] {
  if (prop === 'style') return ['Style'];
  if (prop === 'src') return ['File'];
  if (prop === 'attachments') return ['Sequence[Mapping[str, Any]]'];
  return [...new Set(typesOf(schema))];
}

const wrap = (text: string, indent: string): string => {
  const lines: string[] = [];
  let line = indent;
  for (const word of text.split(' ')) {
    if (line.length + word.length > WIDTH && line.trim() !== '') {
      lines.push(line.trimEnd());
      line = indent;
    }
    line += `${word} `;
  }
  return [...lines, line.trimEnd()].join('\n');
};

/** The line of a parameter, over several when it is long, as `ruff format` breaks it. */
function parameter(name: string, types: string[], required: boolean): string {
  const all = required ? types : [...types, 'None'];
  const end = required ? ',' : ' = None,';
  const line = `    ${name}: ${all.join(' | ')}${end}`;
  if (line.length <= WIDTH) return line;
  const parts = all.map((type) =>
    type.startsWith('Literal[')
      ? `Literal[\n${type
          .slice('Literal['.length, -1)
          .split(', ')
          .map((value) => `        ${value},\n`)
          .join('')}    ]`
      : type,
  );
  return `    ${name}: ${parts.join('\n    | ')}${end}`;
}

const SRC = 'The bytes or the Path of a file, its id in images, or a data: URL.';

/** A description from the table, with the names Python has. */
const inPython = (text: string): string =>
  text
    .replace(/\bclassName\b/g, 'class_name')
    .replace(/\btrue\b/g, 'True')
    .replace(/\bfalse\b/g, 'False');

const names = new Map<string, string>();
const functions = Object.entries(ELEMENTS).map(([element, { description, props: own, required }]) => {
  const props = element === 'Text' ? { ...SVG_TEXT.props, ...own } : own;
  const ordered = Object.entries(props).toSorted(
    ([a], [b]) => Number(required.includes(b)) - Number(required.includes(a)),
  );
  const documented: string[] = [];
  const parameters = ordered.map(([prop, schema]) => {
    const name = pythonName(prop);
    if (name !== prop) names.set(name, prop);
    const text = prop === 'src' ? SRC : schema.description;
    if (text) documented.push(wrap(`${name}: ${inPython(text)}`, '    '));
    return parameter(name, propTypes(prop, schema), required.includes(prop));
  });
  const about = wrap(`"""${inPython(description)}`, '    ');
  return [
    `def ${element}(`,
    '    *children: Child,',
    ...parameters,
    ') -> Element:',
    ...(documented.length > 0 ? [about, '', ...documented, '    """'] : [`${about}"""`]),
    `    return _element("${element}", locals())`,
  ].join('\n');
});

writeFileSync(
  OUT,
  `"""The elements of a document. Each function gives a plain dict, the element as JSON has it.

Written by scripts/gen-python-elements.ts from the table of the JSON front end.
"""

from __future__ import annotations

import os
from collections.abc import Iterable, Mapping, Sequence
from decimal import Decimal
from typing import Any, Literal, TypeAlias

__all__ = [
    "Child",
    "Element",
    "File",
    "Style",
${Object.keys(ELEMENTS)
  .toSorted()
  .map((name) => `    "${name}",`)
  .join('\n')}
]

Element: TypeAlias = "dict[str, Any]"
Child: TypeAlias = "Element | str | int | float | Decimal | None | Literal[False] | Iterable[Child]"
"""What an element holds: elements, text, and lists of them. \`\`None\`\` and \`\`False\`\` are nothing."""
Style: TypeAlias = "Mapping[str, Any] | Sequence[Mapping[str, Any]]"
"""CSS properties, in camelCase: \`\`{"fontSize": 12, "backgroundColor": "#eee"}\`\`."""
File: TypeAlias = "str | bytes | os.PathLike[str]"
"""A file's bytes or its \`\`Path\`\`; text is an id in \`\`images\`\` or a \`\`data:\`\` URL."""

_PROPS = {
${[...names]
  .toSorted(([a], [b]) => (a < b ? -1 : 1))
  .map(([name, prop]) => `    "${name}": "${prop}",`)
  .join('\n')}
}


def _held(children: Iterable[Any]) -> list[Any]:
    out: list[Any] = []
    for child in children:
        if child is None or child is False:
            continue
        if isinstance(child, (str, int, float, Decimal, Mapping)):
            out.append(child)
        elif isinstance(child, Iterable) and not isinstance(child, (bytes, bytearray)):
            out.extend(_held(child))
        else:
            raise TypeError(f"an element holds elements, text and numbers, not {type(child).__name__}")
    return out


def _element(name: str, given: dict[str, Any]) -> Element:
    children = _held(given.pop("children"))
    props = {_PROPS.get(key, key): value for key, value in given.items() if value is not None}
    return {"type": name, **props, **({"children": children} if children else {})}


${functions.join('\n\n\n')}
`,
);
