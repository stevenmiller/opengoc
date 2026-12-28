# SPDX-License-Identifier: GPL-3.0-or-later
"""Draw the optional cursor and map kit. Run after tools/blender/loading/render.py, with the same OUT."""
import argparse
import math
from pathlib import Path
import sys

from PIL import Image, ImageColor, ImageDraw

# Share specifications with the packer when invoked beside render.py.
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from ui_art.cursor_convert import DOTS, POINTERS, WIDTHS
from loading import scenes

IVORY, SKY, GOLD = '#fff7d7', '#47cdff', '#c3964b'
BRONZE, INK, HONEY = '#86552b', '#1c1d23', '#ffd68e'
RED = '#d82a2d'  # the Fan palette remaps the red face for slots 4–7
WHITE = '#ffffff'
BAND = ('#fff0cc', '#ecd8ac', '#d8c092', '#c0a474', '#a08454')  # the pointers' rings, warmer than their arrows
NICKEL = ('#fffaea', '#ece1c6', '#d5c5a0', '#c3b189', '#a8946d')
TONES = 14  # flat colours kept from each lit object


# The glass of each bead: the four gangs, the law, everyone else, and the ring round a chosen man.
BEADS = ('#e02424', '#22b03c', '#2c4be0', '#f08a1c', '#5cc4f2', '#ececec', None)
# Passers-by, two by two, in coats of brown, tan, rust and mustard.
COATS = ('#7a4a30', '#c08a58', '#b4561e', '#c4a02c')


def dot(i, size):
    """A glass bead lit from the upper left, in a dark setting. The last of the large ones is only a white ring."""
    im = Image.new('RGBA', size)
    middle, r = (size[0]-1)/2, size[0]/2
    colour = BEADS[i] if i < 7 else COATS[(i-7) % 4]
    for y in range(size[1]):
        for x in range(size[0]):
            dx, dy = (x-middle)/r, (y-middle)/r
            d = math.hypot(dx, dy)
            if d >= .93:
                continue
            if colour is None or i < 7 and d > .7:
                im.putpixel((x, y), ImageColor.getrgb(INK if colour or d <= .7 else WHITE))
                continue
            light = 1.02 - .34*(dx + dy) - .25*d*d
            im.putpixel((x, y), tuple(min(255, round(v*light + max(0, light-1)*110)) for v in ImageColor.getrgb(colour)))
    return im


def watch(im, phase):
    """Twelve poses of a brass fob: white face, slim rim. The long hand goes once round from eleven; the short one stands at one."""
    d = ImageDraw.Draw(im)
    d.ellipse((14, 0, 24, 10), outline=INK, width=3)
    d.ellipse((15, 1, 23, 9), outline=GOLD)
    d.rectangle((16, 5, 22, 9), BRONZE, INK)
    for x in (17, 19, 21):
        d.line((x, 6, x, 8), HONEY)
    for r, colour in enumerate((INK, '#6a4a22', '#b08a44', '#7a5a2c', '#c9c4b4', WHITE, WHITE)):
        box = (r, 8+r, 38-r, 46-r)
        d.ellipse(box, colour)
        if r in (1, 2):
            d.arc(box, 180, 305, HONEY if r == 2 else GOLD)

    def point(step, length):
        a = step * math.pi / 6
        return round(19 + length*math.sin(a)), round(27 - length*math.cos(a))

    for i in range(12):
        d.line([point(i, 12), point(i, 13)], '#5c564a' if i%3 == 0 else '#a8a294')
    d.line([point(1+phase/12, 7), (19, 27)], INK, width=2)
    d.line([point(phase-1, -2), point(phase-1, 11)], INK, width=2)
    d.rectangle((18, 26, 20, 28), INK)


def arrow(d, x=0, y=0, fold=GOLD):
    points = [(0, 0), (0, 15), (4, 12), (8, 19), (12, 17), (8, 10), (13, 10)]
    d.polygon([(x+a, y+b) for a, b in points], IVORY, INK)
    d.polygon([(x+2, y+4), (x+10, y+9), (x+6, y+9), (x+10, y+17)], fold)
    d.line((x+1, y+2, x+1, y+12), WHITE)


def metal(x, y, w, h):
    """Pale brass under the street lamp: bright at the upper left, dull at the lower right."""
    t = (x+y) / (w+h-2)
    return BAND[min(len(BAND)-1, int(t*len(BAND)))]


