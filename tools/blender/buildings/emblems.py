# SPDX-License-Identifier: GPL-3.0-or-later
"""Original enamel roof signs. Draw upright after rotating the model, before cutting tiles."""
from math import cos, pi, sin

from PIL import Image, ImageDraw

INK, PAPER, GOLD, RED = '#172539', '#d8c9a8', '#ac9265', '#c52b26'
BLUE, GREEN, RUST = '#215587', '#08645b', '#943427'
CIVIC = ('flag', 'scales', 'case', 'shield', 'helmet', 'cross', 'columns', 'badge',
         'bolt', 'bath', 'train', 'book', 'mail', 'drop')
MILLS = ('cleaver', 'hammer', 'tin', 'mixer', 'urn', 'candle', 'hide', 'anchor', 'gear', 'spade',
         'wrench', 'mill', 'grain', 'truck', 'paw', 'pane', 'snow', 'nail', 'saw', 'magnet',
         'pine', 'bottle', 'news', 'parcel', 'paper', 'mast', 'shears', 'anvil', 'brick', 'boot',
         'spool', 'loom', 'wheel')
SIGNS = {(3, 31): 'bag', (3, 67): 'coin', (3, 68): 'key', (3, 103): 'bed', (6, 152): 'crate',
         (7, 0): 'soup', (7, 1): 'church', (7, 2): 'home'}
SIGNS.update({(8, n): s for n, s in enumerate(CIVIC)})
SIGNS.update({(3, n): s for n, s in enumerate(MILLS, 117)})


def star(x, y, radius, points=5):
    return [(x+cos(i*pi/points-pi/2)*radius*(.48 if i%2 else 1),
             y+sin(i*pi/points-pi/2)*radius*(.48 if i%2 else 1)) for i in range(points*2)]


