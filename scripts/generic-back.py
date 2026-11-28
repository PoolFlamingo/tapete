"""Generates Tapete's generic card back (745×1040, like Scryfall's PNG).

An original design of our own: a black border like a card's, a double golden frame
and a geometric emblem in the center. No texts and no third-party marks (never the
Wizards back). Run by hand when the design changes:

    python3 scripts/generic-back.py
"""
import math
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

W, H = 745, 1040
BORDER = 34  # ~3 mm of black border, like a real card
img = Image.new("RGB", (W, H), (8, 8, 8))

# Background: warm radial gradient inside the border.
background = Image.new("RGB", (W - 2 * BORDER, H - 2 * BORDER))
fw, fh = background.size
px = background.load()
cx, cy = fw / 2, fh / 2
rmax = math.hypot(cx, cy)
for y in range(fh):
    for x in range(fw):
        t = math.hypot(x - cx, (y - cy) * 0.85) / rmax
        t = min(1.0, t)
        a = (58, 40, 22)
        b = (14, 11, 9)
        px[x, y] = tuple(int(a[i] * (1 - t) + b[i] * t) for i in range(3))
img.paste(background, (BORDER, BORDER))

d = ImageDraw.Draw(img)
gold = (205, 162, 74)
dark_gold = (128, 96, 40)
m = BORDER + 18
d.rounded_rectangle((m, m, W - m, H - m), radius=26, outline=gold, width=6)
m2 = m + 16
d.rounded_rectangle((m2, m2, W - m2, H - m2), radius=18, outline=dark_gold, width=2)

# Emblem: an eight-pointed star in an oval.
ecx, ecy = W / 2, H / 2
d.ellipse((ecx - 210, ecy - 290, ecx + 210, ecy + 290), outline=gold, width=5)
d.ellipse((ecx - 186, ecy - 262, ecx + 186, ecy + 262), outline=dark_gold, width=2)


def star(r_outer, r_inner, points, rot, fill, outline=None):
    pts = []
    for i in range(points * 2):
        r = r_outer if i % 2 == 0 else r_inner
        a = rot + math.pi * i / points
        pts.append((ecx + r * math.sin(a), ecy - r * math.cos(a)))
    d.polygon(pts, fill=fill, outline=outline)


star(170, 70, 8, 0, dark_gold)
star(150, 62, 8, math.pi / 8, gold)
d.ellipse((ecx - 46, ecy - 46, ecx + 46, ecy + 46), fill=(20, 15, 10), outline=gold, width=4)
star(30, 12, 4, 0, gold)

# Ornaments in the corners of the frame.
for (x, y) in [(m2 + 30, m2 + 30), (W - m2 - 30, m2 + 30), (m2 + 30, H - m2 - 30), (W - m2 - 30, H - m2 - 30)]:
    d.regular_polygon((x, y, 12), 4, rotation=45, fill=gold)

img = img.filter(ImageFilter.SMOOTH_MORE)
out = Path(__file__).resolve().parent.parent / "src-tauri" / "assets" / "generic-back.png"
img.save(out, optimize=True)
print(out, out.stat().st_size)
