# SPDX-License-Identifier: GPL-3.0-or-later
"""Which part of a hat belongs behind the head.

A hat is photographed without a head, so the camera looks under the front of the brim at the lining of the
back. The cards print a costume in two layers, one before the head and one after it, and the original's hats
use both. This finds the pixels of a photograph where the back half of the hat is nearest to the lens, from
the same mesh that tailor.py gives to the renderer. No Blender.
"""
from functools import lru_cache

import numpy as np
from PIL import Image

from . import layout, render, tailor

FINE = 240  # studio.shoot's frame


class Hat(render.Model):
    """The mesh alone. `cord` is render.Model's, without Blender's vectors."""
    def cord(self, colour, points, radius):
        points = np.asarray([tuple(p) for p in points], float)
        def unit(v):
            return v / (np.linalg.norm(v) or 1)
        rows = []
        for i, point in enumerate(points):
            delta = points[min(i+1, len(points)-1)] - points[max(0, i-1)]
            a = unit(np.cross(delta, (0, 1, 0)))
            b = np.cross(unit(delta), a)
            r = radius[i] if isinstance(radius, list) else radius
            rows.append([tuple(point + r*(a*np.cos(t) + b*np.sin(t))) for t in np.arange(8)*np.pi/4])
        self.patch(rows, colour, True)


def model(garment):
    """The hat of a garment, without the coat it comes with."""
    kind, *words = garment.split(' + ')[-1].split()
    hat = Hat()
    if kind == 'patrol':
        tailor.police(hat)
    else:
        tailor.HATS[kind](hat, words)
    return hat


@lru_cache(None)
def halves(garment):
    """Where the front of the hat is seen and where the back is, as two FINE x FINE masks.

    The front half reaches to the middle of the head, where a brim is widest."""
    hat = model(garment)
    quads = np.asarray(hat.vertices, float)[np.asarray(hat.faces)]
    depth = np.full((2, FINE*FINE), np.inf)
    # Lay points closer than a pixel over every face and keep the nearest one of each half.
    longest = np.abs(quads - np.roll(quads, 1, 1))[..., (0, 2)].max((1, 2)) * FINE/80
    for steps in (4, 12, 40, 160):
        some, longest = quads[longest <= steps*.7], np.where(longest <= steps*.7, np.inf, longest)
        quads, longest = quads[np.isfinite(longest)], longest[np.isfinite(longest)]
        t = np.linspace(0, 1, steps+1)
        u, v = (g.ravel()[:, None] for g in np.meshgrid(t, t))
        for face in np.array_split(some, max(1, len(some)*len(u)//2_000_000)):
            a, b, c, d = (face[:, None, k] for k in range(4))
            x, y, z = np.moveaxis((a*(1-u) + b*u)*(1-v) + (d*(1-u) + c*u)*v, 2, 0).reshape(3, -1)
            column, row = np.floor((x+40)*FINE/80).astype(int), np.floor((80-z)*FINE/80).astype(int)
            seen = (column >= 0) & (column < FINE) & (row >= 0) & (row < FINE)
            np.minimum.at(depth, ((y > 0)[seen].astype(int), (row*FINE + column)[seen]), y[seen])
    if len(quads):
        raise ValueError(f'{garment}: a face is wider than the picture')
    front, back = depth.reshape(2, FINE, FINE)
    return np.isfinite(front) & (front <= back), np.isfinite(back) & (back < front)


@lru_cache(None)
def behind(garment, size):
    """The pixels of a size x size print that show the inside of the back of the hat, under its front.

    Where the back rises over the front it may stay before the head: only the crown is in front of it there."""
    front, back = (np.asarray(Image.fromarray(half.astype('uint8')*255).resize((size, size), Image.Resampling.BOX), int)
                   for half in halves(garment))
    return (back > front) & (np.maximum.accumulate(front, 0) > 0)


def split(photo, garment):
    """(behind the head, before the head): an index or RGBA photograph of a garment in two. Zero is clear."""
    pixels = np.asarray(photo)
    under = behind(garment, photo.width)
    if pixels.ndim == 3:
        under = under[..., None]
    zero = np.zeros_like(pixels)
    return tuple(Image.fromarray(a) for a in (np.where(under, pixels, zero), np.where(under, zero, pixels)))
