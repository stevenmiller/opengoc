# SPDX-License-Identifier: GPL-3.0-or-later
"""Broad-nib masthead, condensed display and leader cuts of the kit sans. Pillow only."""
from PIL import Image, ImageDraw

if __package__:
    from . import sans
else:  # render.py
    import sans

# Dry edge, half ink, dense edge and solid ink. Width, line height, cap
# height, headroom, vertical and horizontal stroke. Both layouts share type:
# leave room for the lower rule at 640 and a second line in a wrapped deck.
EDGES = {231: (175, 170, 157), 232: (122, 119, 109), 233: (66, 64, 59)}
FACES = {'TITLE': (23, 37, 30, 1, 3.9, 2.4),
         'HEADLINE': (21, 42, 36, 5, 5.6, 4.2),
         'LEADER': (10, 26, 16, 5, 2.25, 1.95)}

# Cut a few blackletter sorts on a 10 x 16 grid with four units for tails.
# Each semicolon lifts the pen. Spare letters and figures use the same nib
# swept over the book's own paths. No installed face or external font file.
BLACKLETTER = {
    'N': '0,3 1,1 2,0 3,1 8,15 9,16 10,14;1,15 2,13 2,2;0,16 2,14 4,15;8,14 8,2 9,0 10,1;0,9 2,7',
    'T': '0,4 1,1 3,0 8,1 10,0;6,1 6,12 5,15;3,4 1,7 1,12 3,15 6,16 9,14 10,11;1,9 3,7',
    'P': '0,2 2,0 2,15 1,16;2,2 7,0 10,2 10,7 7,10 2,9;5,5 5,13;0,7 3,6',
    'C': '9,4 6,0 1,4 0,11 4,16 8,15 10,12;4,2 4,13;6,3 6,9',
    'D': '0,2 2,0 7,1 10,5 10,12 6,16 2,15 0,16;2,1 2,15;5,4 5,13;0,8 3,7',
    'H': '0,2 2,0 2,14 0,16;7,2 9,0 9,15 10,16;0,9 9,6;5,7 5,11',
    'G': '9,4 6,0 1,4 0,11 4,16 8,15 10,12 10,8 6,9;4,2 4,13',
    'S': '10,3 6,0 1,3 1,7 9,10 9,14 5,16 0,14;3,10 6,6;5,1 5,6',
    'a': '1,7 5,5 9,7 9,15 10,16;8,9 1,11 1,14 4,16 8,14',
    'c': '9,8 6,5 1,8 1,14 5,16 10,14',
    'd': '1,8 5,6 9,8 9,14 5,16 1,14 1,8;9,8 9,4 4,0',
    'e': '1,12 9,8 6,5 1,8 1,14 5,16 9,14',
    'h': '0,2 2,0 2,15 3,16;2,8 7,5 9,7 9,16 7,19',
    'i': '3,6 5,5 5,15 7,16;5,1 5,2',
    'l': '3,2 5,0 5,15 7,16',
    'm': '0,6 1,5 1,15 2,16;1,7 4,5 5,6 5,16;5,7 8,5 9,6 9,15 10,16',
    'n': '0,6 1,5 1,15 2,16;1,8 7,5 9,6 9,15 10,16',
    'o': '1,8 5,5 9,7 9,14 5,16 1,14 1,8',
    'p': '0,6 1,5 1,20;1,7 6,5 9,7 9,14 5,16 1,14',
    'r': '0,6 2,5 2,15 4,16;2,9 7,5 10,7',
    's': '10,6 6,5 1,7 1,9 9,12 9,14 5,16 0,15;3,13 7,8',
    't': '5,2 5,14 8,16 10,15;0,7 10,6',
    'u': '0,6 1,5 1,14 4,16 9,13;8,5 9,6 9,15 10,16',
    'w': '0,6 1,5 1,14 3,16 5,14 5,6;5,14 7,16 9,13 9,6 8,5',
    'y': '0,6 1,5 1,14 4,16 9,13;8,5 9,6 9,17 5,20 2,19',
}


