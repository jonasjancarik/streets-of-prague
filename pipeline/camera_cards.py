"""The three camera pictures on the free roam page of the start screen.

One street from above, in third person and in first person, taken in the game:

    node scripts/rust-look.mjs --bin GAME --out DIR --spots ujezd-vitezna@16+trams \
        --size 900x1500 --no-hud --quality ultra
    uv run camera_cards.py DIR/ujezd-vitezna-16h

Writes public/start/camera-*.webp and prints the size and hash that
rust/crates/sop-render/src/start_poster.rs checks.
"""

import argparse
import hashlib
from pathlib import Path

from PIL import Image, ImageEnhance

OUT = Path(__file__).resolve().parent.parent / "public" / "start"
SIZE = (600, 1000)
# Card, the name rust-look gives the picture, and the part of it to keep.
CARDS = [
    ("above", "overhead", (150, 240, 750, 1240)),
    ("third", "third", (0, 262, 720, 1462)),
    ("first", "eye", (90, 150, 810, 1350)),
]


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("shots", help="path of the pictures up to -eye.png, -third.png and -overhead.png")
    shots = parser.parse_args().shots
    OUT.mkdir(parents=True, exist_ok=True)
    # A card is small, so the picture is a little brighter than the game.
    lift = [round(255 * (i / 255) ** 0.86) for i in range(256)] * 3
    for name, shot, box in CARDS:
        picture = Image.open(f"{shots}-{shot}.png").convert("RGB").crop(box).resize(SIZE, Image.Resampling.LANCZOS)
        picture = ImageEnhance.Color(picture.point(lift)).enhance(1.08)
        path = OUT / f"camera-{name}.webp"
        picture.save(path, "WEBP", quality=84, method=6)
        data = path.read_bytes()
        print(path.name, len(data), hashlib.sha256(data).hexdigest())


if __name__ == "__main__":
    main()