def glyph(name):
    # A deliberately small drawing grid keeps strokes broad at plan scale.
    im = Image.new('RGBA', (32, 32))
    d = ImageDraw.Draw(im)

    def box(x, y, u, v, fill=INK):
        d.rectangle((x, y, u, v), fill)

    def line(points, width=4, fill=INK):
        d.line(points, fill, width, joint='curve')

    def poly(points, fill=INK):
        d.polygon(points, fill)

    def oval(x, y, r, fill=INK):
        d.ellipse((x-r, y-r, x+r, y+r), fill)

    if name == 'anchor':
        oval(16, 6, 5); oval(16, 6, 2, PAPER)
        box(14, 8, 18, 27); box(7, 11, 25, 14)
        line([(5, 20), (8, 25), (16, 28), (24, 25), (27, 20)], 5)
        for x in (5, 27):
            poly([(x, 15), (x-5, 23), (x+5, 23)])
    elif name == 'bag':
        d.ellipse((8, 1, 23, 21), outline=INK, width=4)
        poly([(5, 9), (26, 9), (30, 29), (1, 29)], RUST)
        box(7, 14, 24, 17, PAPER); box(12, 21, 19, 24, GOLD)
    elif name == 'coin':
        from ui_art import dollar
        oval(16, 16, 15); oval(16, 16, 12.6, GOLD)
        line(dollar.bowls(16, 16, 5, -6.2), 3); box(15, 5, 16, 26)
    elif name == 'key':
        oval(10, 10, 9); oval(10, 10, 4, PAPER)
        line([(15, 15), (28, 28)], 6); line([(22, 22), (17, 27)])
    elif name == 'bed':
        box(1, 8, 4, 26); box(1, 17, 30, 22); box(27, 13, 30, 26)
        oval(9, 13, 3, RED); box(14, 10, 29, 16, BLUE)
    elif name == 'crate':
        from ui_art.avenue import mark
        return mark('crate')
    elif name == 'soup':
        d.pieslice((1, 3, 30, 29), 0, 180, RUST); box(9, 26, 22, 29)
        for x in (7, 16, 25):
            line([(x, 12), (x-2, 7), (x+1, 2)], 3)
    elif name == 'church':
        box(13, 1, 18, 30); box(4, 9, 27, 14)
    elif name == 'home':
        poly([(1, 14), (16, 1), (31, 14), (27, 14), (27, 29), (5, 29), (5, 14)])
        oval(13, 16, 4, GOLD); oval(19, 16, 4, GOLD); poly([(9, 17), (23, 17), (16, 25)], GOLD)
    elif name == 'flag':
        box(4, 2, 7, 29); box(1, 27, 13, 30)
        poly([(8, 3), (18, 2), (29, 6), (29, 21), (18, 17), (8, 18)], RED)
        box(8, 3, 17, 11, BLUE); line([(9, 14), (17, 13), (28, 17)], 2, PAPER)
    elif name == 'scales':
        box(14, 2, 17, 28); box(7, 26, 24, 29); box(4, 6, 27, 9)
        for x in (6, 25):
            line([(x-5, 18), (x, 8), (x+5, 18)], 2)
            d.pieslice((x-6, 12, x+6, 23), 0, 180, RUST)
    elif name == 'case':
        box(9, 3, 22, 10); box(13, 6, 18, 9, PAPER); box(2, 9, 29, 27)
        box(2, 16, 29, 18, GOLD); box(13, 14, 18, 21, PAPER)
    elif name == 'shield':
        poly([(2, 5), (16, 1), (29, 5), (27, 21), (16, 31), (4, 21)], BLUE)
        poly(star(16, 15, 10), PAPER)
    elif name == 'helmet':
        d.ellipse((4, 5, 27, 26), RED); box(1, 21, 30, 25, RUST)
        box(12, 2, 19, 21, RUST); oval(16, 14, 5, GOLD)
    elif name == 'cross':
        box(11, 2, 20, 29, RED); box(2, 11, 29, 20, RED)
    elif name == 'columns':
        poly([(1, 10), (16, 1), (30, 10)]); box(2, 26, 29, 29)
        for x in (5, 14, 23):
            box(x, 12, x+3, 24, BLUE)
    elif name == 'badge':
        poly(star(16, 16, 16, 6)); oval(16, 16, 8); oval(16, 16, 5, GOLD)
    elif name == 'bolt':
        poly([(16, 1), (27, 1), (18, 12), (28, 12), (8, 31), (13, 19), (3, 19)], RUST)
    elif name == 'bath':
        for y in (7, 16, 25):
            line([(2, y+2), (9, y-2), (22, y+2), (29, y-2)], 4, BLUE)
    elif name == 'train':
        d.rounded_rectangle((5, 2, 26, 23), 5, INK)
        box(9, 6, 22, 12, PAPER); oval(11, 18, 2, GOLD); oval(21, 18, 2, GOLD)
        for x in (8, 23):
            line([(x, 23), (x-4 if x == 8 else x+4, 30)])
        box(7, 26, 24, 28)
    elif name == 'book':
        for x, y in ((1, 14), (30, 17)):
            poly([(x, 4), (y, 8), (y, 29), (x, 25)], BLUE)
            line([(x, 10), (y, 14)], 2, PAPER)
    elif name == 'mail':
        box(1, 5, 30, 26); line([(1, 8), (16, 19), (30, 8)], 3, PAPER)
    elif name == 'drop':
        oval(16, 20, 10, BLUE); poly([(6, 19), (16, 1), (26, 19)], BLUE)
        line([(10, 19), (11, 23), (15, 26)], 3, PAPER)
    elif name == 'cleaver':
        poly([(2, 11), (13, 1), (25, 13), (15, 24)]); line([(18, 16), (29, 28)], 5, RUST)
    elif name == 'hammer':
        line([(22, 10), (6, 29)], 6, RUST); line([(10, 3), (29, 18)], 8)
    elif name == 'tin':
        box(6, 6, 25, 26); d.ellipse((6, 2, 25, 10), INK); d.ellipse((6, 22, 25, 30), INK)
        box(6, 11, 25, 21, RED); box(10, 14, 21, 17, PAPER)
    elif name == 'mixer':
        poly([(1, 13), (10, 3), (27, 10), (20, 22), (9, 22)], RUST)
        line([(3, 24), (27, 24)]); oval(10, 27, 4); line([(25, 8), (30, 3)])
    elif name == 'urn':
        oval(16, 19, 10, RUST); box(11, 5, 21, 16, RUST); box(8, 2, 24, 5); box(7, 15, 25, 18, GOLD)
    elif name == 'candle':
        poly([(18, 0), (10, 9), (15, 14), (22, 10)], RED); box(10, 15, 21, 28); box(5, 27, 26, 30)
    elif name == 'hide':
        poly([(2, 6), (9, 1), (16, 6), (23, 1), (30, 6), (24, 14), (30, 25), (23, 30), (16, 26), (8, 30), (1, 25), (7, 14)], RUST)
    elif name in ('gear', 'wheel'):
        oval(16, 16, 12 if name == 'gear' else 15)
        for a in range(0, 180, 30):
            x, y = 15*cos(a*pi/180), 15*sin(a*pi/180)
            line([(16-x, 16-y), (16+x, 16+y)], 5)
        oval(16, 16, 6 if name == 'gear' else 11, PAPER)
        if name == 'wheel':
            for dx, dy in ((0, 12), (10, 6), (-10, 6)):
                line([(16-dx, 16-dy), (16+dx, 16+dy)], 3)
    elif name == 'spade':
        line([(10, 21), (26, 5)]); oval(24, 7, 6); oval(24, 7, 3, PAPER)
        poly([(2, 16), (10, 12), (20, 22), (13, 29), (2, 30)], BLUE)
    elif name == 'wrench':
        line([(6, 26), (22, 10)], 7); oval(21, 10, 9); poly([(13, 0), (21, 12), (30, 0)], PAPER)
    elif name == 'mill':
        poly([(2, 16), (11, 10), (11, 16), (20, 10), (20, 16), (23, 16), (23, 2), (29, 2), (29, 29), (2, 29)])
        for x in (5, 13, 21):
            box(x, 21, x+4, 24, GOLD)
    elif name == 'grain':
        box(14, 5, 17, 30, GREEN)
        for y in (2, 11, 20):
            for x in (5, 27):
                line([(x, y), (16, y+7)], 5, GREEN)
    elif name == 'truck':
        box(1, 6, 18, 21, RUST); box(20, 10, 27, 21); box(17, 16, 30, 22)
        oval(7, 25, 4); oval(24, 25, 4)
    elif name == 'paw':
        for x, y in ((4, 13), (12, 6), (21, 6), (28, 13)):
            oval(x, y, 3)
        d.ellipse((7, 14, 25, 28), INK)
    elif name == 'pane':
        box(3, 2, 28, 29, BLUE)
        for x in (6, 18):
            for y in (5, 17):
                box(x, y, x+7, y+8, PAPER)
    elif name == 'snow':
        for x, y in ((0, 15), (13, 8), (-13, 8)):
            line([(16-x, 16-y), (16+x, 16+y)], 4, BLUE)
        oval(16, 16, 5, BLUE); oval(16, 16, 2, PAPER)
    elif name == 'nail':
        for x in (8, 23):
            box(x-6, 4, x+6, 8); poly([(x-3, 9), (x+3, 9), (x, 29)])
    elif name == 'saw':
        poly([(2, 22), (19, 5), (26, 12), (19, 19), (15, 18), (15, 22), (11, 21), (11, 25), (7, 24), (7, 28)])
        line([(20, 3), (29, 12)], 6, RUST)
    elif name == 'magnet':
        d.arc((3, 4, 28, 29), 0, 180, RED, 7)
        for x in (3, 22):
            box(x, 4, x+6, 18, RED); box(x, 2, x+6, 8)
    elif name == 'pine':
        box(13, 21, 18, 30); poly([(16, 0), (27, 15), (22, 15), (30, 24), (2, 24), (10, 15), (5, 15)], GREEN)
    elif name == 'bottle':
        box(10, 2, 21, 6, RUST); poly([(11, 7), (20, 7), (26, 15), (26, 29), (5, 29), (5, 15)], BLUE)
        box(8, 16, 23, 24, PAPER)
    elif name == 'news':
        box(2, 3, 29, 28); box(5, 7, 26, 10, PAPER); box(5, 14, 14, 23, GOLD)
        for y in (14, 21):
            box(18, y, 26, y+2, PAPER)
    elif name == 'parcel':
        box(2, 4, 29, 27, RUST); box(13, 4, 18, 27, GOLD); box(2, 12, 29, 16, GOLD)
    elif name == 'paper':
        box(3, 4, 20, 28); box(6, 8, 19, 24, PAPER); oval(21, 20, 9); oval(21, 20, 4, GOLD)
    elif name == 'mast':
        line([(9, 29), (16, 8), (23, 29)]); box(11, 21, 21, 23); oval(16, 8, 3, RED)
        for a in (-40, 140):
            d.arc((2, -4, 30, 22), a, a+80, BLUE, 4)
    elif name == 'shears':
        for x, u in ((8, 24), (24, 8)):
            oval(x, 24, 6); oval(x, 24, 3, PAPER); line([(x, 20), (u, 2)])
    elif name == 'anvil':
        poly([(0, 7), (31, 7), (30, 15), (21, 16), (20, 22), (26, 27), (8, 27), (12, 20), (11, 16)])
    elif name == 'brick':
        for y in (4, 21):
            box(2, y, 14, y+6, RUST); box(17, y, 29, y+6, RUST)
        box(8, 13, 23, 18, RUST)
    elif name == 'boot':
        poly([(5, 3), (18, 3), (17, 17), (29, 21), (29, 27), (4, 27)], RUST); box(4, 26, 30, 29)
    elif name == 'spool':
        box(7, 7, 24, 25, RED); box(3, 3, 28, 7); box(3, 25, 28, 29); line([(8, 20), (23, 12)], 3, GOLD)
    elif name == 'loom':
        for x in (4, 14, 24):
            box(x, 3, x+4, 29, BLUE); box(2, x, 29, x+3, RUST)
    else:
        raise ValueError(name)
    return im


