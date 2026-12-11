"""Generate minimalist ModDeck brand icons from canonical 64x64 geometry."""

from __future__ import annotations

import io
import struct
from pathlib import Path
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
ICONS_DIR = ROOT / "src-tauri" / "icons"
PUBLIC_DIR = ROOT / "public"

SCALE = 16
CANVAS_SIZE = 64 * SCALE  # 1024x1024 supersampled canvas


def s(val: float) -> int:
    return round(val * SCALE)


def render_master() -> Image.Image:
    img = Image.new("RGBA", (CANVAS_SIZE, CANVAS_SIZE), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)

    # Flat matte rounded-square tile with crisp hairline border
    draw.rounded_rectangle(
        [s(4), s(4), s(60), s(60)],
        radius=s(10),
        fill="#16181d",
        outline="#2d313b",
        width=s(1.5),
    )

    # Row 1: accent key square + primary deck bar
    draw.rounded_rectangle([s(15), s(18), s(21), s(24)], radius=s(1.2), fill="#d9822b")
    draw.rounded_rectangle([s(24), s(18), s(49), s(24)], radius=s(1.2), fill="#eef0f4")

    # Row 2: full secondary deck bar
    draw.rounded_rectangle([s(15), s(29), s(49), s(35)], radius=s(1.2), fill="#b8bfcc")

    # Row 3: shorter base deck bar
    draw.rounded_rectangle([s(15), s(40), s(41), s(46)], radius=s(1.2), fill="#68707f")

    return img


def render_svg() -> str:
    return """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="64" height="64">
  <rect x="4" y="4" width="56" height="56" rx="10" fill="#16181d" stroke="#2d313b" stroke-width="1.5" />
  <rect x="15" y="18" width="6" height="6" rx="1.2" fill="#d9822b" />
  <rect x="24" y="18" width="25" height="6" rx="1.2" fill="#eef0f4" />
  <rect x="15" y="29" width="34" height="6" rx="1.2" fill="#b8bfcc" />
  <rect x="15" y="40" width="26" height="6" rx="1.2" fill="#68707f" />
</svg>
"""


def write_icns(master: Image.Image, target: Path) -> None:
    chunks: list[bytes] = []
    specs = [
        (b"ic07", 128),
        (b"ic08", 256),
        (b"ic09", 512),
        (b"ic10", 1024),
    ]
    for ostype, size in specs:
        resized = master if size == CANVAS_SIZE else master.resize((size, size), Image.Resampling.LANCZOS)
        buf = io.BytesIO()
        resized.save(buf, format="PNG")
        data = buf.getvalue()
        chunks.append(ostype + struct.pack(">I", 8 + len(data)) + data)

    body = b"".join(chunks)
    header = b"icns" + struct.pack(">I", 8 + len(body))
    target.write_bytes(header + body)


def write_ico(master: Image.Image, target: Path) -> None:
    sizes = [(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)]
    master.save(target, format="ICO", sizes=sizes)


def main() -> None:
    ICONS_DIR.mkdir(parents=True, exist_ok=True)
    PUBLIC_DIR.mkdir(parents=True, exist_ok=True)

    master = render_master()
    master.resize((32, 32), Image.Resampling.LANCZOS).save(ICONS_DIR / "32x32.png", format="PNG")
    master.resize((128, 128), Image.Resampling.LANCZOS).save(ICONS_DIR / "128x128.png", format="PNG")
    master.resize((256, 256), Image.Resampling.LANCZOS).save(ICONS_DIR / "128x128@2x.png", format="PNG")
    write_ico(master, ICONS_DIR / "icon.ico")
    write_icns(master, ICONS_DIR / "icon.icns")

    svg_text = render_svg()
    (ICONS_DIR / "icon.svg").write_text(svg_text, encoding="utf-8")
    (PUBLIC_DIR / "favicon.svg").write_text(svg_text, encoding="utf-8")
    print("Generated minimalist ModDeck icons in", ICONS_DIR)


if __name__ == "__main__":
    main()