def paths(ch, title):
    if title and ch in BLACKLETTER:
        for path in BLACKLETTER[ch].split(';'):
            yield [(int(point[0])/10, int(point[1])/16)
                   for point in (xy.split(',') for xy in path.split())]
    elif ch == 'A':
        yield [(0,1),(.5,0),(1,1)]
        yield [(.2,.69),(.8,.69)]
    elif ch == '!':
        yield [(.5, 0), (.5, .6)]
        yield [(.5, .94), (.5, 1)]
    else:
        for path in sans.PATHS[ch]:
            yield [(x, .31 + .69*y if ch.islower() else y) for x, y in path]


# Condensed wood type. Each sort is a silhouette on an 18 by 36 grid;
# successive contours cut the counters out. Flat feet and square terminals
# keep the caps distinct from the rounder strokes of the smaller deck.
DISPLAY = {
    'A': '0,36 5,0 13,0 18,36 12,36 11,29 7,29 6,36;7,24 11,24 9,7',
    'B': '0,0 13,0 17,3 17,14 14,17 18,20 18,32 14,36 0,36;6,5 10,5 11,6 11,14 10,15 6,15;6,20 11,20 12,21 12,30 11,31 6,31',
    'C': '18,13 12,13 12,6 11,5 7,5 6,6 6,30 7,31 11,31 12,30 12,23 18,23 18,31 16,35 13,36 5,36 2,35 0,31 0,5 2,1 5,0 13,0 16,1 18,5',
    'D': '0,0 12,0 16,2 18,6 18,30 16,34 12,36 0,36;6,5 10,5 12,7 12,29 10,31 6,31',
    'E': '0,0 18,0 18,5 6,5 6,15 16,15 16,20 6,20 6,31 18,31 18,36 0,36',
    'F': '0,0 18,0 18,5 6,5 6,15 16,15 16,20 6,20 6,36 0,36',
    'G': '18,12 12,12 12,6 11,5 7,5 6,6 6,30 7,31 11,31 12,30 12,22 9,22 9,17 18,17 18,36 14,36 13,34 10,36 5,36 2,35 0,31 0,5 2,1 5,0 13,0 16,1 18,5',
    'H': '0,0 6,0 6,15 12,15 12,0 18,0 18,36 12,36 12,20 6,20 6,36 0,36',
    'I': '0,0 18,0 18,36 0,36',
    'J': '12,0 18,0 18,31 16,35 13,36 5,36 2,35 0,31 0,23 6,23 6,30 7,31 11,31 12,30',
    'K': '0,0 6,0 6,15 12,0 18,0 11,16 18,36 12,36 7,23 6,26 6,36 0,36',
    'L': '0,0 6,0 6,31 18,31 18,36 0,36',
    'M': '0,36 0,0 6,0 9,21 12,0 18,0 18,36 14,36 14,13 11,36 7,36 4,13 4,36',
    'N': '0,36 0,0 6,0 13,22 13,0 18,0 18,36 12,36 5,14 5,36',
    'O': '0,5 2,1 5,0 13,0 16,1 18,5 18,31 16,35 13,36 5,36 2,35 0,31;6,6 7,5 11,5 12,6 12,30 11,31 7,31 6,30',
    'P': '0,0 13,0 16,1 18,5 18,17 16,21 13,22 6,22 6,36 0,36;6,5 11,5 12,6 12,16 11,17 6,17',
    'Q': '0,5 2,1 5,0 13,0 16,1 18,5 18,29 16,32 18,36 13,36 11,34 5,34 2,33 0,29;6,6 7,5 11,5 12,6 12,25 10,23 8,26 10,29 7,29 6,28',
    'R': '0,0 13,0 16,1 18,5 18,15 16,19 14,20 18,36 12,36 8,21 6,21 6,36 0,36;6,5 11,5 12,6 12,15 11,16 6,16',
    'S': '18,11 12,11 12,6 11,5 7,5 6,6 6,12 16,20 18,24 18,31 16,35 13,36 5,36 2,35 0,31 0,25 6,25 6,30 7,31 11,31 12,30 12,24 2,16 0,12 0,5 2,1 5,0 13,0 16,1 18,5',
    'T': '0,0 18,0 18,5 12,5 12,36 6,36 6,5 0,5',
    'U': '0,0 6,0 6,30 7,31 11,31 12,30 12,0 18,0 18,31 16,35 13,36 5,36 2,35 0,31',
    'V': '0,0 6,0 9,27 12,0 18,0 13,36 5,36',
    'W': '0,0 4,0 6,24 7,0 11,0 12,24 14,0 18,0 15,36 10,36 9,18 8,36 3,36',
    'X': '0,0 6,0 9,11 12,0 18,0 12,17 18,36 12,36 9,24 6,36 0,36 6,17',
    'Y': '0,0 6,0 9,15 12,0 18,0 12,21 12,36 6,36 6,21',
    'Z': '0,0 18,0 18,5 6,31 18,31 18,36 0,36 0,31 12,5 0,5',
    '!': '0,0 18,0 15,26 3,26;0,30 18,30 18,36 0,36',
}