def narrow(family, horizontal):
    """A wider, shorter sign for row lots; a tall front elevation for the rail column."""
    if family == 8:
        im = Image.new('RGBA', (16, 32))
        d = ImageDraw.Draw(im)
        d.rounded_rectangle((0, 1, 15, 24), 4, INK)
        d.rectangle((3, 5, 12, 12), PAPER)
        d.rectangle((2, 15, 13, 16), RED)
        for x in (4, 11):
            d.ellipse((x-2, 18, x+2, 22), GOLD)
            d.line((x, 24, 1 if x == 4 else 14, 31), INK, 3)
        d.line((2, 28, 13, 28), INK, 2)
    elif family == 7:
        im = Image.new('RGBA', (32, 16))
        d = ImageDraw.Draw(im)
        d.rectangle((14, 0, 17, 15), INK)
        d.rectangle((9, 4, 22, 7), INK)
        for x in (3, 28):
            d.polygon(star(x, 8, 4, 4), BLUE)
    elif horizontal:
        im = glyph('bed').crop((0, 7, 32, 27))
    else:
        im = Image.new('RGBA', (16, 32))
        d = ImageDraw.Draw(im)
        d.ellipse((0, 0, 15, 15), GREEN)
        d.ellipse((5, 5, 10, 10), PAPER)
        d.rectangle((6, 13, 9, 31), INK)
        for y in (21, 28):
            d.rectangle((9, y, 15, y+3), INK)
    return im


