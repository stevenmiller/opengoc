# SPDX-License-Identifier: GPL-3.0-or-later
"""An evening edition for the first tab on the right-hand page."""
import os
from pathlib import Path
from random import Random

from PIL import Image, ImageDraw, ImageFilter, ImageFont

from .board import Board
from .tailors import MARGIN


CROPS = {'A': (-85, 24, 1634, 903), 'B': (111, 55, 1254, 693)}


def headline():
    # Private build input (see THIRD_PARTY.md): NEWS_FONT, else the owner's pick in the private font cache.
    default = Path.home() / '.cache' / 'opengoc' / 'AlfaSlabOne-Regular.ttf'
    path = os.getenv('NEWS_FONT') or (str(default) if default.is_file() else None)
    if not path:
        raise ValueError('set NEWS_FONT to Alfa Slab One or Playfair Display (see THIRD_PARTY.md)')
    font = ImageFont.truetype(path, 330)
    family, _ = font.getname()
    if family == 'Playfair Display':
        font.set_variation_by_name('Black')
    elif family != 'Alfa Slab One':
        raise ValueError('NEWS_FONT: expected Alfa Slab One or Playfair Display (see THIRD_PARTY.md)')

    # Keep the type's square terminals: no stroked outline. Set from the
    # ink bounds so the R, A and the final mark still have daylight between.
    letters = 'EXTRA!'
    boxes = [font.getbbox(letter) for letter in letters]
    top = min(b[1] for b in boxes)
    bottom = max(b[3] for b in boxes)
    gap = 17
    width = sum(b[2]-b[0] for b in boxes)+gap*(len(letters)-1)
    strip = Image.new('L', (width, bottom-top))
    pen = ImageDraw.Draw(strip)
    x = 0
    for letter, (left, _, right, _) in zip(letters, boxes):
        pen.text((x-left, -top), letter, 255, font)
        x += right-left+gap
    if family == 'Playfair Display':
        # Give the hairlines enough ink to survive the compact book. A
        # square footprint keeps corners square, unlike a rounded stroke.
        strip = strip.filter(ImageFilter.MaxFilter(9))
    return strip.crop(strip.getbbox()).resize((926, 186), Image.Resampling.LANCZOS)


def street():
    """Small two-tone cut: shop awning, three hats and a saloon."""
    image = Image.new('RGB', (486, 263), '#d7b98f')
    d = ImageDraw.Draw(image)
    dark, mid, light = '#463a30', '#8a7661', '#f7dcb3'
    for x, roof, width in [(0, 14, 58), (56, 74, 48), (181, 99, 58), (271, 58, 81),
                           (324, 25, 80), (394, 0, 112)]:
        d.rectangle((x, roof, x+width, 207), fill=mid)
        d.rectangle((x-2, roof, x+width, roof+6), fill='#695543')
        for u in range(x+6, x+width-13, 23):
            for y in range(roof+11, 127, 34):
                d.rectangle((u, y, u+13, y+21), fill='#695642')
                d.line((u+3, y+3, u+3, y+19), fill='#ac987d', width=4)
    for x in range(318, 518, 21):
        d.polygon([(x, 83), (x+21, 83), (x-4, 116), (x-25, 116)],
                  fill=light if x%2 else '#695542')
    d.polygon([(0, 250), (215, 168), (486, 179), (486, 263), (0, 263)], fill=mid)
    for x, y, r in [(291, 141, 13), (356, 126, 21), (444, 140, 17)]:
        d.ellipse((x-r, y, x+r, y+2*r), fill=dark)
        d.rounded_rectangle((x-r, y-r, x+r, y+6), 6, fill=dark)
        d.ellipse((x-1.7*r, y-3, x+1.7*r, y+6), fill=dark)
        d.polygon([(x, y+r), (x-2*r, y+2*r), (x-2.4*r, y+5*r), (x-1.6*r, y+5*r),
                   (x-2*r, 262), (x+2*r, 262), (x+2.1*r, y+2*r)], fill=dark)
        d.line((x-2*r, y+2*r, x, y+1.4*r, x+r, y+2*r), fill=mid, width=4)
    d.rounded_rectangle((-9, 93, 161, 220), 23, fill=dark)
    for x, w in [(10, 26), (45, 25), (83, 65)]:
        d.rectangle((x, 114, x+w, 152), fill='#bda585')
    d.rounded_rectangle((-10, 152, 247, 232), 18, fill=dark)
    d.ellipse((73, 197, 128, 277), fill='#352921')
    d.ellipse((87, 219, 117, 260), fill=mid)
    d.arc((47, 169, 158, 305), 180, 340, fill='#a38c71', width=10)
    d.polygon([(90, 155), (147, 144), (231, 160), (184, 173)], fill=mid)
    d.rounded_rectangle((177, 159, 251, 224), 13, fill=dark, outline='#b89f80', width=5)
    for x in (166, 256):
        d.ellipse((x-15, 164, x+15, 195), fill=light, outline=mid, width=4)
    d.line((135, 220, 278, 211), fill='#d4b792', width=7)
    for y in range(0, 263, 5):
        for x in range(y%2*2, 486, 5):
            d.point((x, y), fill=light)
    return image


