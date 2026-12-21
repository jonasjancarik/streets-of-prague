"""Shrink the drawn pictures for the baking scripts.

    node scripts/generate-art.mjs --out docs/evidence/night/art/goods assets/shop-goods/art-prompts.json
    uv run --with pillow python assets/shop-goods/art.py docs/evidence/night/art/goods
"""
import sys
from pathlib import Path

from PIL import Image

out = Path(__file__).parent / "art"
out.mkdir(exist_ok=True)
for path in sorted(Path(sys.argv[1]).glob("*.png")):
    target = out / f"{path.stem}.webp"
    if target.exists() and target.stat().st_mtime > path.stat().st_mtime:
        continue
    picture = Image.open(path).convert("RGB")
    picture.thumbnail((1024, 1024), Image.LANCZOS)
    picture.save(target, quality=88, method=6)
    print(target.name, picture.size)
