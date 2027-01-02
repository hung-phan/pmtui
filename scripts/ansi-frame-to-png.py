#!/usr/bin/env python3
"""Turn one UI-gallery ANSI capture into a PNG, cell by cell.

The image is 1:1 WITH THE SHIPPED DASHBOARD BY CONSTRUCTION, the same claim
`ansi-frames-to-html.py` makes and for the same reason: every cell comes from a frame
`pmtui` actually painted. Nothing here is hand-drawn, so a README image cannot drift from
the product — re-run it after a UI change and the image is current again.

    scripts/pmtui-dogfood.sh --size 120x32 --quiet
    scripts/ansi-frame-to-png.py target/pmtui-ui/<stamp>/120x32-main.ansi docs/Sessions.png

A PNG rather than a browser screenshot of the HTML page, because a screenshot needs a
person with a browser and cannot be re-made by the next agent. Only truecolor SGR is
handled (`38;2;r;g;b` / `48;2;r;g;b`) plus bold, dim, reverse and reset — that is all
ratatui emits for these themes, which is also what the HTML script assumes.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

SGR = re.compile(r"\x1b\[([0-9;]*)m")

# The theme's own page colour, for cells no SGR ever touched. Read off the frames rather
# than guessed: an unstyled cell in these captures is the terminal default, and the
# dashboard paints its background over every rect it owns.
DEFAULT_BG = (26, 27, 38)
DEFAULT_FG = (192, 202, 245)

# The cell box. Every glyph is placed ABSOLUTELY at `PAD + x * CELL_W`, so a cell narrower than the
# face's real advance (Menlo is 13.25 at size 22) costs a slight overhang rather than cumulative
# drift. Keep it integral: a fractional box would put the same character on different subpixels.
FONT_SIZE = 22
CELL_W = 13
CELL_H = 28
PAD = 16

FONT_CANDIDATES = [
    ("/System/Library/Fonts/Menlo.ttc", 0),
    ("/System/Library/Fonts/Menlo.ttc", 1),
    ("/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf", 0),
    ("/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf", 0),
    # Fedora/Amazon Linux put the same faces under a per-family directory, so a Debian-only list
    # left this script unable to draw anything at all on the devbox it is re-made on.
    ("/usr/share/fonts/dejavu-sans-mono-fonts/DejaVuSansMono.ttf", 0),
    ("/usr/share/fonts/liberation-mono-fonts/LiberationMono-Regular.ttf", 0),
]

# A terminal falls back per glyph; PIL does not, so a character the mono face lacks would be drawn
# as .notdef — a tofu box where the dashboard shows `⧗`. Covered by asking the font's own cmap.
FALLBACK_CANDIDATES = [
    "/System/Library/Fonts/Apple Symbols.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf",
]


def coverage(path: str, index: int) -> set[int]:
    """The code points `path` can actually draw, or an empty set when that cannot be read (in
    which case nothing falls back and the output is exactly what it was before)."""
    try:
        from fontTools.ttLib import TTCollection, TTFont

        font = (
            TTCollection(path).fonts[index]
            if path.endswith(".ttc")
            else TTFont(path, fontNumber=index)
        )
        return set(font.getBestCmap())
    except Exception:
        return set()


class Faces:
    """The regular and bold faces, plus the symbol fallback. Bold is a real face where the family
    ships one in the SAME file (macOS `.ttc`, where it is the next index) — the dashboard carries
    severity in weight as well as hue, so a fake bold would lose a signal. Where bold is a separate
    FILE, as on most Linux installs, the load raises and bold degrades to regular; add that path to
    `FONT_CANDIDATES` as its own entry if the weight matters there."""

    def __init__(self) -> None:
        self.regular = self.bold = self.fallback = None
        self.regular_cov: set[int] = set()
        self.bold_cov: set[int] = set()
        for path, index in FONT_CANDIDATES:
            if not Path(path).exists():
                continue
            try:
                self.regular = ImageFont.truetype(path, FONT_SIZE, index=index)
            except OSError:
                continue
            self.regular_cov = coverage(path, index)
            try:
                self.bold = ImageFont.truetype(path, FONT_SIZE, index=index + 1)
                self.bold_cov = coverage(path, index + 1)
            except OSError:
                self.bold, self.bold_cov = self.regular, self.regular_cov
            break
        if self.regular is None:
            raise SystemExit("no monospace font found; add one to FONT_CANDIDATES")
        if self.bold is None:
            self.bold, self.bold_cov = self.regular, self.regular_cov
        for path in FALLBACK_CANDIDATES:
            if Path(path).exists():
                try:
                    self.fallback = ImageFont.truetype(path, FONT_SIZE)
                except OSError:
                    continue
                break

    def pick(self, ch: str, is_bold: bool) -> ImageFont.FreeTypeFont:
        """A terminal falls back PER FACE, not per family, and Menlo BOLD has no box-drawing
        glyphs at all (measured: `┌` is in Regular's cmap and not in Bold's). So a bold
        border drew .notdef — a card's whole frame as tofu — until the weight itself yielded.
        Within the family first, since it keeps the cell metrics; the symbol face only after."""
        if is_bold:
            if not self.bold_cov or ord(ch) in self.bold_cov:
                return self.bold
            if ord(ch) in self.regular_cov:
                return self.regular
            return self.fallback or self.bold
        if self.regular_cov and ord(ch) not in self.regular_cov:
            return self.fallback or self.regular
        return self.regular


class Pen:
    """The SGR state a cell is painted with."""

    def __init__(self) -> None:
        self.reset()

    def reset(self) -> None:
        self.fg: tuple[int, int, int] | None = None
        self.bg: tuple[int, int, int] | None = None
        self.bold = False
        self.dim = False
        self.reverse = False

    def apply(self, params: str) -> None:
        codes = [int(p) for p in params.split(";") if p != ""] or [0]
        i = 0
        while i < len(codes):
            c = codes[i]
            if c == 0:
                self.reset()
            elif c == 1:
                self.bold = True
            elif c == 2:
                self.dim = True
            elif c == 7:
                self.reverse = True
            elif c == 22:
                self.bold = self.dim = False
            elif c == 27:
                self.reverse = False
            elif c == 39:
                self.fg = None
            elif c == 49:
                self.bg = None
            elif c in (38, 48):
                # AN EXTENDED COLOUR ALWAYS CONSUMES ITS ARGUMENTS, whatever its form. Reading only
                # `;2;r;g;b` left `38;5;1` to fall through and be re-read as attributes, so an
                # indexed colour silently set BOLD (`c=1`); and indexing `codes[i+2..]` behind a
                # SLICE guard raised IndexError on a truncated `38;2;10`. Both are a terminal's
                # job to tolerate, and this reads frames tmux wrote.
                kind = codes[i + 1] if i + 1 < len(codes) else None
                args = {2: 3, 5: 1}.get(kind, 0)
                if kind == 2 and i + 4 < len(codes):
                    rgb = (codes[i + 2], codes[i + 3], codes[i + 4])
                    if c == 38:
                        self.fg = rgb
                    else:
                        self.bg = rgb
                # An indexed (`5;n`) colour is skipped rather than resolved: ratatui emits truecolor
                # for these themes, so a palette here would be a table nothing exercises.
                i += 1 + args
            i += 1

    def colours(self) -> tuple[tuple[int, int, int], tuple[int, int, int]]:
        fg = self.fg or DEFAULT_FG
        bg = self.bg or DEFAULT_BG
        if self.reverse:
            fg, bg = bg, fg
        if self.dim:
            # Toward the background rather than toward black: the dashboard's dim text sits
            # on panels of several shades and must stay legible on each.
            fg = tuple(round(f * 0.55 + b * 0.45) for f, b in zip(fg, bg))
        return fg, bg


def cells(frame: str) -> list[list[tuple[str, tuple, tuple, bool]]]:
    """One (char, fg, bg, bold) per cell, row by row, with the pen carried across rows the
    way a terminal carries it."""
    pen = Pen()
    rows = []
    for line in frame.splitlines():
        row = []
        pos = 0
        for match in SGR.finditer(line):
            for ch in line[pos : match.start()]:
                fg, bg = pen.colours()
                row.append((ch, fg, bg, pen.bold))
            pen.apply(match.group(1))
            pos = match.end()
        for ch in line[pos:]:
            fg, bg = pen.colours()
            row.append((ch, fg, bg, pen.bold))
        rows.append(row)
    return rows


def image(frame: str) -> Image.Image:
    """One capture as an image. Separate from [`render`] so `demo-gif.py` can join several
    frames without writing a PNG for each one."""
    rows = cells(frame)
    width = max((len(r) for r in rows), default=0)
    img = Image.new(
        "RGB",
        (width * CELL_W + 2 * PAD, len(rows) * CELL_H + 2 * PAD),
        DEFAULT_BG,
    )
    draw = ImageDraw.Draw(img)
    faces = Faces()
    for y, row in enumerate(rows):
        top = PAD + y * CELL_H
        for x, (ch, fg, bg, is_bold) in enumerate(row):
            left = PAD + x * CELL_W
            if bg != DEFAULT_BG:
                draw.rectangle([left, top, left + CELL_W, top + CELL_H], fill=bg)
            if ch != " ":
                draw.text((left, top), ch, font=faces.pick(ch, is_bold), fill=fg)
    return img


def render(frame: str, out: Path) -> None:
    img = image(frame)
    out.parent.mkdir(parents=True, exist_ok=True)
    img.save(out)
    print(f"{out} ({img.width}x{img.height})")


def self_check() -> None:
    """The SGR cases a frame can carry that are not obvious from the happy path. Run with
    `--self-check`; needs no font, no PIL drawing and no frame."""
    pen = Pen()
    pen.apply("38;2;10")  # truncated: must not raise, must set nothing
    assert pen.fg is None and not pen.bold, (pen.fg, pen.bold)
    pen.apply("38;5;1")  # indexed: must not be re-read as BOLD
    assert not pen.bold, "an indexed colour set bold"
    pen.apply("38;2;1;2;3;1")  # truecolor then a real bold
    assert pen.fg == (1, 2, 3) and pen.bold, (pen.fg, pen.bold)
    pen.apply("48;5;4;7")  # indexed background then reverse
    assert pen.reverse, "reverse was swallowed by an indexed background"
    pen.apply("0")
    assert pen.fg is None and not pen.reverse

    # A reset mid-line, and the pen carried onto the next row.
    rows = cells("\x1b[38;2;9;9;9mab\x1b[0mc\nd")
    assert [c[0] for c in rows[0]] == ["a", "b", "c"], rows[0]
    assert rows[0][0][1] == (9, 9, 9) and rows[0][2][1] == DEFAULT_FG
    assert rows[1][0][1] == DEFAULT_FG
    print("self-check ok")


def main(argv: list[str]) -> int:
    if len(argv) == 2 and argv[1] == "--self-check":
        self_check()
        return 0
    if len(argv) != 3:
        print(__doc__)
        return 2
    render(Path(argv[1]).read_text(encoding="utf-8", errors="replace"), Path(argv[2]))
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
