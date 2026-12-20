# SPDX-License-Identifier: GPL-3.0-or-later
"""A bristle brush and a worn ground for small painted signs."""
from math import atan2, cos, sin
from random import Random

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

from .tailors import HEIGHT, MARGIN, WIDTH, Paper


def noise(rng, size, pitch):
    w, h = size
    patch = rng.standard_normal((h//pitch, w//pitch)).astype('f')
    return np.asarray(Image.fromarray(patch).resize(size, Image.Resampling.BICUBIC))


class Board(Paper):
    def __init__(self, left, right):
        self.rng = np.random.default_rng(115)
        size = WIDTH+2*MARGIN, HEIGHT
        y, x = np.indices(size[::-1], dtype='f')
        x -= size[0]/2
        haze = noise(self.rng, size, 108)
        blue = np.clip(.5+(x+48*haze+16*noise(self.rng, size, 32))/310, 0, 1)
        colour = left + blue[:, :, None]*(np.array(right)-left)
        light = 7*haze + 6*noise(self.rng, size, 40) + 9 - 16*((y-560)/550)**2
        self.image = Image.fromarray((colour+light[:, :, None]).clip(0, 255).astype('uint8'))

    def scumble(self):
        # Drag a loaded flat brush along the local contour. Keep a few long
        # separated bristles, with little ridges of lighter paint on one side.
        pen = ImageDraw.Draw(self.image, 'RGBA')
        ink = Random(64)
        sample = self.image.copy()
        w, h = sample.size
        grey = sample.convert('L').filter(ImageFilter.GaussianBlur(6))
        gy, gx = np.gradient(np.asarray(grey, dtype='f'))
        for radius, count in ((17, 11000), (7, 36000)):
            for _ in range(count):
                x, y = ink.randrange(w), ink.randrange(h)
                r, g, b = sample.getpixel((x, y))
                u, v = gx[y, x], gy[y, x]
                a = atan2(u, -v) if abs(u)+abs(v) > .55 else -.86
                a += ink.uniform(-.25, .25)
                dx, dy = cos(a), sin(a)
                reach = radius*ink.uniform(.55, 2.3)
                value = ink.randint(-17, 17)
                for j in range(8):
                    s = radius*ink.uniform(-.45, .45)
                    t = reach*ink.uniform(.42, 1.14)
                    u, v = x-s*dy, y+s*dx
                    shift = value + ink.randint(-12, 19)
                    pen.line((u-t*dx, v-t*dy, u+t*dx, v+t*dy),
                             (r+shift, g+shift, b+shift, 68 if j else 34),
                             ink.randint(1, radius//3) if j else radius)

    def finish(self, window, *, worn=False, detail=False):
        underpaint = self.image.copy() if detail else None
        self.scumble()
        if detail:
            self.image = Image.blend(self.image, underpaint, .46)
        size = self.image.size
        y, x = np.indices(size[::-1], dtype='f')
        grain = noise(self.rng, size, 2)
        rgb = np.asarray(self.image)
        if worn:
            distance = np.minimum(np.abs(np.abs(x-size[0]/2)-WIDTH/2), np.minimum(y, HEIGHT-y))
            wear = 13+10*noise(self.rng, size, 52)+7*noise(self.rng, size, 8)+6*grain
            edge = np.clip((wear-distance)/20, 0, .81)[:, :, None]
            rgb = (1-edge)*rgb+edge*[214, 162, 99]
        # Break up the edges of the washes as well as the brush marks.
        u = x+1.1*noise(self.rng, size, 13)+.7*grain
        v = y+1.1*noise(self.rng, size, 16)+.7*noise(self.rng, size, 2)
        rgb = rgb[v.clip(0, HEIGHT-1).astype(int), u.clip(0, size[0]-1).astype(int)]
        light = 3*noise(self.rng, size, 1)+4*grain+3*noise(self.rng, size, 7)
        image = Image.fromarray((rgb+light[:, :, None]).clip(0, 255).astype('uint8'))
        x, y, w, h = window or (0, 0, WIDTH, HEIGHT)
        return image.crop((MARGIN+x, y, MARGIN+x+w, y+h))
