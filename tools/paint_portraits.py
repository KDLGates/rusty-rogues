#!/usr/bin/env python3
"""Paints the townsfolk's dialogue portraits into assets/portraits/ (needs Pillow).

Each portrait is 48x48 pixels, built back to front from flat shapes. A shape is cel-shaded from
one lamp up and to the right: a lit rim on that side, a shadow on the other, and a dark edge of its
own colour. Faces are then finished pixel by pixel. The game embeds the PNGs, so run this after a
change: `python3 tools/paint_portraits.py [--sheet preview.png]`.
"""

import argparse
import math
from pathlib import Path

from PIL import Image, ImageDraw

SIZE = 48
OUT = Path(__file__).resolve().parent.parent / "assets" / "portraits"
INK = (26, 20, 30)


def ramp(*hexes):
    """Edge, shadow, base, light."""
    return tuple(tuple(int(h[i : i + 2], 16) for i in (0, 2, 4)) for h in hexes)


SKIN = ramp("6e3a34", "c4805f", "eab48c", "fad4ac")
RUDDY = ramp("6a3030", "bc6e54", "e29c78", "f4c09a")
PALE = ramp("6e4038", "c8906c", "eec09a", "fcdcb8")
WHITE_HAIR = ramp("5c5868", "a7a3ac", "d8d5d4", "f6f3ea")
BROWN = ramp("2a1a18", "4e3024", "764a30", "9c6a40")
COPPER = ramp("5a2016", "a04420", "d4682c", "f49a44")
BEARD = ramp("2c1c18", "58382a", "80543a", "a87850")
MOUSTACHE = ramp("4a4450", "8e8894", "bcb8bc", "e4e0dc")
RED = ramp("47101c", "85202c", "bc3432", "e45c42")
PLUM = ramp("2c1230", "522450", "763668", "9e5084")
LINEN = ramp("6a6270", "b0a89c", "dcd4c0", "f6f0da")
APRON = ramp("3a3844", "6c6a74", "96949a", "bcbab8")
HABIT = ramp("241614", "432c22", "62422e", "85603e")
ROPE = ramp("56401e", "8e7040", "c4a46a", "e4ca8c")
STEEL = ramp("2e3040", "5c5e72", "8e92a4", "d2d8e2")
BRASS = ramp("5a3810", "a87420", "e0aa34", "fcdc6c")
STRAW = ramp("5e4420", "a8843c", "dcbc62", "f6e08e")
BLUE = ramp("141c40", "2a3e74", "3e62a8", "5e8cc8")
TEAL = ramp("0e2a2c", "1e564e", "347e6c", "56aa8a")
LEATHER = ramp("24140e", "46291a", "6a4228", "8e5e36")
HILL = ramp("101c24", "1a2e34", "24403e", "325446")


