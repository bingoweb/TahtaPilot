"""Cuts the photographed key and lamps (generated on flat magenta) into the sprites the panel lays under its
controls. Run: uv run --no-project --python 3.15 --with pillow --with numpy python kes.py <accepted folder> <out folder>
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter


def keyed(path: Path) -> Image.Image:
    """The picture with its magenta ground made clear, cropped to what is left."""
    rgb = np.asarray(Image.open(path).convert("RGB")).astype(np.float32) / 255
    r, g, b = rgb[..., 0], rgb[..., 1], rgb[..., 2]
    # How magenta a pixel is: red and blue both well above green.
    spill = np.clip(np.minimum(r, b) - g, 0, 1)
    alpha = np.clip(1 - spill * 2.6, 0, 1)
    # Take the magenta cast out of the edge pixels that stay.
    limit = g + 0.02
    rgb[..., 0] = np.where(spill > 0.04, np.minimum(r, limit), r)
    rgb[..., 2] = np.where(spill > 0.04, np.minimum(b, limit), b)
    out = np.dstack([rgb, alpha])
    image = Image.fromarray((out * 255).round().astype(np.uint8), "RGBA")
    return image.crop(image.getchannel("A").point(lambda a: 255 if a > 128 else 0).getbbox())


def tinted(key: Image.Image, colour: tuple[float, float, float]) -> Image.Image:
    """The same key with its cap in another colour: the bezel stays black, the light on the cap stays as shot."""
    px = np.asarray(key).astype(np.float32) / 255
    lum = px[..., :3].mean(axis=2)
    # The cap is what lies inside the bezel and the gap round it: a rounded box, 44 px in from the edge.
    box = Image.new("L", key.size, 0)
    ImageDraw.Draw(box).rounded_rectangle((44, 44, key.width - 45, key.height - 45), radius=34, fill=255)
    cap = (np.asarray(box.filter(ImageFilter.GaussianBlur(2))).astype(np.float32) / 255)[..., None]
    middle = float(np.median(lum[key.height // 2, 200:-200]))
    toned = np.clip(lum[..., None] / middle * np.array(colour, dtype=np.float32), 0, 1)
    px[..., :3] = px[..., :3] * (1 - cap) + toned * cap
    return Image.fromarray((px * 255).round().astype(np.uint8), "RGBA")


def main() -> None:
    source, out = Path(sys.argv[1]), Path(sys.argv[2])
    key = keyed(source / "tus-gri.png")
    width = 304
    size = (width, round(key.height * width / key.width))
    small = key.resize(size, Image.Resampling.LANCZOS)
    small.save(out / "tus.webp", lossless=True)
    tinted(key, (0.37, 0.49, 0.61)).resize(size, Image.Resampling.LANCZOS).save(out / "tus-mavi.webp", lossless=True)
    print("key", small.size)
    lamps = source / "lambalar.png"
    if lamps.exists():
        row = keyed(lamps)
        step = row.width / 5
        for i, name in enumerate(["sonuk", "yesil", "sari", "kirmizi", "beyaz"]):
            one = row.crop((round(i * step), 0, round((i + 1) * step), row.height))
            one = one.crop(one.getchannel("A").point(lambda a: 255 if a > 128 else 0).getbbox())
            side = max(one.size)
            square = Image.new("RGBA", (side, side))
            square.paste(one, ((side - one.width) // 2, (side - one.height) // 2))
            square.resize((48, 48), Image.Resampling.LANCZOS).save(out / f"lamba-{name}.webp", lossless=True)
        print("lamps ok")


main()
