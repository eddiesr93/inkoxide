from __future__ import annotations

import io
import json
import multiprocessing
import pathlib
import re
import subprocess
import sys
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
from decimal import Decimal

import pytest
from pypdf import PdfReader

import inkoxide
from inkoxide import (
    Cell,
    Document,
    Image,
    InkoxideError,
    Issue,
    Page,
    PageNumber,
    Path,
    PdfPages,
    Row,
    Svg,
    Table,
    Text,
    TotalPages,
    View,
    check,
    document_reference,
    document_schema,
    register_font,
    render,
    render_to_result,
)

REPO = pathlib.Path(__file__).parents[3]
IMAGES = REPO / "fixtures/images"
FONTS = REPO / "fixtures/fonts"


def words(pdf: bytes) -> list[str]:
    return [" ".join(page.extract_text().split()) for page in PdfReader(io.BytesIO(pdf)).pages]


def doc(*children, **props):
    return Document(Page(*children, class_name="p-10"), **props)


def test_renders_the_same_bytes_each_time():
    document = doc(Text("Hello ", Text("world", class_name="font-bold")), title="Greeting")
    pdf = render(document)
    assert pdf.startswith(b"%PDF-")
    assert words(pdf) == ["Hello world"]
    assert PdfReader(io.BytesIO(pdf)).metadata.title == "Greeting"
    assert render(document) == pdf
    assert render(json.dumps(document)) == pdf
    assert render(json.dumps(document).encode()) == pdf


def test_gives_the_pdf_that_node_gives(tmp_path):
    document = doc(
        View(Text("ışık i", class_name="uppercase"), Text(PageNumber(), " / ", TotalPages())),
        Table(
            [Row(Cell(f"Row {i}", class_name="p-2 border-b"), Cell(str(i))) for i in range(80)],
            columns=["1fr", 100],
        ),
        Text("A drawing"),
        Svg(
            Path(d="M0 0 L10 10", stroke="red"),
            Text("x", x=1, y=9),
            view_box="0 0 10 10",
            width=50,
            height=50,
        ),
        lang="tr",
    )
    script = f"""
        import {{ writeFileSync }} from 'node:fs';
        import {{ renderToBuffer }} from '{REPO}/packages/json/src/index.ts';
        writeFileSync('{tmp_path}/node.pdf', await renderToBuffer({json.dumps(document)}));
    """
    script_file = tmp_path / "render.mts"
    script_file.write_text(script)
    subprocess.run(["pnpm", "exec", "tsx", str(script_file)], cwd=REPO, check=True)
    assert render(document) == (tmp_path / "node.pdf").read_bytes()


def test_elements_are_dicts():
    assert Text("a", None, False, ["b", (Text("c"),)], Decimal("1.50"), 0) == {
        "type": "Text",
        "children": ["a", "b", {"type": "Text", "children": ["c"]}, Decimal("1.50"), 0],
    }
    assert View(class_name="p-2", break_="avoid", min_presence_ahead=3) == {
        "type": "View",
        "className": "p-2",
        "break": "avoid",
        "minPresenceAhead": 3,
    }
    assert words(render(doc(Text("Total ", Decimal("1.50"))))) == ["Total 1.50"]
    with pytest.raises(TypeError, match="not object"):
        Text(object())
    with pytest.raises(TypeError, match="colour"):
        Text("a", colour="red")


def test_every_element_has_a_function():
    names = [n for n, d in document_schema()["$defs"].items() if "type" in d.get("properties", {})]
    own = {document_schema()["$defs"][n]["properties"]["type"]["const"] for n in names if n != "Style"}
    assert own <= set(inkoxide.elements.__all__)
    assert set(inkoxide.__all__) <= set(dir(inkoxide))


def test_counts_pages_and_warns():
    long = [Text(f"Line {i}") for i in range(200)]
    result = render_to_result(doc(long, Text(TotalPages())))
    assert result.pages > 1
    assert words(result.pdf)[-1].endswith(str(result.pages))
    assert "Inter-Regular" in result.fonts
    assert result.warnings == []
    assert render_to_result(doc(Text("x", class_name="font-[Nowhere]"))).warnings
    [missing] = render_to_result(doc(Text("字"))).warnings
    assert missing.startswith("No font has 字 (U+5B57), in text in Inter-Regular:")


def test_finds_every_problem():
    document = doc(Text("a", class_name="text-lgg"), {"type": "Txt", "children": ["b"]})
    issues = check(document)
    assert [i.path for i in issues] == ["children[0].children[1].type"]
    assert any('use "Text"' in i.message for i in issues)
    assert all(isinstance(i, Issue) and i.message for i in issues)
    assert check(doc(Text("a"))) == []
    with pytest.raises(InkoxideError) as error:
        render(document)
    assert error.value.issues == issues
    assert error.value.path
    assert error.value.code == "TEMPLATE_ERROR"


