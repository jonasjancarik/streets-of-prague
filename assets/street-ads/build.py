"""Paint the advertising sheets for the native game.

  uv run --with pillow python assets/street-ads/build.py [--pictures DIR] [--preview DIR]

DIR holds the pictures drawn from prompts.py; a cell without one keeps what its sheet has
now. Chrome sets the rest in type, with the fonts of a Windows machine with Office. Writes
rust/assets/street-ads-a.webp and -b.webp.
"""
import argparse, subprocess, sys, tempfile
from pathlib import Path
from PIL import Image

here = Path(__file__).resolve().parent
root = here.parents[1]
sys.path.insert(0, str(here))
import sheets

PORTRAITS = "p-pivo - p-ton p-bezinka - p-dubek p-racek p-sova p-chleb p-sklo p-pojistka p-beh p-trhy w-kava w-mydlo".split()
LANDSCAPES = "l-pivo l-dubek l-ton l-byty l-pojistka l-stavebniny l-radio -".split()
p = argparse.ArgumentParser()
p.add_argument("--pictures")
p.add_argument("--preview")
p.add_argument("--chrome", default="C:/Program Files/Google/Chrome/Application/chrome.exe")
o = p.parse_args()


def fit(im, w, h, top=0.5):
    """Scale to the cell's width or height and crop the overhang."""
    k = max(w / im.width, h / im.height)
    im = im.resize((max(w, round(im.width * k)), max(h, round(im.height * k))), Image.LANCZOS)
    x, y = (im.width - w) // 2, round((im.height - h) * top)
    return im.crop((x, y, x + w, y + h))


with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
    tmp = Path(tmp)
    Image.open(root / "assets/furniture/poster-art.webp").convert("RGB").save(tmp / "art.png")
    fonts = (root / "trailer/media").as_uri()
    for name, cells, pictures, rect in (
        ("a", sheets.portraits() + sheets.small(), PORTRAITS, lambda i: (409 * (i % 5) + 1, 604 * (i // 5) + 1, 408, 603)),
        ("b", sheets.landscapes() + sheets.stickers(), LANDSCAPES, lambda i: (1024 * (i % 2) + 1, 483 * (i // 2) + 1, 1022, 481)),
    ):
        (tmp / f"{name}.html").write_text(sheets.page(cells, tmp.as_uri(), fonts), encoding="utf-8")
        shot = tmp / f"{name}.png"
        subprocess.run([o.chrome, "--headless=new", "--disable-gpu", "--hide-scrollbars", "--force-device-scale-factor=1", "--allow-file-access-from-files",
            f"--user-data-dir={tmp / 'chrome'}", "--window-size=2048,2048", "--virtual-time-budget=4000", f"--screenshot={shot}", (tmp / f"{name}.html").as_uri()],
            check=True, stderr=subprocess.DEVNULL, stdout=subprocess.DEVNULL)
        im = Image.open(shot).convert("RGB")
        assert im.size == (2048, 2048), im.size
        sheet = root / f"rust/assets/street-ads-{name}.webp"
        old = Image.open(sheet).convert("RGB") if sheet.exists() else None
        for i, picture in enumerate(pictures):
            if picture == "-":
                continue
            x, y, w, h = rect(i)
            source = Path(o.pictures or ".") / f"{picture}.png"
            if o.pictures and source.exists():
                im.paste(fit(Image.open(source).convert("RGB"), w, h), (x, y))
            elif old:
                im.paste(old.crop((x, y, x + w, y + h)), (x, y))
        if name == "b" and sheet.exists() and Image.open(sheet).height > 2048:
            whole = Image.open(sheet).convert("RGBA")  # details.py's and plants.py's cells lie below
            whole.paste(im.convert("RGBA"), (0, 0))
            whole.save(sheet, quality=90, alpha_quality=95, method=6, exact=True)
        else:
            im.save(sheet, quality=88, method=6)
        if o.preview:
            im.save(Path(o.preview) / f"ads-{name}.png")
        print(name, sheet.stat().st_size)
