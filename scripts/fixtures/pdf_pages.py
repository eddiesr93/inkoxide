#!/usr/bin/env python3
"""Generates fixtures/images/terms.pdf, a PDF file of three pages, and
fixtures/docs/pdf-pages.json, which shows them as images and as pages. The
file is written by hand, for what another writer may do: the size and the
resources in the page tree, a page on its side, content in parts, a hidden
layer and a field whose appearance the page needs."""
import zlib

import common
from common import INK, box, run, text, write


def stream(data, more=""):
    packed = zlib.compress(data.encode(), 9)
    head = f"<< {more} /Filter /FlateDecode /Length {len(packed)} >>\nstream\n"
    return head.encode() + packed + b"\nendstream"


def bars(count, gray):
    lines = [f"20 {180 - 14 * i} {120 - 25 * (i % 3)} 6 re f" for i in range(count)]
    return f"{gray} g\n" + "\n".join(lines) + "\n"


FRAME = "0.16 0.36 0.86 RG 3 w 10 10 140 200 re S\n"
ARROW = "0.86 0.2 0.2 rg 80 205 m 95 190 l 65 190 l f\n"
OBJECTS = [
    "<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [9 0 R] /D << /OFF [9 0 R] >> >> >>",
    "<< /Type /Pages /Count 3 /Kids [3 0 R 4 0 R 5 0 R] /MediaBox [0 0 160 220]"
    " /Resources << /XObject << /Mark 8 0 R >> /Properties << /Draft 9 0 R >> >> >>",
    "<< /Type /Page /Parent 2 0 R /Contents [6 0 R 7 0 R] /Annots ["
    "<< /Type /Annot /Subtype /Widget /FT /Btn /Rect [110 20 140 50] /AS /Yes"
    " /AP << /N << /Yes 8 0 R >> >> >>] >>",
    "<< /Type /Page /Parent 2 0 R /Rotate 90 /Contents 10 0 R >>",
    "<< /Type /Page /Parent 2 0 R /CropBox [0 110 160 220] /Contents 10 0 R >>",
    stream(FRAME + "q " + bars(9, "0.6")),
    stream("Q /OC /Draft BDC 1 0 0 rg 0 0 160 220 re f EMC"),
    stream(
        "0.1 0.6 0.3 rg 0 0 10 10 re f 1 g 2 2 6 6 re f",
        "/Type /XObject /Subtype /Form /BBox [0 0 10 10]",
    ),
    "<< /Type /OCG /Name (Draft) >>",
    stream(FRAME + ARROW + bars(6, "0.3") + "q 4 0 0 4 100 30 cm /Mark Do Q"),
]


def pdf():
    out, at = b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n", []
    for i, o in enumerate(OBJECTS, 1):
        at.append(len(out))
        body = o if isinstance(o, bytes) else o.encode()
        out += b"%d 0 obj\n" % i + body + b"\nendobj\n"
    xref = len(out)
    out += b"xref\n0 %d\n0000000000 65535 f \n" % (len(at) + 1)
    out += b"".join(b"%010d 00000 n \n" % a for a in at)
    out += b"trailer\n<< /Size %d /Root 1 0 R >>\n" % (len(at) + 1)
    return out + b"startxref\n%d\n%%%%EOF\n" % xref


def image(page, **style):
    return {
        "type": "image",
        "src": "terms",
        "page": page,
        "alt": f"Page {page} of the terms",
        "style": style,
    }


def label(s):
    return text(run(s, size=9), margin={"bottom": 4})


SMALL = {"width": 260, "height": 300}
FRAMED = {"borderWidth": 1, "borderColor": INK}
FOOTER = text(
    {**run(""), "kind": "pageNumber"},
    run(" of the document"),
    padding={"left": 10, "bottom": 4},
)
del FOOTER["runs"][0]["text"]

(common.ROOT / "fixtures/images/terms.pdf").write_bytes(pdf())
PAGES = [
    {
        "size": SMALL,
        "margin": common.edges(16),
        "children": [
            label("As images"),
            box(
                image(1, width=80, **FRAMED),
                image(2, width=80, **FRAMED),
                image(3, width=40, height=40, borderRadius=20),
                flexDirection="row",
                alignItems="flex-start",
                columnGap=8,
            ),
            label("As they are"),
            image(3, width=100),
        ],
    },
    {"pdf": {"src": "terms", "alt": "The terms"}, "footer": FOOTER},
    {"pdf": {"src": "terms", "from": 2, "to": 2, "alt": "The second page again"}},
]
write(
    "pdf-pages",
    {
        "version": 2,
        "meta": {"title": "Pages of a PDF", "lang": "en"},
        "fonts": common.FONTS[:1],
        "pages": PAGES,
    },
)
