"""Generate a deterministic, asymmetric sRGB chart for the workbench regression test."""
import math
import random
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

OUT = Path("src-tauri/target/verification")
OUT.mkdir(parents=True, exist_ok=True)
im = Image.new("RGB", (321, 181))
d = ImageDraw.Draw(im)
for y in range(130):
    t = y / 129
    d.line((0, y, 320, y), tuple(round(a*(1-t)+b*t) for a, b in zip((24, 45, 98), (255, 155, 116))))
rng = random.Random(189)
for _ in range(65):
    d.point((rng.randrange(321), rng.randrange(68)), "#fcded2")
d.ellipse((199, 23, 264, 88), "#fff0b5")
for level, color in [(0, "#8e5775"), (12, "#493762"), (27, "#182441")]:
    points = [(x, 82+level+int(14*math.sin(x/26+level)+rng.random()*5)) for x in range(0, 330, 4)]
    d.polygon(points + [(330, 132), (0, 132)], color)
for x in (21, 37, 54, 282, 298):
    h = rng.randrange(20, 49)
    d.rectangle((x-1, 95-h, x+1, 124), "#101937")
    for y in range(93-h, 105, 6):
        r = min(15, (y+h-88)//2)
        d.polygon([(x, y-6), (x+r, y+8), (x-r, y+8)], "#101937")
d.line((0, 49, 150, 98, 320, 36), "#101631", 1)
d.line((0, 54, 150, 103, 320, 41), "#fbb097", 1)
d.rounded_rectangle((66, 88, 257, 128), 8, "#131b33", "#eaa988", 1)
d.text((78, 91), "Sumi  /  01:24", fill="#fff7ee", font=ImageFont.load_default(size=19))
d.text((79, 113), "Fine lines   /   RGB   +   gray", fill="#aec7e8", font=ImageFont.load_default(size=11))
for i, v in enumerate([0, 32, 64, 96, 128, 160, 192, 224, 255, (254,0,0), (5,240,4), (0,0,255), (255,216,0), (255,0,255), (0,255,255), (40,96,162)]):
    d.rectangle((20*i, 132, 20*i+20, 157), (v,)*3 if isinstance(v, int) else v)
for x in range(321):
    for y in range(158, 181):
        if x < 80:
            v = 255*((x+y) % 2)
        elif x < 160:
            v = 255*((x//3+y//3) % 2)
        elif x < 240:
            v = rng.randrange(76, 180)
        else:
            v = (x-240)*3
        d.point((x, y), (v,)*3)
im.save(OUT / "chart.png")
