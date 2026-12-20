# SPDX-License-Identifier: GPL-3.0-or-later
"""Brush finish for the transparent plate from portraits/painted_trio.py.

Paint at 16 times book size. Keep the changing direction of the light in
broad daubs, then use a much smaller brush to bring back the eyes and silk.
"""
from math import atan2, cos, hypot, sin
from random import Random

from PIL import Image, ImageDraw, ImageFilter

SIZE = (1248, 672)


def ground(rng):
    """A low amber glow on a dark olive wall. Keep the corners in shade."""
    import numpy as np

    w, h = SIZE
    y, x = np.mgrid[0:h, 0:w]
    wash = .70*np.exp(-((x/w-.54)/.45)**2 - ((y/h-.48)/.43)**2)
    wash += .15*np.exp(-((x/w-.3)/.19)**2 - ((y/h-.5)/.24)**2)
    for pitch, strength in ((95, .09), (33, .035), (9, .018)):
        cloud = rng.normal(0, strength, (h//pitch, w//pitch)).astype('f')
        wash += np.asarray(Image.fromarray(cloud).resize(SIZE, Image.Resampling.BICUBIC))
    low, high = np.array([29, 25, 16]), np.array([96, 65, 27])
    return Image.fromarray((low + (high-low)*wash[:, :, None]).clip(0, 255).astype('uint8'))


def scumble(image, rng, size, opacity):
    """Lay short broken strokes along the contours of our own lit mesh."""
    import numpy as np

    guide = image.filter(ImageFilter.GaussianBlur(size*.44))
    dy, dx = np.gradient(np.asarray(guide.convert('L'), dtype='f'))
    paint = ImageDraw.Draw(image, 'RGBA')
    w, h = image.size
    for _ in range(2*w*h//(size*size)):
        x, y = rng.randrange(w), rng.randrange(h)
        u, v = dx[y, x], dy[y, x]
        direction = atan2(u, -v) if hypot(u, v) > 1 else -.82
        angle = direction + rng.uniform(-.57, .57)
        length = size*rng.uniform(.68, 1.72)
        a, b = cos(angle)*length, sin(angle)*length
        value = rng.randrange(-13, 14)
        rgb = tuple(max(0, min(255, c+value)) for c in guide.getpixel((x, y)))
        paint.line((x-a, y-b, x+a, y+b), (*rgb, opacity), width=size)
        # The last bristles drag a thin ridge of paint. Light catches
        # one side, leaving a small groove on the other.
        if rng.random() < .45:
            edge = (x-a+.3*b, y-b-.3*a, x+1.2*a, y+1.2*b)
            paint.line(tuple(v+1 for v in edge), (46, 28, 19, 7))
            paint.line(edge, (255, 242, 195, rng.randrange(6, 21)))


def finish(path):
    import numpy as np

    paper = np.random.default_rng(1933)
    with Image.open(path) as plate:
        if plate.mode != 'RGBA' or plate.size != SIZE or plate.getchannel('A').getextrema() != (0, 255):
            raise ValueError(f'{path}: expected transparent sitters at {SIZE}')
        image = ground(paper)
        image.paste(plate, mask=plate.getchannel('A'))
    image = image.filter(ImageFilter.GaussianBlur(1.1))
    under = image.copy()
    brush = Random(1933)
    scumble(image, brush, 10, 123)
    scumble(image, brush, 5, 86)
    image = Image.blend(image, under, .54)
    scumble(image, brush, 4, 50)
    image = image.filter(ImageFilter.UnsharpMask(radius=15, percent=67, threshold=6))
    # Warm shadows, cream whites and a fine tooth all across the panel.
    grain = paper.normal(0, 2.4, (image.height, image.width, 1))
    rgb = np.asarray(image)*[.99, .97, .95] + [6, 2, 2] + grain
    return Image.fromarray(rgb.clip(0, 255).astype('uint8'))
