# uv run --no-project --python 3.15 --with pillow python doku.py <taramaların klasörü> <arayüzün panel/doku klasörü>
# Taranmış gerçek yüzeyleri programın canlı sahnesi için hazırlar: her malzemeye iki dikişsiz karo,
# <ad>-renk.webp (gri: yüzeyin açık ve koyusu) ve <ad>-yuzey.webp (R,G = normal, B = pürüz).
import pathlib
import sys

from PIL import Image, ImageChops, ImageFilter, ImageOps, ImageStat

scans, out = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)
SIZE = 1024


def even(tile: Image.Image) -> Image.Image:
    """Karonun lekelerini siler, ince dokusunu bırakır; kenarlar yine dikişsizdir."""
    wide = Image.new("L", (3 * SIZE, 3 * SIZE))
    for x in range(3):
        for y in range(3):
            wide.paste(tile, (x * SIZE, y * SIZE))
    stains = wide.filter(ImageFilter.GaussianBlur(40)).crop((SIZE, SIZE, 2 * SIZE, 2 * SIZE))
    return ImageChops.subtract(tile, stains, 1, 128)


# ad: (tarama, açık-koyu için kullanılan harita, en koyu değer)
SETS = {
    "deri": ("Leather037", "Displacement", 90),
    "metal": ("Metal009", "Color", 188),
    "plastik": ("Plastic012A", "Displacement", 190),
}
for name, (folder, tone, floor) in SETS.items():
    def load(kind: str, mode: str) -> Image.Image:
        return Image.open(next((scans / folder).glob(f"*_{kind}.jpg"))).convert(mode).resize((SIZE, SIZE), Image.Resampling.LANCZOS)

    tile = load(tone, "L")
    shade = ImageOps.autocontrast(even(tile) if name == "metal" else tile, cutoff=(9, 3) if name == "plastik" else 1).point(lambda v: round(floor + v * (255 - floor) / 255))
    normal = load("NormalGL", "RGB")
    if name == "plastik":  # Taramadaki tane çok ince; boyanın ve kapakların pürüzü ekranda görünsün.
        normal = normal.point(lambda v: max(0, min(255, round(128 + max(-11, min(11, v - 128)) * 2.4))))
    rough = load("Roughness", "L")
    if name == "metal":
        rough = even(rough).point(lambda v: max(0, min(255, v - 18)))
    if name == "plastik":  # Taramadaki tek tük çizik, yan yana gelen karolarda göze batar.
        rough = rough.point(lambda v, m=round(ImageStat.Stat(rough).mean[0]): max(m - 14, min(m + 14, v)))
    Image.merge("RGB", (shade, shade, shade)).save(out / f"{name}-renk.webp", quality=86, method=6)
    Image.merge("RGB", (*normal.split()[:2], rough)).save(out / f"{name}-yuzey.webp", quality=94, method=6)
    print(name, *((out / f"{name}-{part}.webp").stat().st_size // 1024 for part in ("renk", "yuzey")), "KB")