def ring(im, box):
    """An open band, one bright pixel between two of ink. The street shows through the middle."""
    d = ImageDraw.Draw(im)
    x0, y0, x1, y1 = box
    d.ellipse(box, outline=INK, width=3)
    band = Image.new('1', im.size)
    ImageDraw.Draw(band).ellipse((x0+1, y0+1, x1-1, y1-1), outline=1)
    for y in range(y0, y1+1):
        for x in range(x0, x1+1):
            if band.getpixel((x, y)):
                im.putpixel((x, y), rgb(metal(x-x0, y-y0, x1-x0+1, y1-y0+1)))


def rgb(colour):
    return (*bytes.fromhex(colour[1:]), 255)


def tick(im):
    """The small arrow of the order pointers: an open corner and a short stem, its tip on the mouse pixel."""
    d = ImageDraw.Draw(im)
    d.line((2, 2, 7, 7), INK, 3)
    d.rectangle((0, 0, 8, 2), INK)
    d.rectangle((0, 0, 2, 8), INK)
    d.line((2, 2, 6, 6), NICKEL[0])
    for n in range(1, 8):
        shade = rgb(IVORY if n < 4 else NICKEL[1] if n < 6 else NICKEL[2])
        im.putpixel((n, 1), shade)
        im.putpixel((1, n), shade)


def model(folder, i, size, room=None):
    """Cut a lit object to the pixel grid: a hard edge, a few flat tones and a line of ink round it.

    `room` keeps the object inside a smaller square at the upper left.
    """
    path = Path(folder) / f'order-{i}.png'
    if not path.is_file():
        raise FileNotFoundError(f'{path}: render tools/blender/loading/render.py into this folder first')
    with Image.open(path) as raw:
        if raw.mode != 'RGBA' or raw.width % size[0] or raw.width * size[1] != raw.height * size[0]:
            raise ValueError(f'{path}: expected a clear picture in whole multiples of {size}')
        # Premultiplied, so the clear part of an edge pixel does not darken it.
        small = Image.new('RGBa', size)
        small.paste(raw.convert('RGBa').resize(room or size, Image.Resampling.BOX))
        small = small.convert('RGBA')
    cut = small.getchannel('A').point(lambda a: 255 if a >= 116 else 0)
    if not cut.getbbox():
        raise ValueError(f'{path}: nothing in the picture')
    face = Image.new('RGB', size, INK)
    face.paste(small.convert('RGB'), mask=cut)
    face = face.quantize(TONES, Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE).convert('RGB')
    line = Image.new('L', size)
    for dx, dy in ((0, -1), (-1, 0), (1, 0), (0, 1)):
        line.paste(255, (dx, dy), cut)
    out = Image.new('RGBA', size)
    out.paste(INK, mask=line)
    out.paste(face, mask=cut)
    return out


def order(im, i, folder):
    ring(im, (4, 4, 23, 23))
    im.alpha_composite(model(folder, i, im.size, (24, 24)))
    tick(im)


def struck(im, shape):
    """Metal cut to the pixel grid: ink round it, light on its upper left, shade on its lower right."""
    shape = set(shape)
    for x, y in shape:
        for dx, dy in ((0, -1), (-1, 0), (1, 0), (0, 1)):
            im.putpixel((x+dx, y+dy), rgb(INK))
    for x, y in shape:
        lit, shaded = ((x-1, y) not in shape or (x, y-1) not in shape,
                       (x+1, y) not in shape or (x, y+1) not in shape)
        im.putpixel((x, y), rgb(NICKEL[0] if lit and not shaded else NICKEL[3] if shaded and not lit else NICKEL[1]))


def cells(size, draw):
    mask = Image.new('1', size)
    draw(ImageDraw.Draw(mask))
    return [(x, y) for y in range(size[1]) for x in range(size[0]) if mask.getpixel((x, y))]


def turn(im):
    """Flip the street view: a thin arch, open at the bottom, with a small open arrowhead at either end.

    The heads are square corners like the order pointers' small arrow. They point down and inwards.
    """
    def draw(d):
        d.arc((4, 4, 16, 14), 180, 360, 1)
        for foot, way in ((4, 1), (16, -1)):
            d.line((foot, 9, foot, 12), 1)
            tip = foot + 2*way
            d.line((foot, 12, tip, 14), 1)
            d.line((tip, 12, tip, 14), 1)
            d.line((foot, 14, tip, 14), 1)
    ink = ImageDraw.Draw(im)
    for foot, way in ((4, 1), (16, -1)):  # square corners to the heads' outline
        ink.line((foot-way, 15, foot+3*way, 15), INK)
        ink.line((foot+way, 11, foot+3*way, 11), INK)
    struck(im, cells(im.size, draw))


