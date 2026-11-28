"""Page layout, styles and building blocks shared by the KasKold PDF guides."""
from __future__ import annotations

from pathlib import Path
from typing import Iterable, Sequence

from reportlab.lib import colors
from reportlab.lib.enums import TA_CENTER
from reportlab.lib.pagesizes import letter
from reportlab.lib.styles import ParagraphStyle, getSampleStyleSheet
from reportlab.lib.units import inch
from reportlab.platypus import (
    BaseDocTemplate,
    Frame,
    Image,
    KeepTogether,
    PageTemplate,
    Paragraph,
    Spacer,
    Table,
    TableStyle,
)

ROOT = Path(__file__).resolve().parents[3]
GUIDES = ROOT / "docs/guides"
LOGO = ROOT / "branding/source/kaskold-mark.png"
VERSION = "2.0.0"

PAGE_W, PAGE_H = letter
MARGIN_X = 0.58 * inch
MARGIN_TOP = 0.42 * inch
MARGIN_BOTTOM = 0.48 * inch
TEAL = colors.HexColor("#08B7C7")
BLUE = colors.HexColor("#118AEF")
INK = colors.HexColor("#111827")
BODY = colors.HexColor("#273449")
MUTED = colors.HexColor("#5F6C80")
PANEL = colors.HexColor("#EDF8FB")
HEADER = colors.HexColor("#08111D")
GRID = colors.HexColor("#AEBBCD")

styles = getSampleStyleSheet()
TITLE = ParagraphStyle(
    "KasKoldTitle",
    parent=styles["Title"],
    fontName="Helvetica-Bold",
    fontSize=21,
    leading=24,
    textColor=INK,
    alignment=TA_CENTER,
    spaceAfter=6,
)
SUBTITLE = ParagraphStyle(
    "KasKoldSubtitle",
    parent=styles["Normal"],
    fontName="Helvetica",
    fontSize=10.5,
    leading=13,
    textColor=BODY,
    alignment=TA_CENTER,
    spaceAfter=10,
)
H1 = ParagraphStyle(
    "KasKoldH1",
    parent=styles["Heading2"],
    fontName="Helvetica-Bold",
    fontSize=14.5,
    leading=17,
    textColor=INK,
    spaceBefore=7,
    spaceAfter=5,
)
BODY_STYLE = ParagraphStyle(
    "KasKoldBody",
    parent=styles["BodyText"],
    fontName="Helvetica",
    fontSize=9.1,
    leading=12.3,
    textColor=BODY,
    spaceAfter=4,
)
BULLET = ParagraphStyle(
    "KasKoldBullet",
    parent=BODY_STYLE,
    leftIndent=10,
    firstLineIndent=-7,
    bulletIndent=2,
    spaceAfter=3,
)
CALLOUT = ParagraphStyle(
    "KasKoldCallout",
    parent=BODY_STYLE,
    fontName="Helvetica-Bold",
    fontSize=8.9,
    leading=11.3,
    textColor=INK,
)
TABLE_HEAD = ParagraphStyle(
    "KasKoldTableHead",
    parent=BODY_STYLE,
    fontName="Helvetica-Bold",
    textColor=colors.white,
    fontSize=8.0,
    leading=10,
)
TABLE_CELL = ParagraphStyle(
    "KasKoldTableCell",
    parent=BODY_STYLE,
    fontSize=7.8,
    leading=9.8,
    spaceAfter=0,
)


def p(text: str, style=BODY_STYLE) -> Paragraph:
    return Paragraph(text, style)


def bullet(text: str) -> Paragraph:
    return Paragraph(f"- {text}", BULLET)


def section(number: int, title: str, body: Sequence[object]) -> list[object]:
    return [KeepTogether([p(f"{number}. {title}", H1), *body])]


def callout(text: str) -> Table:
    box = Table([[p(text, CALLOUT)]], colWidths=[PAGE_W - 2 * MARGIN_X])
    box.setStyle(TableStyle([
        ("BACKGROUND", (0, 0), (-1, -1), PANEL),
        ("BOX", (0, 0), (-1, -1), 0.8, BLUE),
        ("LEFTPADDING", (0, 0), (-1, -1), 8),
        ("RIGHTPADDING", (0, 0), (-1, -1), 8),
        ("TOPPADDING", (0, 0), (-1, -1), 6),
        ("BOTTOMPADDING", (0, 0), (-1, -1), 6),
    ]))
    return box


def data_table(headers: Sequence[str], rows: Sequence[Sequence[str]], widths: Sequence[float]) -> Table:
    data = [[p(h, TABLE_HEAD) for h in headers]]
    data += [[p(cell, TABLE_CELL) for cell in row] for row in rows]
    table = Table(data, colWidths=list(widths), repeatRows=1)
    table.setStyle(TableStyle([
        ("BACKGROUND", (0, 0), (-1, 0), HEADER),
        ("GRID", (0, 0), (-1, -1), 0.45, GRID),
        ("VALIGN", (0, 0), (-1, -1), "TOP"),
        ("LEFTPADDING", (0, 0), (-1, -1), 5),
        ("RIGHTPADDING", (0, 0), (-1, -1), 5),
        ("TOPPADDING", (0, 0), (-1, -1), 4),
        ("BOTTOMPADDING", (0, 0), (-1, -1), 4),
    ]))
    return table


def header_footer(canvas, doc) -> None:
    canvas.saveState()
    canvas.setStrokeColor(TEAL)
    canvas.setLineWidth(1.4)
    canvas.line(0, PAGE_H - 0.18 * inch, PAGE_W, PAGE_H - 0.18 * inch)
    canvas.setFont("Helvetica", 7)
    canvas.setFillColor(MUTED)
    canvas.drawString(MARGIN_X - 0.08 * inch, 0.22 * inch, f"KasKold {VERSION}")
    canvas.drawRightString(PAGE_W - MARGIN_X + 0.08 * inch, 0.22 * inch, f"Page {doc.page}")
    canvas.restoreState()


def title_block(title: str, subtitle: str) -> list[object]:
    logo = Image(str(LOGO), width=0.74 * inch, height=0.74 * inch)
    logo.hAlign = "CENTER"
    return [logo, Spacer(1, 4), p(title, TITLE), p(subtitle, SUBTITLE)]


def build(filename: str, title: str, subtitle: str, story: Iterable[object]) -> None:
    out = GUIDES / filename
    frame = Frame(
        MARGIN_X,
        MARGIN_BOTTOM,
        PAGE_W - 2 * MARGIN_X,
        PAGE_H - MARGIN_TOP - MARGIN_BOTTOM,
        id="main",
        topPadding=0,
        bottomPadding=0,
        leftPadding=0,
        rightPadding=0,
    )
    doc = BaseDocTemplate(
        str(out),
        pagesize=letter,
        title=title,
        author="KasKold Project",
        subject=subtitle,
        leftMargin=MARGIN_X,
        rightMargin=MARGIN_X,
        topMargin=MARGIN_TOP,
        bottomMargin=MARGIN_BOTTOM,
        invariant=True,
    )
    doc.addPageTemplates([PageTemplate(id="guide", frames=[frame], onPage=header_footer)])
    doc.build([*title_block(title, subtitle), *story])
