# SPDX-License-Identifier: GPL-3.0-or-later
"""Transparent foregrounds for the book's live cards."""
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageOps


def keyed(image):
    """Use the same coverage threshold as the pack converter, even in loose PNGs."""
    image.putalpha(image.getchannel('A').point(lambda a: 255 if a >= 128 else 0))
    return image


def bars(w, h, portraits):
    path = Path(portraits) / 'jail.png' if portraits else None
    if path and path.is_file():
        with Image.open(path) as shot:
            if shot.size != (240, 240) or 'A' not in shot.getbands():
                raise ValueError('Expected a transparent portrait studio jail.png')
            image = shot.convert('RGBA')
    else:
        # A quick build, or an older set of portrait strips, must not replace
        # the live face with the painted prisoner from the reports button.
        image = Image.new('RGBA', (240, 240))
        d = ImageDraw.Draw(image)
        for x in (27, 81, 159, 213):
            d.rectangle((x-7, 0, x+6, 239), '#1a1c21')
            d.rectangle((x-5, 0, x+2, 239), '#454950')
            d.line((x-4, 0, x-4, 239), '#939aa0', 2)
        for y in (21, 219):
            d.rectangle((0, y-8, 239, y+8), '#27292e')
            d.line((0, y-7, 239, y-7), '#8c9094', 2)
            for x in (27, 81, 159, 213):
                d.ellipse((x-3, y-3, x+3, y+3), '#a1978a')
    return keyed(image.resize((w, h), Image.Resampling.LANCZOS))


def shadow(overlay):
    """A separate density layer: the normal sprite key has no partial opacity."""
    scale = overlay.width / 80
    silhouette = overlay.getchannel('A').point(lambda a: 108 if a >= 128 else 0)
    shade = Image.new('L', overlay.size)
    shade.paste(silhouette, (round(3*scale), round(2*scale)))
    return shade.filter(ImageFilter.GaussianBlur(1.65*scale))


def marker(w, h, colour, above):
    """A nickel clip and folded enamel pointer. Leave the button face clear."""
    # The compact button sprites have their own left offsets, not a scaled
    # 800 origin. Fit the union of their five face rectangles. At this size
    # one antialiased pixel on an arm is enough to overwrite the button.
    compact = w < 50
    left, right = (1, 37) if compact else (4, 47)
    top, bottom = (8, 16) if compact else (11, 17)
    y = top - 2 if above else bottom + 2
    end = h-2 if above else 1
    image = Image.new('RGBA', (w, h))
    d = ImageDraw.Draw(image)
    for x, direction in ((left, 1), (right, -1)):
        for offset, ink in [(0, '#453322'), (1, '#f6d396')]:
            bx = x + direction*offset
            by = y + (offset if above else -offset)
            d.line([(bx, end), (bx, by), (x+direction*12, by)], ink)
    # Paint the pointer inside a separate, bounded patch so resampling
    # cannot bleed over a face, even with both marks on one button.
    width, height = (19, 8) if compact else (23, 10)
    triangle = Image.new('RGBA', (width*4, height*4))
    pen = ImageDraw.Draw(triangle)
    mid, base = width*2, height*4-1
    pen.polygon([(0, base), (mid, 0), (2*mid-1, base)], '#2b2119')
    pen.polygon([(5, base-2), (mid, 3), (2*mid-6, base-2)], '#efcd8c')
    for x, scale in ((9, 1.24), (2*mid-10, .77)):
        tone = tuple(round(c*scale) for c in colour)
        pen.polygon([(mid, 6), (mid, base-4), (x, base-4)], tone)
    pen.line([(mid-10, 16), (mid, 8)], '#fff4cd', 2)
    if above:
        triangle = ImageOps.flip(triangle)
    image.paste(triangle.resize((width, height), Image.Resampling.LANCZOS),
                ((left+right-width+1)//2, top-height+1 if above else bottom))
    return keyed(image)
