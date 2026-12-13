"""Crops the mascot renders and packs them for the desktop app and the brand kit.

python3 packaging/mascot/sprites.py <renders>
"""

import sys
from pathlib import Path

from PIL import Image

RENDERS = Path(sys.argv[1])
ROOT = Path(__file__).resolve().parents[2]
APP = ROOT / "crates/kuizer-gui/assets/mascot"
BRAND = ROOT / "site/public/brand/sweep/source/mascot"
APP_PIXELS = 192
FRAME_MS = 60


def square(box, margin):
    left, top, right, bottom = box
    extent = round(max(right - left, bottom - top) * (1 + margin))
    x, y = (left + right - extent) // 2, (top + bottom - extent) // 2
    return x, y, x + extent, y + extent


def union(boxes):
    lefts, tops, rights, bottoms = zip(*boxes)
    return min(lefts), min(tops), max(rights), max(bottoms)


def fitted(image, box, pixels):
    return image.crop(box).resize((pixels, pixels), Image.LANCZOS)


def main():
    APP.mkdir(parents=True, exist_ok=True)
    BRAND.mkdir(parents=True, exist_ok=True)
    frames = [Image.open(path).convert("RGBA") for path in sorted(RENDERS.glob("sweep-*.png"))]
    box = square(union([frame.getbbox() for frame in frames]), 0.02)
    first, *rest = [fitted(frame, box, APP_PIXELS) for frame in frames]
    first.save(
        APP / "sweep.webp", save_all=True, append_images=rest, duration=FRAME_MS, loop=0, quality=82, method=6
    )
    for name in ("idle", "happy"):
        still = Image.open(RENDERS / f"{name}.png").convert("RGBA")
        fitted(still, square(still.getbbox(), 0.02), APP_PIXELS).save(APP / f"{name}.webp", quality=90, method=6)
    for name in ("hero", "idle", "happy"):
        still = Image.open(RENDERS / f"{name}.png").convert("RGBA")
        fitted(still, square(still.getbbox(), 0.04), 1024).save(BRAND / f"{name}.png", optimize=True)
    for index in (1, 2, 3):
        cube = Image.open(RENDERS / f"cube-{index}.png").convert("RGBA")
        fitted(cube, square(cube.getbbox(), 0.02), 240).save(BRAND / f"cube-{index}.png", optimize=True)
    (BRAND / "kuizer.glb").write_bytes((RENDERS / "kuizer.glb").read_bytes())


main()
