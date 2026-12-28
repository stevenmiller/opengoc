# SPDX-License-Identifier: GPL-3.0-or-later
"""Soft ground cover shared by the street and both map cameras."""
from math import pi, sqrt
from random import Random


def field(rng, n):
    """A continuous wash with matching values and slopes across the lot boundaries."""
    grid = [[rng.uniform(-1, 1) for _ in range(n)] for _ in range(n)]

    def sample(x, y):
        x, y = (x % 1)*n, (y % 1)*n
        i, j = int(x), int(y)
        u, v = smooth(x-i), smooth(y-j)
        a, b = grid[j % n], grid[(j+1) % n]
        return ((1-v)*((1-u)*a[i % n] + u*a[(i+1) % n]) +
                v*((1-u)*b[i % n] + u*b[(i+1) % n]))
    return sample


def blade_field(rng, n=96):
    """Seeded clusters of two or three blades, each one cell wide and a few long, on a grid that wraps."""
    grid = [[rng.uniform(-.35, .35) for _ in range(n)] for _ in range(n)]
    for _ in range(n*n//5):
        i, j, value = rng.randrange(n), rng.randrange(n), rng.choice((-1, -.8, .7, .9, 1))
        for k in range(rng.choice((1, 1, 2))):
            for step in range(rng.choice((1, 2, 2))):
                # Upright on the screen is the diagonal of the lot.
                grid[(j+step+k) % n][(i-step+k) % n] = value*rng.uniform(.6, 1)

    def sample(x, y):
        return grid[int(y*n) % n][int(x*n) % n]
    return sample


def smooth(t):
    return t*t*(3-2*t)


def cover(seed, edges='', trees=(), distant=False):
    """Return linear RGB at a point in a 96-unit lot, measured from the lower left."""
    common, local = Random(9721), Random(seed+801)
    clumps, tips = field(common, 16), field(common, 41)
    # Short blades: fine across the slope and a little longer down it. Repeats with the lot.
    blades = blade_field(Random(577))
    warp, damp, worn, tufts = (field(local, n) for n in (4, 3, 7, 19))

    def sample(u, v):
        x, y = u/96, v/96
        # All variants agree at the join. Move from the shared fine texture
        # to the lot's own damp and sun-bleached patches over a narrow strip.
        blend = smooth(min(1, 12*min(x, y, 1-x, 1-y)))
        bend = .055*warp(x, y)
        a = damp(x+bend, y-bend)
        b = worn(x-bend, y+bend)
        nap = clumps(x, y)
        fine = .055*nap + (.025 if distant else .105)*tips(x, y)
        if distant:
            tone = fine + blend*(.125*a + .10*b + .11*tufts(x, y) - .035*nap)
        else:
            # Close up the grain leads. The broad clouds read as damp stains on a small lawn.
            tone = fine + .34*blades(x, y) + blend*(.045*a + .04*b + .07*tufts(x, y) - .035*nap)
        if distant:
            # Mute the patches that would read as high-contrast spots
            # when several square metres share a single map pixel.
            tone *= .8
        # Only real boundaries get a shadow. Never vignette a bare tile.
        distance = min((d for side, d in zip('lrbt', (u, 96-u, v, 96-v)) if side in edges), default=96)
        reach = (21 if distant else 45) + 5*nap
        shade = .38*smooth(max(0, 1-distance/reach))
        if not distant:
            # Fade below the plinth before the texture wraps into overscan.
            shade *= smooth(min(1, distance/6))
        for cx, cy, r in trees:
            d2 = (u-cx)**2 + (v-cy)**2
            shade = max(shade, .42*max(0, 1-d2/(2.25*r)**2)**2)
        # Less yellow and slightly cooler in the shade. The green channel
        # stays quieter than the straw highlights; no black blade shadows.
        warm = (.08 if distant else .13)*blend*b
        # Lift the distant wash a little under the overhead studio's sun.
        light = 1.18 if distant else 1
        if not distant:
            # Dry olive, not a green wash.
            return (.080*(1+1.0*tone+.5*warm)*(1-1.1*shade),
                    .079*(1+1.0*tone)*(1-shade),
                    .019*(1+.6*tone-.5*warm)*(1-.6*shade))
        return (light*.073*(1+1.30*tone+warm)*(1-1.2*shade),
                light*.112*(1+.94*tone)*(1-shade),
                light*.042*(1+.45*tone-warm)*(1-.6*shade))
    return sample


def paint(material, lot, scale, offset=None):
    """Map the same patch to lot coordinates regardless of overscan or camera."""
    import bpy
    distant = offset is not None
    size = 64 if distant else 192
    sample = cover(*lot, distant=distant)
    pixels = []
    for row in range(size):
        for col in range(size):
            pixels.extend((*sample(96*(col+.5)/size, 96*(row+.5)/size), 1))
    image = bpy.data.images.new('Turf', width=size, height=size, float_buffer=True)
    image.colorspace_settings.name = 'Non-Color'
    image.pixels.foreach_set(pixels)
    image.pack()
    mat = material.copy()
    nodes, link = mat.node_tree.nodes, mat.node_tree.links.new
    shader = nodes['Principled BSDF']
    shader.inputs['Specular IOR Level'].default_value = .12
    coords = nodes.new('ShaderNodeTexCoord')
    mapping = nodes.new('ShaderNodeMapping')
    dx, dy = offset or (0, 0)
    mapping.inputs['Location'].default_value = (.5-dx/96, .5-dy/96, 0)
    mapping.inputs['Rotation'].default_value[2] = 0 if distant else pi/4
    step = scale / (96*sqrt(2))
    mapping.inputs['Scale'].default_value = (step, step, 1)
    texture = nodes.new('ShaderNodeTexImage')
    texture.image = image
    link(coords.outputs['Object'], mapping.inputs['Vector'])
    link(mapping.outputs['Vector'], texture.inputs['Vector'])
    link(texture.outputs['Color'], shader.inputs['Base Color'])
    return mat
