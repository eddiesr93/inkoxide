"""Calls to the front end, and what they need: documents as JSON, and the files they hold as bytes."""

from __future__ import annotations

import base64
import json
import os
import threading
from collections.abc import Mapping
from dataclasses import dataclass
from decimal import Decimal
from pathlib import Path
from typing import Any

from . import _engine

_ASSETS = str(Path(__file__).parent / "assets")


@dataclass(frozen=True)
class Issue:
    """A problem of a document."""

    path: str
    """Where it is: ``children[0].children[2].className``."""
    message: str
    code: str | None = None
    component: str | None = None
    """The element it is in, with those around it: ``Document > Page > Text``."""


class InkoxideError(Exception):
    """Why something did not render. ``issues`` has every problem found, not only the first."""

    code: str
    path: str
    component: str | None
    issues: list[Issue]

    def __init__(
        self,
        message: str,
        code: str = "INTERNAL",
        path: str = "",
        component: str | None = None,
        issues: list[Issue] | None = None,
    ) -> None:
        super().__init__(message)
        self.code = code
        self.path = path
        self.component = component
        self.issues = issues or []


def issue(found: Mapping[str, Any]) -> Issue:
    return Issue(found["path"], found["message"], found.get("code"), found.get("component"))


class _FrontEnd:
    """The front end of this process: started by the first call, and again in a fork."""

    def __init__(self) -> None:
        self.lock = threading.Lock()
        self.started = False
        self.forked = False
        self.fonts: list[tuple[dict[str, Any], bytes]] = []

    def start(self) -> None:
        with self.lock:
            if self.started:
                return
            _engine.start(_ASSETS)
            for face, data in self.fonts:
                _call("registerFont", face, {"src": data})
            self.started = True

    def after_fork(self) -> None:
        self.lock = threading.Lock()
        self.forked = self.forked or self.started
        self.started = False


_front_end = _FrontEnd()
if hasattr(os, "register_at_fork"):
    os.register_at_fork(after_in_child=_front_end.after_fork)


def _call(name: str, args: Any, files: Mapping[str, bytes]) -> tuple[Any, bytes | None]:
    text, pdf = _engine.call(name, json.dumps(args), dict(files))
    answer = json.loads(text)
    if "error" not in answer:
        return answer["ok"], pdf
    error = answer["error"]
    raise InkoxideError(
        error["message"],
        error["code"],
        error.get("path") or "",
        error.get("component"),
        [issue(i) for i in error.get("issues") or []],
    )


def call(name: str, args: Any = None, files: Mapping[str, bytes] | None = None) -> tuple[Any, bytes | None]:
    _front_end.start()
    return _call(name, args, files or {})


def register_font(face: dict[str, Any], data: bytes) -> None:
    call("registerFont", face, {"src": data})
    _front_end.fonts.append((face, data))


def threads(asked: int | None) -> int | None:
    """The threads of a render. A fork does not have those its parent started, and does without."""
    return 1 if _front_end.forked else asked


def plain(document: Any, files: dict[str, bytes]) -> Any:
    """``document`` as JSON has it: the files in it, bytes or paths, go to ``files``, by the ids put in
    their place."""

    def value(v: Any) -> Any:
        if isinstance(v, Mapping):
            return {k: attachments(x) if k == "attachments" else value(x) for k, x in v.items()}
        if isinstance(v, (list, tuple)):
            return [value(x) for x in v]
        if isinstance(v, os.PathLike):
            v = Path(v).read_bytes()
        if isinstance(v, (bytes, bytearray, memoryview)):
            name = f"file-{len(files)}"
            files[name] = bytes(v)
            return name
        return str(v) if isinstance(v, Decimal) else v

    def attachments(v: Any) -> Any:
        return [attachment(f) for f in v] if isinstance(v, (list, tuple)) else v

    def attachment(f: Any) -> Any:
        if not isinstance(f, Mapping):
            return f
        data = f.get("data")
        if isinstance(data, os.PathLike):
            data = Path(data).read_bytes()
        if not isinstance(data, (bytes, bytearray, memoryview)):
            return f
        return {**f, "data": base64.b64encode(data).decode(), "encoding": "base64"}

    return value(document)
