# SPDX-License-Identifier: GPL-3.0-or-later
"""Our own figures for the counts, badges and numbered slips. Pillow only, no font file.

All ten stand on one line and reach one height, whatever the width of their cell. They are written with the
nib of the organiser's lettering (window_type.OFFICE): broad uprights and thin cross strokes.
"""
from functools import lru_cache
from math import cos, pi, sin

from PIL import Image, ImageDraw

SS = 8
# Upright, cross stroke and the widest figure, as shares of the height.
BROAD, THIN, WIDE = .165, .095, .62


def _loop(cx, cy, rx, ry):
    # A little squarer than an ellipse, like the bowls of the book type.
    def soft(v):
        return abs(v)**.82 * (1 if v > 0 else -1)
    return [(cx+rx*soft(cos(2*pi*i/48-pi/2)), cy+ry*soft(sin(2*pi*i/48-pi/2))) for i in range(49)]


def _curve(*points):
    """Catmull-Rom through the points."""
    ends = [points[0], *points, points[-1]]
    path = []
    for a, b, c, d in zip(ends, ends[1:], ends[2:], ends[3:]):
        for i in range(12):
            t = i/12
            path.append(tuple(.5*(2*q + (r-p)*t + (2*p-5*q+4*r-s)*t*t + (3*q-p-3*r+s)*t**3) for p, q, r, s in zip(a, b, c, d)))
    return path+[points[-1]]


_SIX = _curve((.90, .10), (.62, 0), (.30, .08), (.07, .36), (0, .66), (.10, .90), (.48, 1), (.88, .92), (1, .70), (.88, .48),
              (.52, .39), (.18, .47), (.02, .64))
# Centre lines on a unit box, y down.
PATHS = {
    '0': [_loop(.5, .5, .5, .5)],
    '1': [[(.08, .24), (.50, 0), (.50, 1)], [(.10, 1), (.90, 1)]],
    '2': [_curve((.02, .27), (.14, .06), (.50, 0), (.86, .07), (.96, .27), (.80, .50), (.42, .74), (.02, 1)), [(.02, 1), (1, 1)]],
    '3': [_curve((.04, .19), (.20, .03), (.52, 0), (.86, .08), (.92, .26), (.74, .42), (.40, .46)),
          _curve((.40, .46), (.80, .51), (1, .72), (.86, .94), (.48, 1), (.14, .95), (0, .79))],
    '4': [[(.76, 1), (.76, 0), (0, .70), (1, .70)]],
    '5': [[(.94, 0), (.14, 0), (.09, .46)], _curve((.09, .46), (.36, .37), (.74, .40), (1, .60), (.95, .86), (.62, 1), (.24, .98), (0, .84))],
    '6': [_SIX],
    '7': [[(0, .10), (0, 0), (1, 0)], _curve((1, 0), (.66, .42), (.46, .72), (.40, 1))],
    '8': [_loop(.5, .225, .42, .225), _loop(.5, .725, .5, .275)],
    '9': [[(1-x, 1-y) for x, y in _SIX]],
}


@lru_cache(512)
def fine(ch, width, height):
    """One figure, SS samples to a pixel. Its ink touches the top and the foot of the image."""
    # The nib may not close the counters of a narrow cell, nor print thinner than a pixel.
    a, b = max(1.35, min(BROAD*height, .29*width))*SS, max(1.0, THIN*height)*SS
    nib = [(a/2*cos(pi*i/12), b/2*sin(pi*i/12)) for i in range(24)]
    w, h = width*SS, height*SS
    big = Image.new('L', (w, h))
    pen = ImageDraw.Draw(big)
    left, room = a/2, w-a
    if ch == '1':
        left, room = left+.06*w, room-.12*w
    for path in PATHS[ch]:
        dense = []
        for (x0, y0), (x1, y1) in zip(path, path[1:]):
            n = max(1, round(max(abs(x1-x0)*room, abs(y1-y0)*h)))
            dense += [(x0+(x1-x0)*i/n, y0+(y1-y0)*i/n) for i in range(n+1)]
        for x, y in dense:
            px, py = left+x*room, b/2+y*(h-b)
            pen.polygon([(px+u, py+v) for u, v in nib], fill=255)
    return big


def bold(image, white):
    """White on a dark ground looks thinner than ink on paper, and half a pixel of it prints grey."""
    return image.point(lambda v: min(255, round(v*(1.7 if white else 1.15))))


def glyph(ch, width, height, white=False):
    return bold(fine(ch, width, height).resize((width, height), Image.Resampling.BOX), white)


def centred(text, width, height, cell, white=False):
    """The figures in the visual middle of a badge or plate of size `cell`, to an eighth of a pixel.

    Up and down they stand by their outline, so that a row of badges keeps one line. Across, the outline alone
    is not enough: a 1 or a 4 carries its weight on one side. The middle is half way between that of the
    outline and that of the ink itself.
    """
    gap = max(1, round(height*.10)) if len(text) > 1 else 0
    each = min((width-gap*(len(text)-1))//len(text), round(height*WIDE))
    row = Image.new('L', ((each*len(text)+gap*(len(text)-1))*SS, height*SS))
    for i, ch in enumerate(text):
        row.paste(fine(ch, each, height), (i*(each+gap)*SS, 0))
    left, top, right, foot = row.getbbox()
    weight = [sum(column) for column in zip(*[iter(row.transpose(Image.Transpose.TRANSPOSE).tobytes())]*row.height)]
    middle = ((left+right)/2 + sum((x+.5)*v for x, v in enumerate(weight))/sum(weight))/2
    page = Image.new('L', (cell[0]*SS, cell[1]*SS))
    page.paste(row, (round(cell[0]*SS/2-middle), round((cell[1]*SS-top-foot)/2)))
    return bold(page.resize(cell, Image.Resampling.BOX), white)


def mask(text, width, height, white=False):
    """A row of figures in a box: one height, one width each, a clear gap between."""
    gap = max(1, round(height*.10)) if len(text) > 1 else 0
    each = min((width-gap*(len(text)-1))//len(text), round(height*WIDE))
    row = Image.new('L', (each*len(text)+gap*(len(text)-1), height))
    for i, ch in enumerate(text):
        row.paste(glyph(ch, each, height, white), (i*(each+gap), 0))
    return row
