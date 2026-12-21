"""Paint the advertising sheets for the native game.

  uv run --with pillow --with numpy python assets/street-ads/build.py [--art DIR] [--preview DIR]

--art DIR takes fresh renders from art.py and repacks art.webp. The two sheets become
rust/assets/street-ads-a.webp and -b.webp. Chrome does the typography, with the fonts of
a Windows machine with Office.
"""
import argparse, subprocess, sys, tempfile
from pathlib import Path
from PIL import Image

here = Path(__file__).resolve().parent
root = here.parents[1]
sys.path.insert(0, str(here))
import sheets

p = argparse.ArgumentParser()
p.add_argument("--art")
p.add_argument("--preview")
p.add_argument("--chrome", default="C:/Program Files/Google/Chrome/Application/chrome.exe")
o = p.parse_args()
names = ["mug", "sofa", "bottle"]
bank = here / "art.webp"
if o.art:
    sheet = Image.new("RGB", (768 * 3, 768))
    for i, n in enumerate(names):
        sheet.paste(Image.open(Path(o.art) / f"{n}.png").convert("RGB"), (768 * i, 0))
    sheet.save(bank, quality=90, method=6)
with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
    tmp = Path(tmp)
    sheet = Image.open(bank)
    for i, n in enumerate(names):
        sheet.crop((768 * i, 0, 768 * i + 768, 768)).save(tmp / f"{n}.png")
    Image.open(root / "assets/furniture/poster-art.webp").convert("RGB").save(tmp / "art.png")
    fonts = (root / "trailer/media").as_uri()
    for name, cells in (("a", sheets.portraits() + sheets.small()), ("b", sheets.landscapes() + sheets.stickers())):
        (tmp / f"{name}.html").write_text(sheets.page(cells, tmp.as_uri(), fonts), encoding="utf-8")
        shot = tmp / f"{name}.png"
        subprocess.run([o.chrome, "--headless=new", "--disable-gpu", "--hide-scrollbars", "--force-device-scale-factor=1", "--allow-file-access-from-files",
            f"--user-data-dir={tmp / 'chrome'}", "--window-size=2048,2048", "--virtual-time-budget=4000", f"--screenshot={shot}", (tmp / f"{name}.html").as_uri()],
            check=True, stderr=subprocess.DEVNULL, stdout=subprocess.DEVNULL)
        im = Image.open(shot).convert("RGB")
        assert im.size == (2048, 2048), im.size
        im.save(root / f"rust/assets/street-ads-{name}.webp", quality=86, method=6)
        if o.preview:
            im.save(Path(o.preview) / f"ads-{name}.png")
        print(name, (root / f"rust/assets/street-ads-{name}.webp").stat().st_size)