def dollar(role):
    """The S of the face, a little shorter, and one whole-pixel bar over it that stands clear at both ends."""
    width, height, cap, top, thick, thin = FACES[role]
    gap, inset, bar = {'TITLE': (3, 1, 2), 'HEADLINE': (2, 2, 3), 'LEADER': (1, 1, 1)}[role]
    image = letter('S', role, None, (cap-2*inset, top+inset), True)
    left = (width-gap-bar)//2
    ImageDraw.Draw(image).rectangle((left, top-1, left+bar-1, top+cap), 255)
    return image


def letter(ch, role, fallback, fit=None, plain=False):
    if ch == '$':
        return dollar(role)
    width, height, cap, top, thick, thin = FACES[role]
    cap, top = fit or (cap, top)
    title = role == 'TITLE'
    if ch in 'Il!i':
        width = round(width * .45)
    elif ch in 'MWmw':
        width = round(width * 1.28)
    elif ch in 'fjrt':
        width = round(width * .68)
    elif ch.isupper() and title and not plain:
        width += 6
    elif ch in '.,:;\'"`':
        width = round(width * .48)
    elif role == 'LEADER' and (ch.islower() or ch in 'FLT'):
        width -= 1
    gap = 1 if role == 'LEADER' else 3 if title else 2
    if ch not in sans.PATHS and ch != '!':
        w, h, pixels = fallback
        mask = Image.frombytes('L', (w, h), pixels).crop((0, 1, w-1, h))
        image = Image.new('L', (width, height))
        image.paste(mask.resize((width-gap, cap), Image.Resampling.BILINEAR), (0, top))
        return image
    scale = 6
    image = Image.new('L', (scale*width, scale*height))
    pen = ImageDraw.Draw(image)
    if role == 'HEADLINE' and ch in DISPLAY:
        for i, contour in enumerate(DISPLAY[ch].split(';')):
            points = (xy.split(',') for xy in contour.split())
            pen.polygon([(round(int(x)*((width-gap)*scale-1)/18),
                          top*scale + round(int(y)*(cap*scale-1)/36)) for x, y in points],
                        255 if not i or ch == '!' else 0)
        return image.resize((width, height), Image.Resampling.BOX)
    a, b = thick / 2, thin / 2
    nib = [(-a, .74), (1, -b), (a, -.74), (-1, b)] if title else [
        (-a, -.55*b), (-.55*a, -b), (.55*a, -b), (a, -.55*b),
        (a, .55*b), (.55*a, b), (-.55*a, b), (-a, .55*b)]
    for path in sans.PATHS[ch] if plain else paths(ch, title):
        previous = None
        for u, v in path:
            x = a + u*(width-gap-thick)
            # Draw.polygon includes both endpoints of the last scanline.
            y = top + b + v*(cap-thin-1/scale)
            stamp = [(round((x+dx)*scale), round((y+dy)*scale)) for dx, dy in nib]
            if previous:
                for i in range(len(nib)):
                    pen.polygon([previous[i-1], previous[i], stamp[i], stamp[i-1]], 255)
            pen.polygon(stamp, 255)
            previous = stamp
    return image.resize((width, height), Image.Resampling.BOX)


def bank(role, framed_bank):
    from make_placeholder_pack import glyph_bank
    _, fallback = glyph_bank(255)
    records = []
    ramp = [0, *EDGES, 255]
    lut = [ramp[round(4*i/255)] for i in range(256)]
    for code, glyph in enumerate(fallback):
        mask = letter(chr(code), role, glyph)
        records.append(((*mask.size, 0, 0, *mask.size), mask.point(lut).tobytes()))
    return framed_bank(records)
