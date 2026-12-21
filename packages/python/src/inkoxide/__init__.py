"""PDFs from Python.

>>> from inkoxide import Document, Page, Text, render
>>> pdf = render(Document(Page(Text("Hello", class_name="text-2xl font-bold"), class_name="p-10")))
"""

from __future__ import annotations

import json
import os
import pathlib
from collections.abc import Mapping
from dataclasses import dataclass
from datetime import datetime
from typing import Any, Literal, TypeAlias

from . import _engine, _front_end, elements
from ._front_end import InkoxideError, Issue
from .elements import *  # noqa: F403
from .elements import Element

__version__ = _engine.__version__

__all__ = [
    "Element",
    "InkoxideError",
    "Issue",
    "RenderResult",
    "check",
    "document_reference",
    "document_schema",
    "register_font",
    "render",
    "render_to_result",
    *elements.__all__,
]

Source: TypeAlias = "Mapping[str, Any] | str | bytes"
"""A document: an element, or its JSON."""

_Data: TypeAlias = "bytes | os.PathLike[str]"


@dataclass(frozen=True)
class RenderResult:
    """A PDF, and what its render found."""

    pdf: bytes
    pages: int
    warnings: list[str]
    """What the PDF looks fine without: a font that is not registered, a character no font has."""
    fonts: list[str]


def render(
    document: Source,
    *,
    images: Mapping[str, _Data] | None = None,
    creation_date: datetime | str | None = None,
    threads: int | None = None,
    compress: bool = True,
    subset_fonts: bool = True,
) -> bytes:
    """The PDF of ``document``.

    ``images`` are files by the ids ``src`` names. ``creation_date`` is written in the PDF; without
    it the same document gives the same bytes. ``threads`` is how many cores the render may use: all
    of them by default.

    Other threads run meanwhile: in ``asyncio``, ``await asyncio.to_thread(render, document)``.

    Raises ``InkoxideError`` for a document that is not valid, with every problem in ``issues``.
    """
    return render_to_result(
        document,
        images=images,
        creation_date=creation_date,
        threads=threads,
        compress=compress,
        subset_fonts=subset_fonts,
    ).pdf


def render_to_result(
    document: Source,
    *,
    images: Mapping[str, _Data] | None = None,
    creation_date: datetime | str | None = None,
    threads: int | None = None,
    compress: bool = True,
    subset_fonts: bool = True,
) -> RenderResult:
    """``render``, with the page count, the warnings and the fonts of the PDF."""
    if isinstance(creation_date, datetime):
        creation_date = creation_date.astimezone().isoformat(timespec="seconds")
    options = {
        "creationDate": creation_date,
        "threads": _front_end.threads(threads),
        "compress": compress,
        "subsetFonts": subset_fonts,
    }
    args, files = _arguments(document, images)
    found, pdf = _front_end.call("render", {**args, "options": options}, files)
    assert pdf is not None
    return RenderResult(pdf, found["pages"], found["warnings"], found["fonts"])


def check(document: Source, *, images: Mapping[str, _Data] | None = None) -> list[Issue]:
    """Every problem of ``document``, each with its path and what was probably meant; none when it renders."""
    args, files = _arguments(document, images)
    options = {"threads": _front_end.threads(None)}
    found, _ = _front_end.call("check", {**args, "options": options}, files)
    return [_front_end.issue(i) for i in found]


def register_font(
    family: str,
    src: _Data,
    *,
    weight: int | str | tuple[int, int] = 400,
    style: Literal["normal", "italic"] = "normal",
    stretch: float | str | tuple[float, float] = 100,
) -> None:
    """Adds a TrueType, OpenType, WOFF or WOFF2 font, for every later render.

    Use it as ``class_name="font-[Family]"`` or ``style={"fontFamily": "Family"}``. A family has a
    face for each weight and style; a variable font takes a range of weights, ``(100, 900)``.
    """
    face = {"family": family, "fontWeight": weight, "fontStyle": style, "fontStretch": stretch}
    _front_end.register_font(face, _read(src))


def document_reference() -> str:
    """The format of documents, in Markdown: what to give a model that writes them as JSON."""
    reference: str = _front_end.call("reference")[0]
    return reference


def document_schema() -> dict[str, Any]:
    """The JSON Schema (2020-12) of documents."""
    schema: dict[str, Any] = _front_end.call("schema")[0]
    return schema


def _read(file: _Data) -> bytes:
    return pathlib.Path(file).read_bytes() if isinstance(file, os.PathLike) else bytes(file)


def _arguments(
    document: Source, images: Mapping[str, _Data] | None
) -> tuple[dict[str, Any], dict[str, bytes]]:
    if isinstance(document, (str, bytes)):
        document = json.loads(document)
    files = {name: _read(file) for name, file in (images or {}).items()}
    # Random bytes for `Document(entropy=True)`, whose keys then differ each time.
    return {"document": _front_end.plain(document, files), "entropy": list(os.urandom(32))}, files
