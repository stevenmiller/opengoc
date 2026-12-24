# SPDX-License-Identifier: GPL-3.0-or-later
"""Fire for the street: the bomb blast and the flames on burning people.

Everything is computed here from noise and simple shapes, in five inks that run from soot to white heat. The
blast bank (buildings/damage_convert.py) and the burning people (people/convert.py) share them.
"""
from math import floor, hypot
from random import Random

from PIL import Image

SOOT = 251      # the first of five slots at the unused end of the street palette
HEAT = [(75, 53, 45), (149, 48, 24), (237, 83, 22), (255, 163, 37), (255, 232, 129)]


GRAIN = ((0, 8, 2, 10), (12, 4, 14, 6), (3, 11, 1, 9), (15, 7, 13, 5))


def ink(heat, x, y, low=0):
    """The ink for a heat of 0 to 1, neighbouring inks mingling where they meet."""
    return SOOT + max(low, min(4, int(heat*5 + (GRAIN[y % 4][x % 4]/16-.47)*.55)))


def noise(seed):
    """Smooth value noise over the plane, 0 to 1, in two octaves."""
    rng = Random(seed)
    table = [rng.random() for _ in range(1024)]

    def layer(x, y):
        i, j = floor(x), floor(y)
        u, v = x-i, y-j
        u, v = u*u*(3-2*u), v*v*(3-2*v)

        def at(a, b):
            return table[(a*57 + b*131) % 1024]
        top = at(i, j) + (at(i+1, j)-at(i, j))*u
        low = at(i, j+1) + (at(i+1, j+1)-at(i, j+1))*u
        return top + (low-top)*v
    return lambda x, y: .65*layer(x, y) + .35*layer(2.3*x+17, 2.3*y+5)


def ball(size, radius, warmth, age, seed):
    """One picture of a rolling ball of fire that stands on the ground. `age` tears holes in it, 0 to 1."""
    image = Image.new('L', size)
    n, m = noise(seed), noise(seed+1)
    cx, cy = size[0]/2, max(size[1]-1-radius, size[1]*.52)
    for y in range(size[1]):
        for x in range(size[0]):
            dx, dy = (x+.5-cx)/radius, (y+.5-cy)/radius
            d = hypot(dx, dy)
            # The noise drifts upwards, so the lobes seem to roll.
            lobes = n(x/6.5, (y+radius*3)/6.5)
            if d + .55*(lobes-.5) > 1 or age and m(x/4.2, y/4.2) < .52*age:
                continue
            if age > .7 and (x+y) % 2:
                continue
            heat = warmth*(1.05-.45*d*d) + .5*(lobes-.5)
            image.putpixel((x, y), ink(heat, x, y))
    return image


BLAST = 48, 56


def blast():
    """Sixteen pictures: a white flash, a swelling ball, then smoke that thins out."""
    grown = (12, 16, 19, 21, 22, 23, 23, 23.5, 23.5, 23.5, 23.5, 23.5, 23, 22, 21, 19)
    for k, radius in enumerate(grown):
        yield ball(BLAST, radius, max(.14, 1.1-.055*k), max(0, k-10)/5, 412+k//2)