def edition(rng, front):
    page = Image.new('RGBA', (1030, 835))
    d = ImageDraw.Draw(page)
    corners = [(0, 0), (1029, 0), (1029, 834), (0, 834)]
    for j in range(4):
        edge = []
        for (x, y), (u, v) in zip(corners, corners[1:]+corners[:1]):
            for t in range(40):
                edge.append((x+(u-x)*t/40+rng.randrange(-6, 7), y+(v-y)*t/40+rng.randrange(-6, 7)))
        d.polygon(edge, fill=['#8e623a', '#c99459', '#edc68f', '#f4d6a7'][j])
        corners = [(x+7 if x < 500 else x-7, y+7 if y < 400 else y-7) for x, y in corners]

    def columns(x, y, width, n):
        for row in range(n):
            pos = x
            while pos < x+width-18:
                end = min(pos+rng.randrange(32, 107), x+width)
                d.line((pos, y, end, y+rng.randrange(-2, 3)), fill=rng.choice(('#82684f', '#987859', '#af906d')),
                       width=rng.randrange(7, 12))
                pos = end+8
            y += 21

    ink = '#75614e'
    for x in (58, 789):
        columns(x, 58, 174, 2)
    for x in range(307, 717, 23):
        y = rng.randrange(59, 87)-int(39*(1-abs(x-512)/205))
        d.rectangle((x, y, x+24, 97), fill=ink)
        d.rectangle((x+5, y-9, x+17, y), fill=ink)
    d.line((518, 12, 518, 70), fill=ink, width=6)
    d.line((42, 110, 988, 110), fill=ink, width=10)
    if front:
        page.paste('#30261f', (52, 130, 978, 316), headline())
        d.line((43, 338, 985, 338), fill=ink, width=11)
        for x in (55, 784):
            columns(x, 371, 196, 21)
        for x in (267, 762):
            d.line((x, 365, x, 791), fill=ink, width=3)
        page.paste(street(), (272, 365))
        for x in (284, 532):
            columns(x, 654, 213, 7)
        d.polygon([(811, 829), (1025, 688), (1001, 779)], fill='#93643d')
        d.polygon([(811, 829), (1030, 686), (934, 782)], fill='#ffdfac')
        d.polygon([(17, 18), (92, 0), (28, 84)], fill='#b38455')
    else:
        for x in (55, 285, 517, 748):
            columns(x, 138, 205, 32)
        page = Image.blend(page, Image.new('RGBA', page.size, '#643a1800'), .22)
    return page


def illustration(crop=None):
    p = Board([86, 72, 41], [62, 58, 32])
    rng = Random(81)
    for x, y, angle, front in [(810, 608, -11, False), (618, 531, 14, False), (767, 514, 8, True)]:
        sheet = edition(rng, front).rotate(angle, Image.Resampling.BICUBIC, expand=True)
        p.image.paste(sheet, (MARGIN+x-sheet.width//2, y-sheet.height//2), sheet)
    # Keep the small print and faces sharper than the background brushwork.
    return p.finish(CROPS[crop] if crop else None, detail=True)
