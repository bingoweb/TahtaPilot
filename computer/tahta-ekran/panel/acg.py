# uv run --no-project --python 3.15 --with pillow python acg.py <ad>...
# ambientCG'den (CC0, hesapsız) 2K-JPG malzeme paketini indirir, indir/acg/<ad>/ altına açar ve önizleme levhası çıkarır.
import io
import pathlib
import sys
import urllib.request
import zipfile

from PIL import Image

root = pathlib.Path(__file__).parent / "indir" / "acg"
tiles = []
for name in sys.argv[1:]:
    to = root / name
    if not to.exists():
        req = urllib.request.Request(f"https://ambientcg.com/get?file={name}_2K-JPG.zip", headers={"User-Agent": "asset-fetch/1.0"})
        data = urllib.request.urlopen(req, timeout=180).read()
        to.mkdir(parents=True)
        with zipfile.ZipFile(io.BytesIO(data)) as z:
            for m in z.namelist():
                if "/" not in m and "\\" not in m and m.lower().endswith((".jpg", ".png")):
                    (to / m).write_bytes(z.read(m))
    colour = next(to.glob("*_Color.jpg"))
    tiles.append(Image.open(colour).convert("RGB").resize((400, 400)))
    print(name, sorted(p.name.split("_")[-1] for p in to.iterdir()))
sheet = Image.new("RGB", (400 * len(tiles), 400))
for i, t in enumerate(tiles):
    sheet.paste(t, (400 * i, 0))
sheet.save(root / "onizleme.png")
