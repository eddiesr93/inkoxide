#!/usr/bin/env python3
"""Generates fixtures/docs/columns.json and fixtures/docs/footnotes.json:
content cut into the columns of a page and then those of the next, and what
goes with it. The first has columns over two pages with a line between them,
a heading, a card and a table with a header row in them, a column break,
columns as many as fit, and boxes that have their padding, borders and
corners on every page. The second has footnotes called in paragraphs, side
by side, in a table and in columns, one that has no room on its page, and
another line above them."""
from common import ACCENT, INK, R, B, box, edges, run, text, write

FONTS = [{"id": R, "family": "Inter"}, {"id": B, "family": "Inter", "weight": 700}]
PAGE = {"width": 360, "height": 300}
SENTENCE = (
    "A page holds what fits on it, and the rest goes on: down the next column, "
    "then to the first of the next page. "
)


def heading(level, s, brk=None):
    t = text(run(s, B, 14 - level), brk=brk, margin={"top": 2, "bottom": 4})
    t["role"] = f"h{level}"
    return t


def para(s, **style):
    return text(run(s, size=8), margin={"bottom": 5}, **style)


def cell(*runs):
    style = {"padding": edges(3), "borderWidth": edges(0.5)}
    return {"style": style, "children": [text(*runs)]}


def table(rows):
    header = {"cells": [cell(run("Item", B, 8)), cell(run("Amount", B, 8))]}
    return {
        "type": "table",
        "columns": [{"width": "1fr"}, {"width": "1fr"}],
        "headerRows": 1,
        "rows": [header, *rows],
    }


def document(title, *pages):
    return {
        "version": 2,
        "meta": {"title": title, "lang": "en"},
        "fonts": FONTS,
        "pages": list(pages),
    }


def page(*children, **more):
    return {"size": PAGE, "margin": edges(24), **more, "children": list(children)}


def columns():
    card = box(
        text(run("A card stays whole in its column.", size=8)),
        brk={"inside": "avoid"},
        padding=edges(6),
        margin={"bottom": 5},
        borderRadius=4,
        backgroundColor=[0.91, 0.94, 1, 1],
    )
    amounts = [
        {"cells": [cell(run(f"Row {k}", size=8)), cell(run(f"{k * 12}.00", size=8))]}
        for k in range(1, 9)
    ]
    article = box(
        *[para(SENTENCE * 2) for _ in range(3)],
        heading(2, "A heading"),
        *[para(SENTENCE * 2) for _ in range(2)],
        card,
        para(SENTENCE * 2),
        table(amounts),
        columnCount=3,
        columnGap=12,
        columnRule={"width": 0.5, "color": ACCENT},
        margin={"bottom": 10},
    )
    broken = box(
        para("The first column ends here."),
        text(run("The second starts with this.", size=8), brk={"before": "column"}),
        columnWidth=120,
        columnGap=16,
        columnRule={"width": 1, "style": "dashed"},
        padding=edges(8),
        borderWidth=edges(1),
    )
    cloned = box(
        para(SENTENCE * 8),
        box(
            para(SENTENCE * 6),
            boxDecorationBreak="clone",
            padding=edges(8),
            backgroundColor=[1, 0.96, 0.85, 1],
        ),
        boxDecorationBreak="clone",
        padding=edges(10),
        borderWidth=edges(1.5),
        borderColor=ACCENT,
        borderRadius=8,
    )
    write(
        "columns",
        document("Columns", page(heading(1, "Columns"), article, broken), page(cloned)),
    )


def footnotes():
    count = 0

    def mark(s, note):
        nonlocal count
        count += 1
        small = {"font": R, "size": 5.5, "verticalAlign": "super"}
        body = text(
            {"text": f"{count} ", **small, "color": INK}, run(note, size=6.5), lineHeight=1.3
        )
        return [run(s, size=8), {"text": str(count), **small, "color": ACCENT, "footnote": body}]

    def noted(*parts, **style):
        return text(*parts, margin={"bottom": 5}, **style)

    texts = [
        noted(
            *mark(SENTENCE, "A footnote is at the bottom of the page of its mark."),
            *mark(SENTENCE * 2, "The next one is below it, " + SENTENCE * 2),
            run(SENTENCE, size=8),
        )
        for _ in range(3)
    ]
    beside = box(
        *[
            noted(run(SENTENCE * 2, size=8), *mark("side by side", note), flexGrow=1, flexBasis=0)
            for note in ("On the left.", "On the right.")
        ],
        flexDirection="row",
        columnGap=12,
    )
    rows = [
        {"cells": [cell(run(f"Row {k}", size=8)), cell(*mark(f"{k * 12}.00", "In a cell."))]}
        for k in range(1, 6)
    ]
    article = box(
        *[noted(*mark(SENTENCE * 2, "From a column, as wide as the page.")) for _ in range(4)],
        columnCount=2,
        columnGap=12,
    )
    late = noted(*mark("A long one goes on the next page when this has no room: ", SENTENCE * 9))
    write(
        "footnotes",
        document(
            "Footnotes",
            page(heading(1, "Footnotes"), *texts, beside),
            page(
                heading(1, "In a table and in columns"),
                table(rows),
                article,
                para(SENTENCE * 5),
                late,
                footnoteRule={"width": 1, "color": ACCENT},
            ),
        ),
    )


columns()
footnotes()
