#!/usr/bin/env python3
"""Join the UI gallery's 120x32 captures into `docs/demo.gif`.

Every frame is a render `pmtui` actually painted, taken from the gallery's ANSI captures
through the same cell renderer `ansi-frame-to-png.py` uses — so the README animation cannot
drift from the product, and the next agent can re-make it after a UI change:

    scripts/pmtui-dogfood.sh --size 120x32 --quiet
    scripts/demo-gif.py target/pmtui-ui/<stamp> docs/demo.gif

Pillow writes the animation, not ffmpeg: ffmpeg is not installed on every machine that has to
re-make this, and the one thing it bought — a shared palette — is three lines here.

THE STORY IS THE POINT, not the frame count. A visitor should see, in order: what a fleet of
sessions looks like, that a session asks you something and you answer it, the Task board, the
Scheduler, and that a scheduled task names the engine it runs on. Frames a README cannot explain
in one glance are left out.
"""

from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from importlib.machinery import SourceFileLoader

from PIL import Image

_png = SourceFileLoader(
    "ansi_frame_to_png", str(Path(__file__).resolve().parent / "ansi-frame-to-png.py")
).load_module()

WIDTH = 1200
COLORS = 64

# (frame name, milliseconds). A frame holding a surface a reader must actually read — an overlay
# with words in it — is given longer than one that only changes the shape of the list.
STORY = [
    ("main", 3200),
    ("answer", 3600),
    ("switcher", 2600),
    ("tasks", 3000),
    ("task-inspector", 3000),
    ("schedule", 3200),
    ("schedule-form", 3600),
    ("help", 3000),
]


def build(captures: Path, out: Path, size: str = "120x32") -> int:
    frames = []
    for name, hold in STORY:
        src = captures / f"{size}-{name}.ansi"
        if not src.exists():
            print(f"missing frame: {src}", file=sys.stderr)
            return 1
        img = _png.image(src.read_text(encoding="utf-8", errors="replace"))
        height = round(img.height * WIDTH / img.width)
        frames.append((img.resize((WIDTH, height), Image.LANCZOS), hold))

    # ONE PALETTE FOR EVERY FRAME. Quantising each frame on its own re-maps the same theme colour
    # to a different index per frame, which both inflates the file and makes the chrome shimmer.
    #
    # AND NO DITHERING, WHICH IS THE WHOLE FILE SIZE. Pillow dithers by default, and dither noise in
    # flat terminal cells is incompressible: measured on these eight frames, 1366 KB dithered at 128
    # colours against 476 KB undithered at 64. A terminal theme has a few dozen colours, so there is
    # nothing for dithering to approximate in the first place.
    shared = frames[0][0].quantize(colors=COLORS, dither=Image.Dither.NONE)
    quantised = [
        img.quantize(palette=shared, dither=Image.Dither.NONE) for img, _ in frames
    ]
    out.parent.mkdir(parents=True, exist_ok=True)
    quantised[0].save(
        out,
        save_all=True,
        append_images=quantised[1:],
        duration=[hold for _, hold in frames],
        loop=0,
        optimize=True,
    )
    kb = out.stat().st_size / 1024
    total = sum(hold for _, hold in frames) / 1000
    print(f"{out} ({quantised[0].width}x{quantised[0].height}, {len(frames)} frames, {total:.0f}s, {kb:.0f} KB)")
    return 0


def main(argv: list[str]) -> int:
    if len(argv) != 3:
        print(__doc__)
        return 2
    return build(Path(argv[1]), Path(argv[2]))


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
