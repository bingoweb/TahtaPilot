"""olcum.py <folder>: contrast (WCAG) of every text `bak.mjs olc` found, against the ground really behind it.

Prints enabled text under 4.5:1, disabled text under 3:1 and text smaller than 12 px.
"""

import json
import sys
from collections import defaultdict
from pathlib import Path

import numpy as np
from PIL import Image


def lum(rgb):
    c = np.asarray(rgb, dtype=float) / 255
    c = np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)
    return c @ np.array([0.2126, 0.7152, 0.0722])


folder = Path(sys.argv[1])
low, small, ratios = defaultdict(list), defaultdict(set), []
off_low, off_ratios = defaultdict(list), []
for page in json.loads((folder / "yazilar.json").read_text(encoding="utf-8")):
    px = np.asarray(Image.open(folder / page["shot"]).convert("RGB"))
    for t in page["texts"]:
        x, y = max(0, int(t["x"])), max(0, int(t["y"]))
        area = px[y : int(t["y"] + t["h"]), x : int(t["x"] + t["w"])].reshape(-1, 3)
        if not len(area):
            continue
        ground = lum(area)
        alpha = t["colour"][3] / 255
        ink = lum(np.array(t["colour"][:3]) * alpha + area.mean(axis=0) * (1 - alpha))
        # The ground is grained: take the less helpful tenth of it, not its mean.
        g = np.percentile(ground, 90 if ink > ground.mean() else 10)
        ratio = float((max(ink, g) + 0.05) / (min(ink, g) + 0.05))
        if t.get("off", False):
            off_ratios.append(ratio)
            if ratio < 3:
                off_low[t["body"], t["where"]].append((round(ratio, 2), t["text"], page["name"]))
        else:
            ratios.append(ratio)
            if ratio < 4.5:
                low[t["body"], t["where"]].append((round(ratio, 2), t["text"], page["name"]))
        if t["size"] < 12:
            small[round(t["size"], 1), t["where"]].add(t["text"])
print(len(ratios), "yazı, ortanca", round(float(np.median(ratios)), 2), "- 4,5 altı:", sum(map(len, low.values())))
for (body, where), found in sorted(low.items(), key=lambda i: min(i[1])[0]):
    print(min(found)[0], f"{len(found)}x", body, where, min(found)[1:])
print(len(off_ratios), "sönük yazı, 3 altı:", sum(map(len, off_low.values())))
if off_ratios:
    print("Sönük yazılar, en düşük / ortanca / en yüksek:", *(round(float(v), 2) for v in (min(off_ratios), np.median(off_ratios), max(off_ratios))))
for (body, where), found in sorted(off_low.items(), key=lambda i: min(i[1])[0]):
    for ratio, word, page in sorted(set(found)):
        print(ratio, body, where, word, page)
print("12 px altı:", sum(map(len, small.values())))
for (size, where), found in sorted(small.items()):
    print(size, where, sorted(found)[:3])