def query(im):
    """Help: a small upright question mark beside the arrow's stem, everything centred on one column."""
    def draw(d):
        x, y = 11, 3  # the column of the stem and dot, and the top of the curve
        d.line((x-1, y, x+1, y), 1)
        d.line((x-2, y+1, x-2, y+2), 1)
        d.line((x+2, y+1, x+2, y+3), 1)
        d.point((x+1, y+4), 1)
        d.line((x, y+5, x, y+6), 1)
        d.point((x, y+8), 1)
    struck(im, cells(im.size, draw))


def pointer(i, size, folder):
    im = Image.new('RGBA', size)
    d = ImageDraw.Draw(im)
    if i >= 25:
        watch(im, i-25)
    elif i == 23:
        # Keep the open ring round and the arrow on the hotspot, but let the
        # trail itself extend to either side of the ring (0x6A0820).
        ring(im, (8, 4, 27, 23))
        tracks = model(folder, i, (26, 26))
        im.alpha_composite(tracks.resize(size, Image.Resampling.NEAREST))
        tip = Image.new('RGBA', (10, 10))
        tick(tip)
        im.alpha_composite(tip, (4, 0))
    elif i >= 21:
        order(im, i, folder)
    elif i == 20:
        query(im)
        tick(im)
        mark = im.crop(im.getbbox()).resize((12, 12), Image.Resampling.NEAREST)
        im = Image.new('RGBA', size)
        im.paste(mark)
    elif i == 19:
        turn(im)
    elif i in (14, 15):
        d.line((3, 3, 11, 11), INK, width=5)
        d.line((3, 3, 11, 11), IVORY)
        d.polygon([(0, 0), (7, 0), (0, 7)], GOLD, INK)
        d.polygon([(14, 14), (7, 14), (14, 7)], IVORY, INK)
        if i == 15:
            im = im.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
        diagonal = im.resize((13, 13), Image.Resampling.NEAREST)
        im = Image.new('RGBA', size)
        im.paste(diagonal, (1, 1))
    elif 11 <= i <= 13:
        axis = Image.new('RGBA', (21, 9))
        a = ImageDraw.Draw(axis)
        a.polygon([(0, 4), (5, 0), (5, 3), (15, 3), (15, 0), (20, 4), (15, 8),
                   (15, 5), (5, 5), (5, 8)], IVORY, INK)
        a.line((2, 4, 5, 4), GOLD)
        vertical = axis.transpose(Image.Transpose.ROTATE_270)
        if i == 11:
            im.alpha_composite(axis, (0, 6))
            im.alpha_composite(vertical, (6, 0))
            d.rectangle((8, 8, 12, 12), GOLD, INK)
            d.point((10, 10), WHITE)
        else:
            im = axis if i == 12 else vertical
    elif i == 10:
        for x, y in [(1, 0), (0, 1), (-1, 0), (0, -1)]:
            d.line((8+x*3, 8+y*3, 8+x*8, 8+y*8), INK, width=3)
            d.line((8+x*3, 8+y*3, 8+x*7, 8+y*7), IVORY)
        d.ellipse((4, 4, 12, 12), outline=INK, width=3)
        d.ellipse((5, 5, 11, 11), outline=GOLD)
        d.point((8, 8), WHITE)
    elif i == 9:
        ring(im, (0, 0, 20, 20))
        arrow(d, 3, fold=NICKEL[2])
        d.line((4, 16, 16, 4), INK, 3)
        for n in range(13):
            im.putpixel((4+n, 16-n), rgb(IVORY if n > 6 else NICKEL[1]))
    else:
        # Cut the ordinary arrow on its own grid: the barred arrow above
        # has a broader fold to keep it legible through the slash.
        d.polygon([(0, 0), (0, 14), (3, 11), (6, 18), (9, 17), (6, 10), (10, 10)], IVORY, INK)
        d.line((1, 3, 1, 11), WHITE)
        d.line((3, 7, 7, 16), GOLD)
    return im


def render(folder):
    folder.mkdir(parents=True, exist_ok=True)
    for i, spec in POINTERS.items():
        pointer(i, spec[:2], folder).save(folder / f'pointer-{i}.png')
    for i, size in enumerate(DOTS):
        dot(i, size).save(folder / f'dot-{i}.png')
    for name, picture in scenes(folder):
        for width in WIDTHS:
            picture.resize((width, width * 3 // 4), Image.Resampling.LANCZOS).save(folder / f'{name}{width}.png')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('out', type=Path)
    render(parser.parse_args().out)