@pytest.mark.parametrize(
    ("options", "path"),
    [({"threads": 0}, "options.threads"), ({"creation_date": "today"}, "options.creationDate")],
)
def test_refuses_a_bad_option(options, path):
    with pytest.raises(InkoxideError) as error:
        render(doc(Text("a")), **options)
    assert error.value.path == path


def test_writes_the_date():
    date = datetime(2026, 12, 22, 10, 30, tzinfo=timezone.utc)
    pdf = render(doc(Text("a")), creation_date=date)
    assert PdfReader(io.BytesIO(pdf)).metadata.creation_date == date


def test_images_from_paths_bytes_and_ids():
    path = next(IMAGES.glob("*.png"))
    from_path = render(doc(Image(src=path, class_name="w-20")))
    assert from_path == render(doc(Image(src=path.read_bytes(), class_name="w-20")))
    by_id = doc(Image(src="logo", class_name="w-20"))
    assert len(PdfReader(io.BytesIO(render(by_id, images={"logo": path}))).pages[0].images) == 1
    assert check(by_id) and not check(by_id, images={"logo": path})
    assert check(doc(Image(src=b"nothing", class_name="w-20")))[0].code == "INVALID_IMAGE"


def test_pages_of_a_pdf():
    terms = IMAGES / "terms.pdf"
    count = len(PdfReader(terms).pages)
    result = render_to_result(Document(Page(Text("Cover")), PdfPages(src=terms)))
    assert result.pages == count + 1


def test_attachments_and_standards():
    data = bytes(range(256))
    document = doc(
        Text("a"),
        pdf_a="3b",
        lang="en",
        title="t",
        attachments=[
            {"name": "raw.bin", "data": data, "mimeType": "application/octet-stream", "relationship": "data"},
            {"name": "note.txt", "data": "ă", "mimeType": "text/plain", "relationship": "source"},
        ],
    )
    files = PdfReader(io.BytesIO(render(document, creation_date="2026-01-01T00:00:00Z"))).attachments
    assert files == {"raw.bin": [data], "note.txt": ["ă".encode()]}


def test_passwords_with_random_keys():
    document = doc(Text("secret"), user_password="open", entropy=True)
    first, second = render(document), render(document)
    assert first != second
    for pdf in (first, second):
        assert re.search(rb"/Encrypt \d+ 0 R", pdf)


def test_registers_fonts():
    font = FONTS / "NotoSansHebrew-Regular.ttf"
    register_font("Own", font)
    register_font("Own", font)
    result = render_to_result(doc(Text("שלום", class_name="font-[Own]")))
    assert "Own-400" in result.fonts and result.warnings == []
    with pytest.raises(InkoxideError, match="could not be loaded"):
        register_font("Bad", b"not a font")


def test_a_registered_font_takes_the_place_of_a_bundled_one():
    document = doc(Text("mono", class_name="font-mono"))
    names = [render(document, compress=False)]
    register_font("Roboto Mono", FONTS / "Inter-Regular.ttf")
    names.append(render(document, compress=False))
    assert [b"+Inter-Regular" in pdf for pdf in names] == [False, True]


def test_describes_the_format():
    assert "Text" in document_reference()
    assert document_schema()["$defs"]["Page"]


def test_threads_render_side_by_side():
    def one(i: int) -> list[str]:
        return words(render(doc(Text(f"Number {i}")), threads=1))

    with ThreadPoolExecutor(8) as pool:
        assert list(pool.map(one, range(64))) == [[f"Number {i}"] for i in range(64)]


def test_leaves_the_gil():
    document = doc([Text(f"Line {i} " + "word " * 60) for i in range(4000)])
    stopped = 0.0
    done = threading.Event()

    def run() -> None:
        nonlocal stopped
        last = time.perf_counter()
        while not done.is_set():
            now = time.perf_counter()
            if now - last > 0.02:
                stopped += now - last
            last = now

    other = threading.Thread(target=run)
    other.start()
    start = time.perf_counter()
    render(document)
    took = time.perf_counter() - start
    done.set()
    other.join()
    assert stopped < took / 2


def _in_child(connection) -> None:
    connection.send(words(render(doc(Text("child", class_name="font-[Own]")))))


@pytest.mark.skipif(sys.platform == "win32", reason="Windows has no fork")
@pytest.mark.filterwarnings("ignore::DeprecationWarning")
def test_renders_in_a_fork():
    register_font("Own", FONTS / "NotoSansHebrew-Regular.ttf")
    render(doc([Text(f"Line {i}") for i in range(500)]))
    here, there = multiprocessing.Pipe()
    child = multiprocessing.get_context("fork").Process(target=_in_child, args=(there,))
    child.start()
    assert here.poll(20), "the fork hangs"
    assert here.recv() == ["child"]
    child.join()
