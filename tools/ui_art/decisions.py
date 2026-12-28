# SPDX-License-Identifier: GPL-3.0-or-later
"""Ink stamps for book, menu, window trim and modal controls."""
from PIL import Image, ImageDraw


def stamp(side, tick=False, muted=False, colour=None):
    """Cut a single outline per mark, then average coverage before indexing.

    Keep the arms of the X symmetric even on an even-pixel grid. Drawing
    two thick diagonals separately biases the join towards one corner.
    """
    n = side * 8
    mask = Image.new('L', (n, n))
    if tick:
        points = [(0, 50), (14, 36), (37, 59), (85, 5), (100, 18), (38, 89)]
        ImageDraw.Draw(mask).polygon([(round(x*(n-1)/100), round(y*(n-1)/100))
                                      for x, y in points], 255)
    else:
        # Distance from the nearer diagonal and the ends of the arms.
        mask.putdata([255 if abs(abs(x)-abs(y)) <= .29*n and abs(x)+abs(y) <= 1.67*n else 0
                      for y in range(1-n, n, 2) for x in range(1-n, n, 2)])
    mark = Image.new('RGBA', (side, side), colour or ('#857967' if muted else '#157144' if tick else '#bf2419'))
    mark.putalpha(mask.resize(mark.size, Image.Resampling.BOX))
    return mark


def print_on(face, tick=False, muted=False):
    side = min(face.size)
    inset = round(.20*side)
    mark = stamp(side-2*inset, tick, muted)
    face.alpha_composite(mark, ((face.width-mark.width)//2, (face.height-mark.height)//2))
    return face