def small_coin(size):
    """At plan scale the sign is cut by the pixel: five across, with the bar clear at both ends."""
    disc = Image.new('RGBA', (8*size, 8*size))
    d = ImageDraw.Draw(disc)
    d.ellipse((0, 0, 8*size-1, 8*size-1), INK)
    d.ellipse((9, 9, 8*size-10, 8*size-10), GOLD)
    disc = disc.resize((size, size), Image.Resampling.BOX)
    rows = (4, 4, 15, 20, 14, 5, 30, 4, 4)
    for y, row in enumerate(rows):
        for x in range(5):
            if row >> 4-x & 1:
                disc.putpixel(((size-4)//2+x, (size-len(rows)+1)//2+y), (*bytes.fromhex(INK[1:]), 255))
    return disc


def stamp(image, family, key, turn):
    """Enamel plaque with a category-coloured rim. The original roof remains visible around it."""
    unit = image.width // 3
    plan = unit == 8
    colour = BLUE if family in (7, 8) else GREEN if key < 117 else RUST
    short = (family, key) in ((7, 1), (3, 103), (8, 10))
    single = (family, key) == (7, 0)
    horizontal = short and family != 8 and not turn
    w = unit if single or (short and not horizontal) else image.width
    h = unit if single or horizontal else image.height
    cx, cy = image.width//2, image.height//2
    border = 1 if plan else 2
    draw = ImageDraw.Draw(image)
    draw.rectangle((cx-w//2, cy-h//2, cx+w//2-1, cy+h//2-1), outline=colour, width=border)
    size = (8 if plan else 18) if min(w, h) == unit else (16 if plan else 36)
    pw = (16 if plan else 38) if horizontal else size
    ph = (16 if plan else 38) if short and not horizontal else size
    x, y = cx-pw//2, cy-ph//2
    draw.rounded_rectangle((x, y, x+pw-1, y+ph-1), radius=max(1, size//6), fill=PAPER, outline=colour, width=border)
    if not plan and not short and not single:
        draw.rounded_rectangle((x+2, y+2, x+pw-3, y+ph-3), 4, outline=GOLD)
    art = narrow(family, horizontal) if short else glyph(SIGNS[family, key])
    margin = 4 if size == 36 else border
    icon = art.resize((pw-2*margin, ph-2*margin), Image.Resampling.LANCZOS)
    if plan and not short and SIGNS[family, key] == 'coin':
        icon = small_coin(icon.width)
    image.paste(icon, (x+margin, y+margin), icon)
    return image
