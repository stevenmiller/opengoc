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


# The blast alone also reaches past both ends of the ramp: the street's chalk white for the flash, and a burnt
# brown darker than the soot, which damage_convert.py matches among the trained street inks.
FLASH, CINDER = 250, 249
# The ball grows about the middle of its frame, well clear of the ground, and never leaves it.
BLAST = 62, 62
# Per picture: half width, half height, warmth, how far the dark tongues reach in, and how much has burnt away.
STAGES = ((13, 13, 1.24, 0, 0), (18, 18, 1.25, .04, 0), (20, 21, 1.22, .08, 0), (21, 23, 1.18, .14, 0),
          (22, 25, 1.14, .20, 0), (22, 26, 1.08, .27, 0), (22, 26, 1.02, .34, 0), (22, 27, .96, .41, 0),
          (23, 28, .90, .48, 0), (23, 28, .84, .54, 0), (24, 29, .77, .60, .02), (24, 29, .69, .66, .05),
          (24, 29, .60, .71, .10), (24, 29, .49, .75, .18), (23, 28, .36, .78, .34), (22, 27, .22, .80, .50))


def burst(stage, turn, ramp=None):
    """One picture of the blast: an irregular white heart in rolling fire, with soot folding in from the rim."""
    across, up, warmth, reach, gone = stage
    image = Image.new('L', BLAST)
    lobes, folds, crumbs = noise(431), noise(437), noise(443)
    cx, cy = BLAST[0]/2, BLAST[1]/2
    for y in range(BLAST[1]):
        for x in range(BLAST[0]):
            dx, dy = (x+.5-cx)/across, (y+.5-cy)/up
            d = hypot(dx, dy)
            # The fire rolls upwards a little from picture to picture. The rim has big lobes and small ones.
            roll = y + .7*turn
            a = lobes(x/8.5, roll/8.5)
            b = crumbs(x/3.1, roll/3.1)
            if d + .52*(a-.5) + .20*(b-.5) > .93:
                continue
            # What is left at the end hangs together in clots.
            if gone and .7*crumbs(x/5.5+9, y/5.5) + .3*b < .19 + .62*gone*(.75+.35*d):
                continue
            heat = warmth - .50*d**3 + .50*(a-.5) + .62*(b-.5)
            # Dark tongues lick in from the rim and are soft at their edges.
            tongue = min(1, max(0, (.75*folds(x/10+5, roll/10) + .25*b - .52)*4))
            heat -= tongue*reach*min(1.25, 1.35*d)
            grain = GRAIN[y % 4][x % 4]/16-.47
            if ramp:
                # Spread the upper stop over the entire flash instead of
                # holding the same yellow for two full heat intervals.
                level = floor((heat + .12) * (len(ramp)-1)/1.44 + .5 + grain*1.6)
                image.putpixel((x, y), ramp[max(0, min(len(ramp)-1, level))])
                continue
            level = floor(heat*5 + grain*.42)
            image.putpixel((x, y), FLASH if level > 5 else CINDER if level < 0 else SOOT + min(4, level))
    return image


def blast(ramp=None):
    """Sixteen pictures: a white flash, a swelling ball that darkens from the rim, then soot that outlasts it."""
    for k, stage in enumerate(STAGES):
        yield burst(stage, k, ramp)
