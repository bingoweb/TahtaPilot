# uv run --no-project --python 3.15 --with pillow python doku.py <arayüzün panel klasörü>
# Taranmış gerçek yüzeyleri (indir/ altında) programın canlı sahnesi için hazırlar: her malzemeye iki dikişsiz karo,
# <ad>-renk.webp (renk, boyaya göre çarpılmış) ve <ad>-yuzey.webp (R,G = normal, B = pürüz).
import pathlib
import sys

from PIL import Image, ImageChops

here, out = pathlib.Path(__file__).parent / "indir", pathlib.Path(sys.argv[1])
out.mkdir(parents=True, exist_ok=True)
SIZE = 1024
# ad: (klasör, renk, normal, pürüz, boya)
SETS = {
    "ceviz": ("smoked_walnut_veneer", "Diffuse.jpg", "nor_gl.jpg", "Rough.jpg", "#9A6A46"),
    "deri": ("acg/Leather030", "*_Color.jpg", "*_NormalGL.jpg", "*_Roughness.jpg", "#C4B2A2"),
    "siyah-deri": ("acg/Leather026", "*_Color.jpg", "*_NormalGL.jpg", "*_Roughness.jpg", "#FFFFFF"),
    "metal": ("acg/Metal009", "*_Color.jpg", "*_NormalGL.jpg", "*_Roughness.jpg", "#FFFFFF"),
    "bakalit": ("acg/Plastic012A", "*_Color.jpg", "*_NormalGL.jpg", "*_Roughness.jpg", "#FFF4E6"),
}
total = 0
for name, (folder, colour, normal, rough, tint) in SETS.items():
    src = here / folder
    load = lambda pattern, mode: Image.open(next(src.glob(pattern))).convert(mode).resize((SIZE, SIZE), Image.LANCZOS)
    c = ImageChops.multiply(load(colour, "RGB"), Image.new("RGB", (SIZE, SIZE), tint))
    n, r = load(normal, "RGB"), load(rough, "L")
    surface = Image.merge("RGB", (*n.split()[:2], r))
    c.save(out / f"{name}-renk.webp", quality=88, method=6)
    surface.save(out / f"{name}-yuzey.webp", quality=92, method=6)
    total += (out / f"{name}-renk.webp").stat().st_size + (out / f"{name}-yuzey.webp").stat().st_size
    print(name, [round(v) for v in c.resize((1, 1), Image.BOX).getpixel((0, 0))])
print(total // 1024, "KB")
