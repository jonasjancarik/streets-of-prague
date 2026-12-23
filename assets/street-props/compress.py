"""Compress the furniture's sheets for cards that can read blocks: a quarter of the memory.

  uv run --with numpy --with pillow --with etcpak python assets/street-props/compress.py [DIR]

Writes rust/assets/furniture-sheets.bc: every level of each of SHEETS in turn, in 16-byte
blocks of four by four. Colour is BC7; the relief sheet is BC5, which gives each slope a
block of its own. furniture_bins/sheets.rs repeats this order. Run it after materials.py or
street-ads/build.py. DIR holds newer copies of the street materials, if any, and then also
takes the result.
"""
import struct, sys
from pathlib import Path
import etcpak
import numpy as np
from PIL import Image

root = Path(__file__).resolve().parents[2]
draft = Path(sys.argv[1]) if len(sys.argv) > 1 else None
# file, upside down (as the older furniture reads it), colour is sRGB, block format
SHEETS = [
    ("rust/assets/street-ads-a.webp", False, True, "bc7"),
    ("rust/assets/street-ads-b.webp", False, True, "bc7"),
    ("rust/assets/street-materials-a.webp", False, False, "bc7"),
    ("rust/assets/street-materials-b.webp", False, False, "bc5"),
    ("public/furniture-normal.webp", True, False, "bc7"),
    ("public/painted-steel.webp", True, False, "bc7"),
    ("public/plastic-scuffs.webp", True, False, "bc7"),
]
params = etcpak.BC7CompressBlockParams()
params.init_linear_weights()
params.m_perceptual = False
params.m_uber_level = 2
params.m_max_partitions = 64
params.m_try_least_squares = True


def blocks(a, kind):
    h, w = a.shape[:2]
    a = np.pad(a, ((0, -h % 4), (0, -w % 4), (0, 0)), "edge")
    h, w = a.shape[:2]
    if kind == "bc7":
        return etcpak.compress_bc7(np.ascontiguousarray(a).tobytes(), w, h, params)
    return etcpak.compress_bc5(np.ascontiguousarray(a[..., ORDER5]).tobytes(), w, h)


def shown(data, w, h, kind):
    """What a card would show, read back by Pillow, which has decoders of its own."""
    head = struct.pack("<4s7I44x", b"DDS ", 124, 0x81007, h, w, len(data), 0, 0) + struct.pack("<2I4s5I", 32, 4, b"DX10", 0, 0, 0, 0, 0) + struct.pack("<5I", 0x1000, 0, 0, 0, 0)
    head += struct.pack("<5I", {"bc7": 98, "bc5": 83}[kind], 3, 0, 1, 0)
    path = Path(sys.argv[0]).with_suffix(".tmp.dds")
    path.write_bytes(head + data)
    try:
        return np.asarray(Image.open(path).convert("RGBA" if kind == "bc7" else "RGB")).astype("f4")
    finally:
        path.unlink()


# Which channel of the input etcpak takes for red is not documented, so ask it.
ORDER5 = [0, 1, 2, 3]
probe = np.zeros((8, 8, 4), "u1") + np.array([200, 60, 10, 255], "u1")
if abs(shown(blocks(probe, "bc5"), 8, 8, "bc5")[0, 0, 0] - 200) > 8:
    ORDER5 = [2, 1, 0, 3]
assert abs(shown(blocks(probe, "bc5"), 8, 8, "bc5")[0, 0, :2] - (200, 60)).max() < 8, "BC5 channel order"
assert abs(shown(blocks(probe, "bc7"), 8, 8, "bc7")[0, 0] - (200, 60, 10, 255)).max() < 8, "BC7 channel order"

out = bytearray()
for name, flip, srgb, kind in SHEETS:
    own = draft / Path(name).name if draft and (draft / Path(name).name).exists() else root / name
    a = np.asarray(Image.open(own).convert("RGBA"))
    a = a[::-1] if flip else a
    level, first = a.astype("f4") / 255, True
    while True:
        b = np.round(level * 255).astype("u1")
        data = blocks(b, kind)
        out += data
        if first:
            c = shown(data, *b.shape[1::-1], kind)
            n = 2 if kind == "bc5" else 4
            off = np.sqrt(((c[..., :n] - b[..., :n].astype("f4")) ** 2).mean((0, 1)))
            print(f"{name:40} {kind} {b.shape[0]} px, off by {off.round(1)} of a spread of {b[..., :n].std((0, 1)).round(1)}")
            first = False
        if level.shape[1] == 1:  # sheet b is two squares high and ends one across
            break
        if srgb:  # light adds up, not its code
            rgb = level[..., :3]
            level = np.dstack([np.where(rgb <= 0.04045, rgb / 12.92, ((rgb + 0.055) / 1.055) ** 2.4), level[..., 3:]])
        level = (level[::2, ::2] + level[1::2, ::2] + level[::2, 1::2] + level[1::2, 1::2]) / 4
        if srgb:
            rgb = level[..., :3]
            level = np.dstack([np.where(rgb <= 0.0031308, rgb * 12.92, 1.055 * np.maximum(rgb, 1e-9) ** (1 / 2.4) - 0.055), level[..., 3:]])
to = (draft or root / "rust/assets") / "furniture-sheets.bc"
new = to.with_suffix(".new")
new.write_bytes(out)
new.replace(to)  # never in place: checkouts may share the file
print(to, len(out), "bytes")