class Canvas:
    def __init__(self):
        self.img = Image.new("RGB", (SIZE, SIZE), INK)
        self.px = self.img.load()

    def dot(self, x, y, c):
        if 0 <= x < SIZE and 0 <= y < SIZE:
            self.px[x, y] = c

    def dots(self, c, *points):
        for x, y in points:
            self.dot(x, y, c)

    def line(self, c, *points):
        ImageDraw.Draw(self.img).line(points, fill=c)

    def rect(self, c, x0, y0, x1, y1):
        ImageDraw.Draw(self.img).rectangle((x0, y0, x1, y1), fill=c)

    def stamp(self, x, y, rows, colours):
        for j, row in enumerate(rows):
            for i, ch in enumerate(row):
                if ch != ".":
                    self.dot(x + i, y + j, colours[ch])

    def shade(self, mask, r, lit=2, dim=3, edge=True):
        """Paints `mask` with the ramp `r`, lit from up and to the right."""
        m = mask.load()

        def inside(x, y):
            # The picture's border is not the edge of anything.
            x, y = min(max(x, 0), SIZE - 1), min(max(y, 0), SIZE - 1)
            return m[x, y] > 0

        for y in range(SIZE):
            for x in range(SIZE):
                if not m[x, y]:
                    continue
                if edge and not all(inside(x + a, y + b) for a, b in ((1, 0), (-1, 0), (0, 1), (0, -1))):
                    c = r[0]
                elif not inside(x - dim, y + dim * 2 // 3):
                    c = r[1]
                elif not inside(x + lit, y - lit):
                    c = r[3]
                else:
                    c = r[2]
                self.px[x, y] = c

    def oval(self, box, r, **kw):
        mask = Image.new("L", (SIZE, SIZE), 0)
        ImageDraw.Draw(mask).ellipse(box, fill=255)
        self.shade(mask, r, **kw)

    def poly(self, points, r, **kw):
        mask = Image.new("L", (SIZE, SIZE), 0)
        ImageDraw.Draw(mask).polygon(points, fill=255, outline=255)
        self.shade(mask, r, **kw)

    def backdrop(self, wall, glow, centre=(34, 16), reach=34.0):
        """A dim room: `wall`, warming towards a light at `centre` in dithered bands."""
        for y in range(SIZE):
            for x in range(SIZE):
                d = math.hypot(x - centre[0], y - centre[1]) / reach
                t = max(0.0, 1.0 - d) * 4.0
                step = int(t) + (1 if t - int(t) > ((x % 2) * 2 + (y % 2) * 3) % 4 / 4 + 0.125 else 0)
                k = step / 4.0
                self.px[x, y] = tuple(round(a + (b - a) * k) for a, b in zip(wall, glow))


def eyes(c, y, skin, iris, left=19, right=28, shut=0):
    """A pair of eyes three pixels wide, looking right; `shut` lowers the lids."""
    for x in (left, right):
        if shut >= 2:
            c.line(skin[0], (x, y + 1), (x + 2, y + 1))
            continue
        c.stamp(x, y, ["kkk", "wik", "sss"], {"k": INK, "w": (240, 236, 226), "i": iris, "s": skin[1]})
        if not shut:
            c.dot(x + 1, y + 1, iris)
            c.dot(x + 2, y + 1, INK)


def nose(c, skin, x=26, top=24, bottom=28):
    c.line(skin[1], (x, top), (x, bottom - 1))
    c.line(skin[3], (x + 1, top), (x + 1, bottom - 2))
    c.dots(skin[0], (x, bottom), (x + 1, bottom))
    c.dot(x + 2, bottom - 1, skin[1])


def neck(c, skin, x0=20, x1=29, y0=30, y1=38):
    c.rect(skin[1], x0, y0, x1, y1)
    c.rect(skin[2], x0 + 5, y0 + 4, x1, y1)


def cheeks(c, y=27, left=18, right=30):
    for x in (left, right):
        c.dots((226, 116, 100), (x, y), (x + 1, y), (x + 2, y))


def mara():
    c = Canvas()
    c.backdrop((30, 22, 34), (112, 70, 48))
    # Shelves of bottles.
    for y in (12, 25):
        c.rect(LEATHER[1], 0, y, 47, y + 1)
        c.line(LEATHER[0], (0, y + 2), (47, y + 2))
    for x, y, col in ((2, 7, TEAL), (6, 5, RED), (40, 6, RED), (44, 8, BLUE), (1, 20, BLUE), (43, 19, TEAL)):
        c.rect(col[1], x, y + 1, x + 2, y + (4 if y < 12 else 4))
        c.rect(col[2], x + 1, y + 2, x + 2, y + 4)
        c.dots(ROPE[2], (x + 1, y))
        c.dot(x + 2, y + 2, col[3])
    # Dress and apron.
    c.poly([(6, 47), (8, 39), (15, 35), (34, 35), (41, 39), (43, 47)], PLUM)
    neck(c, SKIN)
    c.poly([(19, 36), (24, 42), (30, 36), (30, 37), (19, 37)], SKIN, edge=False)
    c.poly([(16, 36), (20, 37), (24, 43), (28, 37), (33, 36), (31, 40), (33, 47), (15, 47), (17, 40)], LINEN)
    c.line(LINEN[1], (24, 44), (24, 47))
    # Kerchief tail behind, then the face.
    c.poly([(11, 16), (4, 22), (9, 22), (7, 27), (15, 20)], RED)
    c.oval((13, 9, 36, 35), SKIN, lit=2, dim=4)
    # Hair at the temples and the braid over the shoulder.
    c.poly([(13, 15), (22, 13), (18, 18), (16, 24), (16, 31), (12, 27)], BROWN)
    c.poly([(30, 13), (36, 15), (37, 24), (34, 20), (33, 17)], BROWN)
    for i, (x, y) in enumerate(((11, 27), (10, 31), (11, 35), (12, 39), (13, 42))):
        c.oval((x, y, x + 6 - i // 3, y + 5), BROWN, lit=1, dim=2)
    c.rect(RED[2], 14, 46, 17, 46)
    # Kerchief.
    c.poly([(12, 18), (13, 9), (19, 5), (29, 5), (35, 9), (37, 17), (30, 12), (20, 12)], RED)
    c.line(RED[0], (15, 10), (21, 7), (30, 8))
    c.dots(LINEN[2], (20, 9), (26, 7), (31, 10), (17, 13), (25, 10))
    # One brow up: she's naming a price.
    c.line(BROWN[1], (18, 19), (19, 18), (22, 19))
    c.line(BROWN[1], (27, 18), (29, 16), (31, 17))
    eyes(c, 20, SKIN, (74, 112, 72))
    c.dots(INK, (18, 20), (31, 20))
    nose(c, SKIN)
    cheeks(c)
    c.line(SKIN[0], (22, 30), (27, 31), (30, 29))
    c.line(RED[2], (23, 31), (27, 32))
    c.dot(33, 25, BRASS[2])
    c.dots(BRASS[3], (33, 26))
    return c


def edric():
    c = Canvas()
    c.backdrop((22, 22, 36), (96, 80, 70), centre=(40, 12))
    # An abbey arch and a candle.
    draw = ImageDraw.Draw(c.img)
    draw.arc((3, 2, 44, 50), 180, 360, fill=(70, 66, 80), width=2)
    c.rect((70, 66, 80), 3, 26, 4, 47)
    c.rect((70, 66, 80), 43, 26, 44, 47)
    c.rect(LINEN[1], 40, 24, 41, 33)
    c.dot(41, 25, LINEN[3])
    c.stamp(39, 19, [".y..", ".yy.", "yly.", ".yo."], {"y": BRASS[2], "l": (255, 250, 214), "o": COPPER[2]})
    # Habit and cowl.
    c.poly([(4, 47), (7, 38), (14, 32), (35, 32), (42, 38), (45, 47)], HABIT)
    c.poly([(10, 36), (13, 28), (18, 33), (31, 33), (36, 28), (39, 36), (25, 43)], HABIT, lit=1)
    neck(c, PALE)
    # Head: a bare crown, a fringe of white.
    c.oval((13, 5, 36, 33), PALE, lit=3, dim=4)
    c.poly([(13, 14), (17, 13), (16, 20), (18, 27), (14, 29), (11, 23), (11, 17)], WHITE_HAIR)
    c.poly([(36, 13), (33, 13), (34, 21), (33, 27), (36, 28), (38, 21), (38, 16)], WHITE_HAIR)
    c.dots((255, 236, 212), (27, 8), (28, 8), (29, 9), (27, 9))
    c.line(PALE[1], (20, 13), (29, 13))
    c.line(PALE[1], (22, 15), (27, 15))
    # Heavy brows, tired kind eyes.
    eyes(c, 19, PALE, (86, 108, 140), shut=1)
    c.line(WHITE_HAIR[3], (17, 19), (19, 17), (22, 18))
    c.line(WHITE_HAIR[2], (27, 18), (30, 17), (32, 19))
    c.line(PALE[1], (19, 23), (21, 23))
    c.line(PALE[1], (28, 23), (30, 23))
    nose(c, PALE, top=21, bottom=26)
    # Beard.
    c.poly(
        [(15, 25), (19, 27), (23, 26), (27, 27), (30, 26), (34, 24), (34, 32), (31, 39), (27, 44), (24, 41),
         (21, 43), (17, 37), (15, 31)],
        WHITE_HAIR,
    )
    c.line(WHITE_HAIR[1], (21, 29), (24, 28), (27, 28), (30, 30))
    c.line((110, 62, 58), (23, 30), (27, 30))
    for x, y in ((19, 33), (23, 35), (28, 34), (31, 31), (25, 38)):
        c.line(WHITE_HAIR[1], (x, y), (x - 1, y + 3))
    # The book of records, and the hand that holds it.
    c.poly([(31, 37), (43, 35), (45, 46), (33, 47)], RED)
    c.line(LINEN[2], (33, 46), (44, 45))
    c.dots(BRASS[3], (38, 40), (38, 41), (37, 41), (39, 41), (38, 42))
    c.oval((28, 40, 35, 45), PALE, lit=1, dim=2)
    c.line(PALE[0], (30, 42), (33, 42))
    c.line(ROPE[2], (12, 47), (16, 44), (20, 47))
    return c


def hask():
    c = Canvas()
    c.backdrop((24, 22, 34), (104, 64, 50), centre=(40, 22))
    # The watch's banner and a spear haft.
    c.rect(RED[0], 2, 0, 9, 24)
    c.poly([(2, 24), (5, 29), (9, 24)], RED, edge=False)
    c.rect(BRASS[1], 2, 3, 9, 4)
    c.rect(LEATHER[2], 43, 6, 44, 47)
    c.poly([(43, 0), (45, 5), (44, 8), (42, 5)], STEEL)
    # Coat, facings, buttons, epaulettes.
    c.poly([(3, 47), (6, 38), (13, 34), (36, 34), (43, 38), (46, 47)], RED)
    neck(c, RUDDY, 18, 31, 29, 38)
    c.poly([(15, 35), (20, 33), (24, 40), (29, 33), (34, 35), (28, 47), (21, 47)], LEATHER)
    c.dots(BRASS[3], (24, 42), (25, 42), (24, 46), (25, 46))
    c.dots(BRASS[1], (24, 43), (25, 43), (24, 47), (25, 47))
    for x0 in (5, 34):
        c.oval((x0, 34, x0 + 10, 40), BRASS, lit=1, dim=2)
        for x in range(x0 + 1, x0 + 10, 2):
            c.line(BRASS[1], (x, 40), (x, 42))
    # A square jaw.
    c.poly([(13, 13), (36, 13), (36, 27), (32, 34), (27, 36), (21, 36), (16, 33), (13, 26)], RUDDY, dim=4)
    for x, y in ((17, 30), (19, 33), (22, 34), (29, 33), (32, 30), (34, 27), (15, 28), (26, 34)):
        c.dot(x, y, (150, 110, 100))
    # Helm with a brim and a ridge.
    c.poly([(12, 15), (13, 8), (18, 3), (24, 1), (31, 3), (36, 8), (37, 15)], STEEL, lit=3)
    c.line(STEEL[3], (25, 2), (25, 11))
    c.line(STEEL[1], (24, 2), (24, 11))
    c.poly([(9, 13), (40, 13), (39, 16), (10, 16)], STEEL, lit=1, dim=1)
    c.dots(BRASS[3], (13, 14), (19, 14), (31, 14), (37, 14))
    c.poly([(12, 16), (15, 16), (14, 27), (12, 24)], STEEL, lit=1, dim=1)
    # Patch over the near eye, scar through it; the other misses nothing.
    c.line(LEATHER[0], (15, 17), (33, 22))
    c.oval((17, 17, 23, 23), LEATHER, lit=1, dim=2)
    c.line((160, 72, 66), (20, 24), (19, 27))
    c.line(MOUSTACHE[2], (27, 19), (29, 18), (32, 19))
    c.stamp(28, 20, ["kkk", "wik", "sss"], {"k": INK, "w": (240, 236, 226), "i": (92, 120, 150), "s": RUDDY[1]})
    c.dot(29, 21, (70, 96, 130))
    nose(c, RUDDY, x=25, top=20, bottom=27)
    # The handlebar.
    c.poly(
        [(25, 28), (20, 28), (15, 31), (12, 30), (10, 26), (10, 31), (13, 34), (18, 34), (25, 31), (32, 34),
         (37, 34), (40, 31), (40, 26), (38, 30), (35, 31), (30, 28)],
        MOUSTACHE,
        lit=1,
        dim=2,
    )
    c.line(MOUSTACHE[1], (25, 29), (25, 31))
    c.line(RUDDY[0], (22, 34), (28, 34))
    return c


def pell():
    c = Canvas()
    c.backdrop((24, 34, 58), (116, 100, 96), centre=(30, 34), reach=40)
    # Stars, and hills with a sheep that isn't Clover.
    c.dots((220, 224, 240), (3, 4), (44, 3), (41, 22), (6, 23), (2, 14))
    c.poly([(0, 36), (10, 29), (20, 37), (34, 31), (47, 36), (47, 47), (0, 47)], HILL, edge=False)
    c.oval((39, 31, 46, 36), LINEN, lit=1, dim=2)
    c.rect(INK, 45, 32, 46, 34)
    c.dots(INK, (40, 37), (43, 37))
    # Shirt and overalls.
    c.poly([(7, 47), (9, 39), (16, 34), (33, 34), (40, 39), (42, 47)], LINEN)
    neck(c, RUDDY)
    c.poly([(16, 41), (33, 41), (35, 47), (14, 47)], BLUE)
    c.poly([(13, 36), (16, 35), (20, 42), (16, 43)], BLUE, lit=1, dim=1)
    c.poly([(33, 35), (36, 36), (33, 43), (29, 42)], BLUE, lit=1, dim=1)
    c.dots(BRASS[3], (18, 42), (31, 42))
    # A round face with big ears.
    c.oval((9, 21, 16, 28), RUDDY, lit=1, dim=2)
    c.oval((33, 21, 40, 28), RUDDY, lit=1, dim=2)
    c.oval((12, 12, 37, 36), RUDDY, lit=2, dim=4)
    c.poly([(13, 17), (18, 16), (14, 26), (12, 22)], STRAW, lit=1, dim=1)
    c.poly([(36, 17), (32, 16), (35, 24), (37, 22)], STRAW, lit=1, dim=1)
    # The hat.
    c.poly([(14, 14), (15, 5), (19, 2), (30, 2), (34, 5), (35, 14)], STRAW, lit=2)
    c.rect(RED[1], 15, 10, 34, 12)
    c.line(RED[3], (25, 10), (33, 10))
    c.oval((2, 11, 47, 18), STRAW, lit=1, dim=2)
    for x in range(6, 44, 4):
        c.dot(x, 15 + (x // 4) % 2, STRAW[1])
    c.line(RUDDY[1], (15, 19), (34, 19))
    # Wide eyes: he's seen the green lights.
    c.line(STRAW[0], (18, 20), (21, 20))
    c.line(STRAW[0], (28, 19), (31, 20))
    for x in (19, 28):
        c.stamp(x - 0, 21, [".kk.", "kwik", "kwwk", ".ss."], {"k": INK, "w": (244, 240, 230), "i": INK, "s": RUDDY[1]})
    nose(c, RUDDY, x=25, top=24, bottom=28)
    cheeks(c, 28, 15, 31)
    cheeks(c, 29, 15, 31)
    c.dots((150, 80, 60), (18, 25), (20, 26), (31, 25), (29, 26))
    # Mid-ramble, with a gap in his teeth and a stalk of wheat.
    c.stamp(21, 30, ["kkkkkkkk", "kwwkwwwk", ".kmmmmk.", "..kkkk.."], {"k": RUDDY[0], "w": LINEN[3], "m": RED[0]})
    c.line(STRAW[2], (28, 31), (41, 25))
    for x, y in ((40, 24), (42, 23), (41, 27), (43, 25), (44, 22)):
        c.dots(STRAW[3], (x, y))
        c.dot(x, y + 1, STRAW[1])
    return c


def wren():
    c = Canvas()
    c.backdrop((28, 28, 48), (126, 92, 58), centre=(39, 27), reach=30)
    # A smaller body, lower in the frame.
    c.poly([(9, 47), (11, 41), (17, 37), (30, 37), (36, 41), (38, 47)], TEAL)
    neck(c, SKIN, 20, 27, 34, 40)
    c.poly([(17, 37), (23, 43), (30, 37), (27, 36), (23, 39), (20, 36)], LEATHER, lit=1, dim=1)
    # A mop of copper hair behind the face.
    c.poly(
        [(8, 33), (11, 27), (8, 20), (12, 13), (18, 9), (26, 8), (33, 11), (38, 17), (37, 26), (40, 31), (33, 31),
         (14, 35), (12, 31)],
        COPPER,
    )
    c.oval((12, 14, 35, 38), SKIN, lit=2, dim=4)
    # Fringe and a lick that won't lie down.
    c.poly([(11, 24), (12, 15), (19, 11), (30, 11), (35, 17), (36, 23), (32, 18), (30, 22), (27, 17), (22, 21),
            (21, 17), (16, 22), (14, 20)], COPPER)
    c.poly([(22, 10), (23, 3), (28, 5), (26, 6), (26, 10)], COPPER, lit=1, dim=1)
    c.line(COPPER[3], (18, 14), (24, 12))
    c.line(COPPER[1], (16, 24), (17, 22))
    # Enormous eyes.
    for x in (17, 27):
        c.stamp(
            x,
            23,
            [".kkk.", "kwiik", "kiiwk", "kwiik", ".sss."],
            {"k": INK, "w": (250, 248, 238), "i": (58, 120, 96), "s": SKIN[1]},
        )
    c.line(COPPER[1], (17, 21), (20, 20))
    c.line(COPPER[1], (28, 20), (31, 21))
    c.dots(SKIN[1], (25, 29), (25, 30))
    c.dot(26, 30, SKIN[0])
    cheeks(c, 30, 15, 30)
    c.dots((180, 104, 72), (17, 29), (19, 29), (29, 29), (31, 29), (30, 28), (18, 28))
    # A grin with a tooth gone.
    c.stamp(20, 32, ["k......k", "kwwkwwwk", ".kmmmmk.", "..kkkk.."], {"k": SKIN[0], "w": LINEN[3], "m": RED[1]})
    # Something shiny, held up.
    c.poly([(35, 47), (37, 37), (41, 36), (43, 47)], TEAL, lit=1, dim=2)
    c.oval((36, 32, 43, 38), SKIN, lit=1, dim=2)
    c.oval((35, 22, 45, 33), BRASS, lit=2, dim=3)
    c.oval((38, 25, 42, 30), BRASS, lit=1, dim=1)
    c.line(SKIN[0], (37, 34), (41, 33))
    c.stamp(41, 19, ["..z..", "..z..", "zzwzz", "..z..", "..z.."], {"z": (255, 236, 150), "w": (255, 255, 255)})
    return c


def bram():
    c = Canvas()
    c.backdrop((30, 20, 24), (130, 80, 44), centre=(36, 14))
    # Kegs behind the bar.
    for x, y in ((-6, 2), (35, 3), (36, 19)):
        c.oval((x, y, x + 16, y + 15), LEATHER, lit=2, dim=3)
        c.line(STEEL[1], (x + 2, y + 4), (x + 14, y + 4))
        c.line(STEEL[1], (x + 2, y + 11), (x + 14, y + 11))
    # Broad shoulders, shirt sleeves, apron.
    c.poly([(2, 47), (5, 37), (13, 33), (36, 33), (43, 37), (46, 47)], LINEN)
    neck(c, SKIN, 18, 31, 29, 37)
    c.poly([(16, 39), (33, 39), (35, 47), (14, 47)], APRON)
    c.line(LEATHER[2], (14, 35), (17, 40))
    c.line(LEATHER[2], (35, 35), (32, 40))
    # A bald crown, side hair, ears.
    c.oval((9, 18, 15, 26), SKIN, lit=1, dim=2)
    c.oval((34, 18, 40, 26), SKIN, lit=1, dim=2)
    c.oval((12, 5, 37, 33), SKIN, lit=3, dim=4)
    c.dots((255, 232, 206), (28, 8), (29, 8), (30, 9), (28, 9))
    c.poly([(12, 14), (16, 13), (15, 21), (17, 26), (13, 26), (11, 20)], BEARD, lit=1, dim=1)
    c.poly([(37, 14), (34, 13), (34, 21), (32, 26), (36, 26), (38, 20)], BEARD, lit=1, dim=1)
    # Eyes creased from listening.
    c.line(BEARD[1], (18, 16), (20, 15), (22, 16))
    c.line(BEARD[1], (28, 16), (30, 15), (32, 16))
    for x in (19, 28):
        c.line(INK, (x, 20), (x + 1, 19), (x + 2, 19), (x + 3, 20))
        c.line(SKIN[1], (x, 22), (x + 2, 22))
    c.dots(SKIN[1], (17, 19), (17, 21), (33, 19), (33, 21))
    nose(c, SKIN, x=25, top=19, bottom=25)
    c.dots((214, 112, 96), (25, 24), (27, 24))
    cheeks(c, 24, 17, 30)
    # A full brown beard and a small dry smile.
    c.poly(
        [(13, 23), (18, 27), (23, 25), (26, 26), (29, 25), (32, 27), (36, 22), (36, 31), (32, 37), (27, 40),
         (22, 40), (17, 37), (13, 31)],
        BEARD,
    )
    c.line(BEARD[1], (20, 29), (23, 27), (25, 28), (28, 27), (31, 29))
    c.line((196, 108, 92), (23, 30), (28, 30), (30, 29))
    # The mug, never empty.
    c.rect(LEATHER[0], 34, 33, 44, 46)
    c.rect(LEATHER[2], 35, 34, 43, 45)
    c.rect(LEATHER[3], 40, 34, 42, 45)
    c.line(STEEL[2], (35, 36), (43, 36))
    c.line(STEEL[2], (35, 43), (43, 43))
    c.line(LEATHER[0], (44, 36), (46, 37), (46, 42), (44, 43))
    for box in ((33, 29, 38, 35), (36, 28, 42, 34), (40, 30, 45, 34)):
        c.oval(box, LINEN, lit=1, dim=1, edge=False)
    c.dots(LINEN[3], (34, 35), (34, 36))
    c.oval((29, 38, 37, 44), SKIN, lit=1, dim=2)
    c.line(SKIN[0], (32, 40), (36, 40))
    c.line(SKIN[0], (32, 42), (36, 42))
    return c


PORTRAITS = {"mara": mara, "edric": edric, "hask": hask, "pell": pell, "wren": wren, "bram": bram}


def main():
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("--sheet", help="also save all six side by side, enlarged, to look at")
    sheet_path = args.parse_args().sheet
    OUT.mkdir(parents=True, exist_ok=True)
    images = []
    for name, paint in PORTRAITS.items():
        img = paint().img
        img.save(OUT / f"{name}.png", optimize=True)
        images.append(img)
    if sheet_path:
        cell = SIZE * 8
        sheet = Image.new("RGB", (cell * 3 + 32, cell * 2 + 24), (12, 10, 16))
        for i, img in enumerate(images):
            sheet.paste(img.resize((cell, cell), Image.NEAREST), (8 + i % 3 * (cell + 8), 8 + i // 3 * (cell + 8)))
        sheet.save(sheet_path)


if __name__ == "__main__":
    main()
