# SPDX-License-Identifier: GPL-3.0-or-later
"""Straight-down pictures for the rooftop view (20 px roofs) and the city plan (32 px blocks).

Same paints, weathering and building parts as the street modules, but seen from above with a fixed
sun from the upper left. Every piece is built on the 96-unit footprint of one map tile (a plan
block is one 96-unit picture of a whole block). Only the PNGs feed the pack, see overhead_convert.py.

Pieces are listed by the numbers the renderer asks for, not by meaning: the road and pavement
pieces are quarter masks, the building roofs are looks chosen per roof number. Nothing here is
traced from, or sampled from, the original pictures.
"""
import argparse
from math import radians, sqrt
from pathlib import Path
from random import Random
import sys

import bpy

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from buildings import overhead_layout as layout, render as street, roofs, surfaces, weather
from vehicles import render as studio

K = 38                      # pixels per Blender unit, as in the street modules
XY = sqrt(2) / K            # one model unit along a wall, in Blender units
SAMPLES, ROOF_SIZE, PLAN_SIZE = layout.SAMPLES, layout.ROOF_SIZE, layout.PLAN_SIZE
ROOFS, BORDERS, PLAN, LOWBORDERS = layout.ROOFS, layout.BORDERS, layout.PLAN, layout.LOWBORDERS
G = -19                     # top of the road surface in model units
# Overall brightness. The rooftop and plan views show the whole map at once at 20 and 32 pixels, so they
# are exposed brighter than the street modules (which keep the studio exposure) and the road paint is lifted.
# The final rooftop levels are applied in overhead_convert.read after shrinking, so cached renders get them too.
EXPOSURE = 0.19             # absolute exposure in stops, independent of the street studio
ROAD_LIGHT = 1.85           # road paint brightness relative to the street module paint
# Compensate for the warm key on the large roof planes, not on the streets.
# Tile is grey here, clay is the occasional russet accent. Lead keeps a blue cast.
ROOF_PAINT = {
    'slate': (0.29, 0.31, 0.32), 'zinc': (0.39, 0.42, 0.44),
    'tile': (0.32, 0.34, 0.35), 'lead': (0.22, 0.26, 0.30),
    'clay': (0.43, 0.25, 0.19), 'concrete': (0.49, 0.49, 0.46),
}
PAINT_LIGHT = {'grass': 0.60, 'moss': 0.60, 'leaf': 0.60}
WATER_LIGHT = 1.80           # canal and basin water
PLAN_PAVING = 0.6           # the paving of a plan block is dimmer than a rooftop pavement: blocks are mostly roofs and gaps


# The distant plan needs stronger separation between shaded and sunlit blocks,
# not the same exposure lift on every piece (especially the glazed works).
def exposure(name):
    if name.startswith(('plan-', 'court-')):
        n = int(name.split('-')[1])
        if n in (1, 2, 3):
            return EXPOSURE - 0.85
        if n in (8, 10, 11, 12, 13, 14):
            return EXPOSURE - 0.64
        if n in (15, 16, 17, 18):
            return EXPOSURE + 0.05
    elif name.startswith('roof-'):
        n = int(name.rsplit('-', 1)[1])
        if n in layout.WATER:
            return EXPOSURE - 0.66
        if n in layout.REPEATS or ROOFS <= n < layout.GRASS_START:
            # Keep both sunlit tin and darker tar on a run of identical lots.
            return EXPOSURE + (-0.64, 0.23, -0.36, 0.06)[n % 4]
    return EXPOSURE


class Top(street.Module):
    """A module seen from above: u to the right, v up the picture, z towards the sun."""
    def __init__(self, dx=0, dy=0):
        super().__init__()
        self.dx, self.dy = dx, dy
        self.turns = 0

    def box(self, ink, u, v, z, w, d, h, slope=0):
        if u > 110 or v > 110 or u + w < -14 or v + d < -14:
            return
        i = len(self.vertices)
        for top in (0, h):
            for a, b in ((0, 0), (1, 0), (1, 1), (0, 1)):
                x, y = u + a * w - 48, v + b * d - 48
                for _ in range(self.turns):
                    x, y = -y, x
                self.vertices.append(((x + self.dx) * XY, (y + self.dy) * XY,
                                      (self.lift + z + top + b * slope) / street.RISE))
        for quad in ((3, 2, 1, 0), (4, 5, 6, 7), (0, 1, 5, 4),
                     (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)):
            self.faces.append(tuple(i + j for j in quad))
            self.inks.append(ink)


# ---------------------------------------------------------------- helpers

def rect(m, ink, x0, y0, x1, y1, z, h):
    """A box from a rectangle of the 20 px grid (y runs down), on a 96-unit tile."""
    m.box(ink, x0 * 4.8, 96 - y1 * 4.8, z, (x1 - x0) * 4.8, (y1 - y0) * 4.8, h)


def strips(m, ink, z, h, span, step=1.5):
    """Fill a region given as span(v) -> (u0, u1) or None, one thin row at a time."""
    v = -2.0
    while v < 98:
        s = span(v + step / 2)
        if s and s[1] > s[0]:
            m.box(ink, s[0], v, z, s[1] - s[0], step + 0.05, h)
        v += step


def underlay(m, ink='asphalt'):
    m.box(ink, -16, -16, -24, 128, 128, 5)


def flecks(m, ink_a, ink_b, z, rng, count=260, size=1.4):
    for _ in range(count):
        m.box(rng.choice((ink_a, ink_b)), rng.uniform(-4, 98), rng.uniform(-4, 98), z,
              rng.uniform(0.5, size), 0.8, 0.05)


def asphalt(m, seed=3):
    underlay(m)
    flecks(m, 'grit', 'tar', G, Random(seed), 95)


def slabs(m, u0, v0, u1, v1, tone=''):
    """Paving flags; `tone` 'plan_' picks the dimmer paints of the plan blocks."""
    m.box(tone + 'joint', u0, v0, G, u1 - u0, v1 - v0, 2.55)
    step = 12 if tone else 24
    for x in range(int(u0), int(u1), step):
        for y in range(int(v0), int(v1), step):
            pale = (x // step + 2 * (y // step)) % 4 == 0
            m.box(tone + ('chalk' if pale else 'paver'), x, y, G, step - 0.7, step - 0.7, 3)


def kerb(m, axis, at, lo, hi, out, lift=0.0):
    """A kerb along u = at (axis 'u') or v = at ('v'), `out` = +1 or -1 towards the road."""
    def put(ink, a, b, h):
        a, b = (at + out * a, at + out * b) if out > 0 else (at + out * b, at + out * a)
        if axis == 'u':
            m.box(ink, a, lo, G, b - a, hi - lo, h)
        else:
            m.box(ink, lo, a, G, hi - lo, b - a, h)
    put('tar', 0, 7, 0.4 + lift)
    put('granite', -5.9, 0, 3.3 + lift)
    put('chalk', -1.5, 0, 3.55 + lift)


QUAD = {'tl': (0, 48, 48, 96), 'tr': (48, 48, 96, 96), 'bl': (0, 0, 48, 48), 'br': (48, 0, 96, 48)}


def pavement(m, quads, seed):
    """Quarter masks of the tile: slabs where a quarter is paved, a kerb where it meets the road."""
    asphalt(m, seed)
    for q in quads:
        u0, v0, u1, v1 = QUAD[q]
        slabs(m, u0, v0, u1, v1)
        right, up = (q[1] == 'r'), (q[0] == 't')
        beside = ('t' if up else 'b') + ('l' if right else 'r')    # the quarter across the middle line in u
        above = ('b' if up else 't') + ('r' if right else 'l')     # the quarter across the middle line in v
        if beside not in quads:
            kerb(m, 'u', 48, v0, v1, -1 if right else 1)
        if above not in quads:
            kerb(m, 'v', 48, u0, u1, -1 if up else 1, 0.05)     # crosses the other kerb: no coplanar tops


def rails(m, axes, seed=9):
    asphalt(m, seed)
    for axis in axes:
        for x in (31, 65):
            for ink, offset, width, h in (('tar', -7, 14, 0.3), ('iron', -4, 8, 0.6), ('zinc', -1.5, 3, 1.0)):
                dims = (x + offset, -16, width, 128) if axis else (-16, x + offset, 128, width)
                m.box(ink, dims[0], dims[1], G, dims[2], dims[3], h)


def elevated(m, seed=5):
    # An iron viaduct deck with sleepers and two bright rails. No ground: the sides stay clear so that
    # the street under the line shows through.
    m.box('lead', 24, -16, G, 48, 128, 3)
    m.box('tar', 28, -16, G + 3, 40, 128, 0.6)
    rng = Random(seed)
    for v in range(-4, 100, 9):
        m.box('oak' if rng.random() < 0.8 else 'ochre', 26, v, G + 3.6, 44, 4.2, 1.2)
    for x in (33, 59):
        m.box('iron', x - 1, -16, G + 3.6, 7, 128, 0.8)
        m.box('zinc', x + 0.5, -16, G + 4.4, 3, 128, 1.2)
    for x in (22, 70):
        m.box('slate', x, -16, G, 4, 128, 5)
        m.box('sand', x + (0 if x == 22 else 3), -16, G + 5, 1, 128, 1.2)


def lawn(m, seed, edges=''):
    m.lawn = (seed + 100*m.variant, edges, [])
    m.box('turf', -16, -16, -24, 128, 128, 8)


def wall(m, x0, y0, x1, y1, lift=0.0):
    """A low brick wall with a stone coping, a rectangle of the 20 px grid."""
    rect(m, 'buff', x0, y0, x1, y1, -16, 5 + lift)
    rect(m, 'sand', x0 + 0.2, y0 + 0.2, x1 - 0.2, y1 - 0.2, -11 + lift, 1.5)


def edge_run(m, ink, edges, thick=2.0, z=-16, h=5):
    sides = {'t': (0, 0, 20, thick), 'b': (0, 20 - thick, 20, 20),
             'l': (0, 0, thick, 20), 'r': (20 - thick, 0, 20, 20)}
    for k, e in enumerate(edges):
        rect(m, ink, *sides[e], z, h + 0.05 * k)    # a corner overlaps: never leave two tops coplanar


def corner_nub(m, corner, arm=3.2, thick=1.8):
    x = 0 if corner[1] == 'l' else 20
    y = 0 if corner[0] == 't' else 20
    xs = (x, x + arm) if x == 0 else (x - arm, x)
    ys = (y, y + thick) if y == 0 else (y - thick, y)
    xt = (x, x + thick) if x == 0 else (x - thick, x)
    yt = (y, y + arm) if y == 0 else (y - arm, y)
    wall(m, xs[0], ys[0], xs[1], ys[1])
    wall(m, xt[0], yt[0], xt[1], yt[1], 0.05)


GRASS_EDGES = {25: 't', 26: 'r', 27: 'b', 28: 'l', 29: 'tl', 30: 'tr', 31: 'br', 32: 'bl'}
GRASS_NUBS = {33: 'tl', 34: 'tr', 35: 'br', 36: 'bl'}


def grass_piece(m, n):
    edges = GRASS_EDGES.get(n, '')
    lawn(m, 15 + n, edges)
    edge_run(m, 'buff', edges)
    edge_run(m, 'sand', edges, 0.8, -11, 1.5)
    if n in GRASS_NUBS:
        corner_nub(m, GRASS_NUBS[n])


def water(m, seed=2):
    m.box('water', -16, -16, -28, 128, 128, 9)
    rng = Random(seed)
    for _ in range(16):
        m.box('ripple', rng.uniform(-4, 94), rng.uniform(-4, 98), -18.99, rng.uniform(6, 16), 2.2, 0.05)


def quay_walls(m, edges, lift=0.0):
    for e in edges:
        band = {'t': (0, 0, 20, 1.8), 'b': (0, 18.2, 20, 20), 'l': (0, 0, 1.8, 20), 'r': (18.2, 0, 20, 20)}[e]
        shadow = {'t': (0, 1.8, 20, 3.0), 'b': (0, 17.0, 20, 18.2), 'l': (1.8, 0, 3.0, 20), 'r': (17.0, 0, 18.2, 20)}[e]
        rect(m, 'tar', *shadow, -19.2, 0.1 + lift)
        rect(m, 'stone', *band, -19, 5 + lift)
        rect(m, 'cream', band[0] + (0.3 if e in 'tb' else 0), band[1] + (0.3 if e in 'lr' else 0),
             band[2] - (0.3 if e in 'tb' else 0), band[3] - (0.3 if e in 'lr' else 0), -14 + lift, 1)


def quay(m, edges, seed=2):
    """Water with a stone quay along the given sides of the tile (t, b, l, r)."""
    water(m, seed)
    quay_walls(m, edges)


def quay_nub(m, corner):
    water(m, 4)
    x = 0 if corner[1] == 'l' else 20
    y = 0 if corner[0] == 't' else 20
    x0, x1 = (0, 3) if x == 0 else (17, 20)
    y0, y1 = (0, 3) if y == 0 else (17, 20)
    rect(m, 'tar', x0 - (0.8 if x else -0.0), y0, x1, y1 + 0.8, -19.2, 0.1)
    rect(m, 'stone', x0, y0, x1, y1, -19, 5)
    rect(m, 'cream', x0 + 0.4, y0 + 0.4, x1 - 0.4, y1 - 0.4, -14, 1)


def quay_diag(m, n):
    """Quays that turn: a stone apron with a diagonal edge (45-48) over water."""
    water(m, n)
    # These corners also meet back-to-back to form a four-tile basin.
    # Run the same coping and shadow right around it, meeting straight
    # quays at the same depth on both edges of every turn.
    m.turns = {45: 0, 46: 1, 47: 2, 48: 3}[n]
    for ink, edge, z, h in [('tar', 14, -19, 2), ('cream', 9, -17, 4), ('paver', 3, -13, 1)]:
        def span(v):
            end = 96 if v < edge else max(edge, 55 + 1.414*edge - v)
            return 0, end
        strips(m, ink, z, h, span, step=1)


def pier(m, n):
    water(m, n)
    walls = {50: 'v15', 51: 'v5', 52: 't+v15', 53: 't+v4', 54: 'b+v15', 55: 'b+v4'}[n]
    for k, part in enumerate(walls.split('+')):
        lift = 0.05 * (k + 1)       # the wall and the quay cross: never leave two tops coplanar
        if part[0] == 'v':
            x = int(part[1:])
            rect(m, 'tar', x + 1.8, 0, x + 3.4, 20, -19.2, 0.1 + lift)
            rect(m, 'stone', x - 0.8, 0, x + 1.8, 20, -19, 5 + lift)
            rect(m, 'cream', x - 0.4, 0, x + 1.4, 20, -14 + lift, 1)
        else:
            quay_walls(m, part, lift * 2)


def ramp(m):
    # A stone slipway: wide treads falling to the water, dark below the last one.
    underlay(m, 'stone')
    for i in range(7):
        y = i * 3.0
        rect(m, 'stone' if i % 2 else 'chalk', 0.5, y, 19.5, y + 2.6, -19 + i * 0.2, 1 + i * 0.25)
    rect(m, 'tar', 0, 14, 20, 20, -17, 0.3)
    rect(m, 'water', 2, 15, 18, 20, -17.5, 0.6)
    rect(m, 'cream', 0, 0, 1.3, 20, -17, 4)
    rect(m, 'cream', 18.7, 0, 20, 20, -17, 4)


# ---------------------------------------------------------------- building roofs

def party_parapet(m, ink='rust', coping='sand', height=6):
    for x, y, w, d in ((0, 0, 96, 3.5), (92.5, 3.5, 3.5, 92.5), (0, 3.5, 3.5, 92.5), (3.5, 92.5, 89, 3.5)):
        m.box(ink, x, y, 0, w, d, height)
        m.box(coping, x, y, height, w, d, 1.4)


def stack(m, x, y, w=14, d=12, h=24, pots=2, ink='clay'):
    m.box(ink, x, y, 2, w, d, h)
    m.box('sand', x - 1, y - 1, h + 2, w + 2, d + 2, 3)
    for i in range(pots):
        px = x + 2 + i * (w - 6) / max(1, pots - 1) if pots > 1 else x + w / 2 - 2
        m.box('rust', px, y + d / 2 - 2, h + 5, 4, 4, 5)
        m.box('iron', px + 0.8, y + d / 2 - 1.2, h + 10, 2.4, 2.4, 0.4)


def skylight(m, x, y, w, d, z=2, rise=4):
    m.box('iron', x - 2, y - 2, z, w + 4, d + 4, rise)
    m.box('sky', x, y, z + rise, w, d, 1.4)
    m.box('cream', x, y + d - 3, z + rise + 1.4, w, 3, 0.7)
    n = max(2, int(w // 7))
    for i in range(1, n):
        m.box('zinc', x + i * w / n - 0.6, y, z + rise + 1.4, 1.2, d, 0.8)


def seams(m, ink='lead', z=2, h=0.4, step=9):
    for x in range(6, 96, step):
        m.box(ink, x, 4, z, 0.9, 88, h)


def flat_deck(m, deck='slate'):
    m.box(deck, 0, 0, 0, 96, 96, 3)


def flat_roof(m, seed, lights=((20, 24, 24, 32), (56, 24, 24, 32)), chimney=None, deck='slate'):
    flat_deck(m, deck)
    seams(m, z=3, step=18)
    rng = Random(seed)
    roofs.patch(m, 10 + rng.randrange(8), 62 + rng.randrange(6), 3, 17, 14)
    party_parapet(m, coping=('stone', 'cream', 'iron')[seed % 3], height=5 + seed % 6)
    for x, y, w, d in lights:
        skylight(m, x, y, w, d, 3)
    if chimney:
        stack(m, *chimney)


def tank_roof(m, seed):
    # Cistern on a trestle, with a stepped conical lid and a little vent.
    flat_roof(m, seed, ((58, 18, 21, 48),), deck='slate')
    x, y = 30, 55
    m.box('iron', x-14, y-14, 3, 28, 28, 22)
    surfaces.disc(m, 'oak', x, y, 19, 25, 19)
    surfaces.disc(m, 'iron', x, y, 21, 44, 2)
    for i in range(4):
        surfaces.disc(m, 'sand', x, y, 18-4*i, 46+3*i, 3)
    surfaces.disc(m, 'iron', x, y, 4, 58, 5)


def gable(m, ink='tile', along='x', seed=1, flash=True):
    """Two slopes meeting at a ridge. `along` is the direction of the ridge."""
    flat_deck(m, 'slate')
    ridge = 22
    for i in range(0, 48, 4):
        rise = ridge * (i + 4) / 48
        for half in (0, 1):
            y = i if half == 0 else 92 - i
            paint = ink if half == 0 else 'shade_' + ink
            if along == 'x':
                m.box(paint, 0, y, 3, 96, 4, rise - 0.5 + 0.8, 0)
            else:
                m.box(paint, y, 0, 3, 4, 96, rise - 0.5 + 0.8, 0)
    # battens on the slopes, ridge cap and flashed end walls
    cap, batten = ('clay', 'rust') if ink == 'clay' else ('zinc', 'lead')
    if along == 'x':
        m.box(cap, 0, 45, 3 + ridge, 96, 6, 1.6)
        for y in range(2, 46, 5):
            h = 3 + ridge * (y + 4) / 48
            m.box(batten, 0, y, h, 96, 0.7, 0.5)
            m.box(batten, 0, 94 - y - 0.7, h, 96, 0.7, 0.5)
        for x in (0, 93):
            m.box('sand', x, 0, 0, 3, 96, 3 + ridge + 2)
    else:
        m.box(cap, 45, 0, 3 + ridge, 6, 96, 1.6)
        for x in range(2, 46, 5):
            h = 3 + ridge * (x + 4) / 48
            m.box(batten, x, 0, h, 0.7, 96, 0.5)
            m.box(batten, 94 - x - 0.7, 0, h, 0.7, 96, 0.5)
        for y in (0, 93):
            m.box('sand', 0, y, 0, 96, 3, 3 + ridge + 2)
    if flash:
        stack(m, 14 + Random(seed).randrange(30), 6 if along == 'x' else 30, 12, 10, 14, 1)


def hall_roof(m):
    flat_deck(m, 'slate')
    for i in range(10):
        d = 4.5 * i
        m.box('stone' if i % 2 else 'concrete', d, d, 3 + i * 3, 96 - 2 * d, 96 - 2 * d, 3.2)
    m.box('cream', 40, 40, 34, 16, 16, 3)
    m.box('enamel', 45, 45, 37, 6, 6, 6)


def mansard_roof(m, seed=1):
    roofs.mansard(m)
    # a skylight and a lead flat on the crown, a stack set back from the edge
    stack(m, 60 + Random(seed).randrange(10), 56, 10, 10, 8, 1)


def courtyard(m, seed):
    # The recessed centre of a shopping or residential block. Keep the
    # paving visible at every address, regardless of the variant chosen.
    slabs(m, 0, 0, 96, 96)
    rng = Random(seed)
    for x, y, w, d in ((0, 0, 4, 96), (92, 0, 4, 96), (4, 0, 88, 4), (4, 92, 88, 4)):
        m.box('mortar', x, y, G, w, d, rng.randint(15, 23))
    # A drain by one corner of the court.
    m.box('iron', 10, 10, G + 3, 10, 10, 1)
    for x in (12, 16):
        m.box('lead', x, 11, G + 4, 2, 8, 1)


def shed_roof(m, seed=1):
    # A lean-to of overlapping sheets, with a gutter and a tarred fillet.
    flat_deck(m, 'lead')
    for i in range(0, 96, 6):
        m.box('slate' if i % 12 else 'lead', 0, i, 3, 96, 5.5, 3 + i / 24)
        m.box('mortar', 0, i + 5.2, 3, 96, 0.5, 3.4 + i / 24)
    m.box('zinc', 0, 90, 8, 96, 6, 2)
    stack(m, 70, 62, 12, 10, 12, 1)


def yard(m, seed=1):
    # A walled yard of flags with a gate gap and a weighbridge.
    underlay(m, 'granite')
    for x in range(0, 96, 24):
        for y in range(0, 96, 24):
            m.box('paver' if (x // 24 + y // 24) % 2 else 'chalk', x, y, G, 23, 23, 3)
    m.box('rust', 0, 0, G, 96, 7, 14)
    m.box('sand', 0, 0, G + 14, 96, 7, 1.5)
    m.box('rust', 0, 7, G, 7, 89, 14)
    m.box('sand', 0, 7, G + 14, 7, 89, 1.5)
    m.box('rust', 89, 7, G, 7, 89, 14)
    m.box('sand', 89, 7, G + 14, 7, 89, 1.5)
    m.box('iron', 22, 88, G, 52, 6, 16)
    for x in range(24, 70, 6):
        m.box('brass', x, 91, G + 16, 1.2, 1.2, 4)
    m.box('lead', 26, 30, G + 3, 44, 26, 2)
    m.box('zinc', 28, 32, G + 5, 40, 22, 1)


def tower_roof(m, seed=1):
    roofs.tar(m, glazed=False)
    for i in range(4):
        m.box('stone', 8 + i * 5, 8 + i * 5, 3 + i * 5, 80 - i * 10, 80 - i * 10, 5)
        m.box('cream', 7 + i * 5, 7 + i * 5, 8.05 + i * 5, 82 - i * 10, 82 - i * 10, 1)
    m.box('brass', 44, 44, 26, 8, 8, 12)


def spire_roof(m):
    street.spire(m)


def dock_roof(m):
    # Joined bays of a goods shed, not separate houses beside the basin.
    flat_deck(m, 'lead')
    for x in range(0, 96, 24):
        m.box('sky', x+3, 4, 3, 16, 88, 2)
        m.box('iron', x, 0, 3, 4, 96, 4)
        m.box('zinc', x+4, 0, 3, 4, 96, 4)
    for y in (0, 91):
        m.box('slate', 0, y, 7, 96, 5, 1)


RECIPES = {
    'tank': tank_roof,
    'monitor': lambda m, s: flat_roof(m, s, ((14, 20, 61, 16), (14, 51, 61, 16)), deck='lead'),
    'tar': lambda m, s: flat_roof(m, s, deck='zinc'),
    'tar1': lambda m, s: flat_roof(m, s, ((26, 40, 44, 22),), deck='zinc'),
    'tar_stack': lambda m, s: flat_roof(m, s, ((12, 18, 22, 26),), chimney=(58, 54, 16, 14, 22, 2), deck='concrete'),
    'chimney': lambda m, s: flat_roof(m, s, ((14, 14, 20, 20),), chimney=(48, 40, 24, 24, 20, 3), deck='lead'),
    'tar_blank': lambda m, s: flat_roof(m, s, (), chimney=(34, 30, 20, 18, 16, 2), deck='zinc'),
    'gable_x': lambda m, s: gable(m, 'tile', 'x', s),
    'gable_y': lambda m, s: gable(m, 'tile', 'y', s),
    'slate_x': lambda m, s: gable(m, 'lead', 'x', s),
    'slate_y': lambda m, s: gable(m, 'slate', 'y', s),
    'clay_x': lambda m, s: gable(m, 'clay', 'x', s),
    'mansard': mansard_roof,
    'court': courtyard,
    'hall': lambda m, s: hall_roof(m),
    'shed': shed_roof,
    'yard': yard,
    'tower': tower_roof,
    'spire': lambda m, s: spire_roof(m),
    'dock': lambda m, s: dock_roof(m),
    'elevated': lambda m, s: elevated(m, s),
}

# roof number -> (recipe, seed, turns of 90 degrees)
BUILDING_ROOFS = {
    57: ('hall', 1, 0), 58: ('slate_y', 2, 0), 59: ('tar', 3, 0), 60: ('tar', 4, 2), 61: ('elevated', 1, 0),
    62: ('slate_x', 5, 0), 63: ('shed', 6, 0), 64: ('elevated', 2, 0), 65: ('elevated', 3, 0),
    66: ('gable_x', 7, 1), 67: ('yard', 8, 0), 68: ('tar_blank', 9, 0), 69: ('court', 10, 0),
    70: ('tar1', 11, 2), 71: ('chimney', 12, 0), 72: ('chimney', 13, 1), 73: ('mansard', 14, 0),
    74: ('gable_x', 15, 0), 75: ('tar_stack', 16, 0), 76: ('dock', 17, 0), 77: ('spire', 18, 0),
    78: ('tower', 19, 0), 79: ('gable_x', 20, 0), 80: ('tar', 21, 1), 81: ('tar1', 22, 3),
    82: ('chimney', 23, 2), 83: ('chimney', 24, 3), 84: ('mansard', 25, 1), 85: ('tar_stack', 26, 2),
    86: ('gable_y', 27, 0), 87: ('tar_blank', 28, 1), 88: ('elevated', 4, 0),
}


# Different silhouettes on adjoining lots, including long runs of one roof id.
# Keep the two axes of a pitch distinct; alternate roof furniture on the flats.
def alternate(m, n, variant):
    if n in layout.LAWNS:
        m.variant = variant + 1
        ground_piece(m, n)
        return
    recipe, seed, turns = BUILDING_ROOFS[n]
    if recipe in ('hall', 'tower'):
        choices = ('tar1', 'slate_x', 'tar_stack')
    elif recipe.startswith(('gable', 'slate', 'shed')):
        # Only the fourth look of a slate pitch can be warm. roof_variant
        # selects that slot on one checkerboard parity, never on adjoining lots.
        choices = ('slate_y', 'mansard', 'clay_x' if recipe.startswith('slate') else 'gable_x')
    elif recipe == 'court':
        choices = ('court',) * 3
    else:
        choices = ('tank', 'tar1', 'monitor') if seed % 2 else ('tar_stack', 'chimney', 'tar')
    m.turns = (turns + variant + 1) % 4
    underlay(m, 'slate')
    RECIPES[choices[variant]](m, seed + 11 * (variant + 1))


def ground_piece(m, n):
    """Pieces 0-56: roads, pavements, tram lines, lawns and water, by their own numbers."""
    quads = layout.QUADS
    if n in quads:
        pavement(m, quads[n].split(), n + 1)
    elif n in (19, 24):
        asphalt(m, n)
    elif n == 20:
        rails(m, (0,))
    elif n == 21:
        rails(m, (1,))
    elif n == 22:
        rails(m, (0, 1))
    elif n == 23:
        lawn(m, 23)
    elif 25 <= n <= 36:
        grass_piece(m, n)
    elif n in (37, 38):
        quay(m, 'l' if n == 37 else 'r', n)
    elif n in (39, 40):
        quay(m, 't' if n == 39 else 'b', n)
    elif 41 <= n <= 44:
        quay_nub(m, {41: 'bl', 42: 'br', 43: 'tr', 44: 'tl'}[n])
    elif 45 <= n <= 48:
        quay_diag(m, n)
    elif n == 49:
        water(m, 49)
    elif 50 <= n <= 55:
        pier(m, n)
    elif n == 56:
        ramp(m)
    else:
        raise ValueError(n)


def roof_piece(m, n):
    if n < 57:
        ground_piece(m, n)
        return
    recipe, seed, m.turns = BUILDING_ROOFS[n]
    if recipe != 'elevated':
        underlay(m, 'slate')
    RECIPES[recipe](m, seed)


# ---------------------------------------------------------------- borders

def frame(m, sides):
    """The edge of the map: a navy enamel band with a stone rail along each side facing the map."""
    underlay(m, 'enamel')
    for k, e in enumerate(sides):
        x0, y0, x1, y1 = {'t': (0, 66, 96, 96), 'b': (0, 0, 96, 30), 'l': (0, 0, 30, 96), 'r': (66, 0, 96, 96)}[e]
        lift = 0.05 * k       # the rails of a corner overlap; never leave their tops coplanar
        m.box('stone', x0, y0, G, x1 - x0, y1 - y0, 6 + lift)
        if e in 'tb':
            edge = y0 if e == 'b' else y1 - 4
            m.box('cream', x0, edge, G + 6, 96, 4, 1.2 + lift)
        else:
            edge = x0 if e == 'r' else x1 - 4
            m.box('cream', edge, y0, G + 6, 4, 96, 1.2 + lift)
    for i in range(9, 96, 24):
        for k, e in enumerate(sides):
            if e in 'tb':
                m.box('brass', i, 44 if e == 'b' else 50, G + 7.4, 6, 3, 1.4 + 0.05 * k)
            else:
                m.box('brass', 44 if e == 'l' else 50, i, G + 7.4, 3, 6, 1.4 + 0.05 * k)


FACING = {0: 'r', 1: 'l', 2: 'b', 3: 't', 4: 'rb', 5: 'lb', 6: 'rt', 7: 'lt'}


# ---------------------------------------------------------------- plan blocks (one block is one 96-unit picture)

def ring(m, seed, w=8):
    asphalt(m, seed)
    slabs(m, 0, 0, 96, 96, 'plan_')


def roof_slab(m, x, y, w, d, ink, top, rim=True):
    m.box(ink, x, y, top, w, d, 1.2)
    if rim:
        for k, (bx, by, bw, bd) in enumerate(((x, y, w, 2), (x, y + d - 2, w, 2), (x, y, 2, d), (x + w - 2, y, 2, d))):
            # At plan scale a two-unit coping colours much of the roof.
            m.box('concrete', bx, by, top, bw, bd, 2.2 + 0.05 * k)


def gable_strips(m, ink, x, y, w, d, top, axis, rise=5, steps=6):
    """A pitched roof as stepped slabs rising to a ridge along `axis` ('x' or 'y')."""
    n = steps
    for k in range(n):
        for half in (0, 1):
            f = (k + 1) / n
            if axis == 'x':
                span = d / 2 / n
                yy = y + k * span if half == 0 else y + d - (k + 1) * span
                m.box(ink, x, yy, top, w, span + 0.1, 0.6 + rise * f)
            else:
                span = w / 2 / n
                xx = x + k * span if half == 0 else x + w - (k + 1) * span
                m.box(ink, xx, y, top, span + 0.1, d, 0.6 + rise * f)
    cap = 'clay' if ink == 'clay' else 'zinc'
    if axis == 'x':
        m.box(cap, x, y + d / 2 - 1, top + rise, w, 2, 1.2)
    else:
        m.box(cap, x + w / 2 - 1, y, top + rise, 2, d, 1.2)


def sawtooth(m, x, y, w, d, top, axis='y', bays=5):
    """Factory roof: slate ribs with a glazed face to each, running along `axis`."""
    m.box('slate', x, y, top, w, d, 1)
    for i in range(bays):
        if axis == 'y':
            bx = x + i * w / bays
            m.box('zinc', bx, y, top + 1, w / bays * 0.55, d, 2.4)
            m.box('sky', bx + w / bays * 0.55, y, top + 1, w / bays * 0.3, d, 1.4)
        else:
            by = y + i * d / bays
            m.box('zinc', x, by, top + 1, w, d / bays * 0.55, 2.4)
            m.box('sky', x, by + d / bays * 0.55, top + 1, w, d / bays * 0.3, 1.4)


def building(m, x, y, w, d, style, rng, height=7):
    top = G + height
    m.box('mortar', x, y, G, w, d, height)
    if style == 'tar':
        roof_slab(m, x, y, w, d, rng.choice(('slate', 'slate', 'lead')), top)
        sw, sd = max(5.0, w * 0.3), max(5.0, d * 0.26)
        sx, sy = x + w * rng.uniform(0.2, 0.5), y + d * rng.uniform(0.2, 0.55)
        m.box('iron', sx, sy, top + 1.2, sw, sd, 1.6)
        m.box('sky', sx + 0.8, sy + 0.8, top + 2.8, sw - 1.6, sd - 1.6, 0.8)
        if rng.random() < 0.65:
            m.box('clay', x + w * 0.66, y + d * 0.62, top + 1.2, 5, 5, 5)
    elif style == 'stone':
        roof_slab(m, x, y, w, d, rng.choice(('concrete', 'zinc', 'slate')), top)
        m.box('iron', x+w*.2, y+d*.31, top+1.2, w*.5, d*.26, 1.5)
        m.box('zinc', x+w*.24, y+d*.34, top+2.7, w*.42, d*.2, .7)
    elif style == 'pitch':
        # Only one corner of a court is eligible for the warm accent.
        accent = 'clay' if (x, y) == (12, 12) else 'slate'
        gable_strips(m, rng.choice(('tile', accent, 'lead', 'zinc')), x, y, w, d, top, rng.choice('xy'))
    elif style == 'lantern':
        roof_slab(m, x, y, w, d, 'iron', top, False)
        for i in range(max(2, int(w // 6))):
            m.box('sky', x + 1.5 + i * 6, y + 2, top + 1.2, 3.4, d - 4, 1)
            m.box('zinc', x + 5 + i * 6, y + 2, top + 1.2, 1.2, d - 4, 1.4)
    else:  # a flat roof of light asphalt with a stack
        roof_slab(m, x, y, w, d, 'lead', top)
        m.box('clay', x + w * 0.3, y + d * 0.3, top + 1.2, 5, 5, 6)


def city_block(m, seed, tone):
    rng = Random(seed)
    ring(m, seed)
    # One common plinth, with the pavement and its shadow outside the
    # replaceable court. Vary the roof finish, never the plot boundaries.
    m.box('iron', 10, 10, G, 76, 76, 4)
    m.box('paver', 36, 36, G + 4, 24, 24, 0.5)
    unit = 96 / PLAN_SIZE
    side = 7.5 * unit  # leave half a pixel for the seam between eight-pixel plots
    for x, y in layout.court_plots():
        building(m, x * unit, y * unit, side, side, rng.choice(tone), rng, height=rng.choice((7, 9, 12)))


def lot(m, edges, seed=3, inset=3):
    lawn(m, seed, edges)
    for k, e in enumerate(edges):
        x0, y0, x1, y1 = {'t': (0, 96 - inset - 3, 96, 96 - inset), 'b': (0, inset, 96, inset + 3),
                          'l': (inset, 0, inset + 3, 96), 'r': (96 - inset - 3, 0, 96 - inset, 96)}[e]
        m.box('chalk', x0, y0, -16, x1 - x0, y1 - y0, 1.5 + 0.05 * k)


def crown(m, ink, x, y, r, z, h, rng):
    """A round tree crown from overlapping rows at slightly different heights (no coplanar faces)."""
    rows = int(r * 2)
    for i in range(rows):
        dy = i + 0.5 - rows / 2
        span = r * r - dy * dy
        if span > 0:
            half = span ** 0.5 + rng.uniform(-0.5, 0.5)
            m.box(ink, x - half, y + dy - 0.75, z + 0.04 * (i % 5), 2 * half, 1.5, h)


def trees(m, seed, count=7, region=(16, 80)):
    rng = Random(seed)
    for _ in range(count):
        x, y = rng.uniform(*region), rng.uniform(*region)
        r = rng.uniform(7, 10)
        m.lawn[2].append((x + 3, y - 3, r))
        crown(m, 'moss', x + 3, y - 3, r, -15.5, 0.3, rng)
        crown(m, 'leaf', x, y, r, -14, 2.2, rng)


def canal(m, n):
    if n == 37:
        rails(m, (1,), n)
    else:
        asphalt(m, n)
        if n == 40:
            elevated_band(m)

    unit = 96 / PLAN_SIZE
    for wet, ink, height in ((False, 'cream', 2.2), (True, 'water', 2.4)):
        for y, left, right in layout.canal_rows(n, wet):
            m.box(ink, left*unit, y*unit, G, (right-left)*unit, unit, height)
    if n in layout.BRIDGES:
        parapets(m, layout.BRIDGES[n]*unit)
        return

    # Keep the horizontal ripples off both banks, including those that
    # straddle two rows of a bevel. Stagger overlapping tops to avoid black flecks.
    rows = {y: (left*unit, right*unit) for y, left, right in layout.canal_rows(n, True)}

    def fits(x, y):
        left, right = rows.get(int(y / unit), (0, 0))
        return left < x and x+8 < right

    rng = Random(n)
    for i in range(40):
        x, y = rng.uniform(10, 80), rng.uniform(10, 80)
        if fits(x, y) and fits(x, y+.9):
            m.box('ripple', x, y, G+2.4, 8, .9, .1+i*.005)


def parapets(m, edge):
    # Keep the lit outer rail and dark inner edge one plan pixel each.
    for turn in (0, 2):
        m.turns = turn
        m.box('iron', edge, 9, G, 6, 78, 3)
        m.box('cream', edge, 9, G+3, 3, 78, 1)
        for v in (9, 81):
            m.box('cream', edge, v, G+4, 6, 6, 1)
    m.turns = 0


PLAQUE = {4: 'clock', 6: 'bolt', 7: 'paper', 9: 'anchor', 42: 'flag', 43: 'cross', 44: 'badge', 45: 'tools',
          46: 'ingot', 47: 'post', 48: 'bell', 49: 'ledger', 50: 'dollar', 51: 'scales', 52: 'pot',
          53: 'clasp', 54: 'folder', 55: 'book', 56: 'face', 57: 'sign'}


def plaque(m, n):
    underlay(m, 'iron')
    m.box('granite', 7, 7, G, 82, 82, 3)
    m.box('tar', 9, 9, G + 3, 78, 78, 0.5)
    m.box('chalk', 12, 12, G + 3.5, 72, 72, 1.5)
    z = G + 5.5

    def e(ink, x, y, w, d, h=2.0, dz=0):
        m.box(ink, x, y, z + dz, w, d, h)
    kind = PLAQUE[n]
    cx = cy = 48
    if kind == 'clock':
        surfaces.disc(m, 'wine', cx, cy, 25, z, 2)
        surfaces.disc(m, 'cream', cx, cy, 19, z + 2, 1)
        e('iron', 46.5, 48, 3, 15, 1, 3)
        e('iron', 48, 46.5, 12, 3, 1, 3)
    elif kind == 'bolt':
        for x, y, w, d in ((46, 62, 14, 8), (40, 52, 14, 8), (36, 42, 14, 8), (44, 32, 14, 8), (50, 22, 14, 8)):
            e('brass', x, y, w, d, 2)
        e('iron', 30, 18, 4, 56, 0.5, 0)
    elif kind == 'paper':
        e('cream', 28, 22, 40, 52, 2)
        for i in range(6):
            e('iron', 33, 30 + i * 7, 30 - (i % 3) * 5, 2.2, 1, 2)
    elif kind == 'anchor':
        e('zinc', 46, 22, 4, 48, 2)
        e('zinc', 36, 56, 24, 4, 2)
        surfaces.disc(m, 'zinc', 48, 70, 6, z, 2)
        surfaces.disc(m, 'chalk', 48, 70, 3, z + 2, 0.5)
        for i in range(8):
            e('zinc', 26 + i * 2.2, 24 + abs(i - 3.5) * -1.6 + 8, 5, 4, 2)
            e('zinc', 70 - i * 2.2 - 5, 24 + abs(i - 3.5) * -1.6 + 8, 5, 4, 2)
    elif kind == 'flag':
        for i in range(7):
            e('wine' if i % 2 == 0 else 'cream', 22, 26 + i * 6.5, 54, 6.5, 2)
        e('enamel', 22, 26 + 3 * 6.5, 26, 4 * 6.5, 2.4)
        for i in range(3):
            for j in range(3):
                e('cream', 26 + i * 8, 30 + 3 * 6.5 + j * 6, 2.4, 2.4, 0.6, 2.4)
    elif kind == 'cross':
        surfaces.disc(m, 'cream', cx, cy, 26, z, 2)
        e('wine', 42, 26, 12, 44, 2.6)
        e('wine', 26, 42, 44, 12, 2.6)
    elif kind == 'badge':
        for i in range(12):
            w = 46 - i * 2.4 if i > 5 else 46
            e('brass', 48 - w / 2, 70 - i * 4, w, 4.2, 2)
        e('wine', 42, 44, 12, 12, 2.6)
    elif kind == 'tools':
        for i in range(10):
            e('zinc', 24 + i * 5, 26 + i * 4.5, 7, 6, 2)
            e('zinc', 24 + i * 5, 68 - i * 4.5, 7, 6, 2.4)
        surfaces.disc(m, 'zinc', 72, 70, 7, z, 2.4)
        surfaces.disc(m, 'chalk', 72, 70, 3.2, z + 2.4, 0.4)
    elif kind == 'ingot':
        for i in range(9):
            w = 54 - i * 2.2
            e('brass' if i % 3 else 'wheat', 48 - w / 2, 28 + i * 4.6, w, 4.8, 2 + i * 0.1)
    elif kind == 'post':
        e('zinc', 26, 30, 44, 30, 3)
        e('iron', 36, 38, 24, 4, 1, 3)
        e('iron', 36, 46, 24, 4, 1, 3)
        e('wine', 62, 52, 4, 20, 3)
        e('wine', 62, 66, 14, 6, 3)
    elif kind == 'bell':
        for i in range(10):
            w = 18 + i * 3.4
            e('brass', 48 - w / 2, 66 - i * 4, w, 4.2, 2)
        e('zinc', 41, 22, 14, 6, 2.4)
    elif kind == 'ledger':
        e('oak', 22, 24, 52, 48, 2)
        e('cream', 26, 28, 20, 40, 2.6)
        e('cream', 50, 28, 20, 40, 2.6)
        for i in range(5):
            e('iron', 28, 34 + i * 6, 16, 1.4, 1, 2.6)
            e('iron', 52, 34 + i * 6, 16, 1.4, 1, 2.6)
    elif kind == 'dollar':
        for y in (62, 46, 30):
            e('brass', 32, y, 30, 6, 2)
        e('brass', 32, 46, 6, 22, 2)
        e('brass', 56, 30, 6, 22, 2)
        e('iron', 45.5, 20, 3, 56, 0.6, 2)
    elif kind == 'scales':
        e('brass', 45.5, 22, 5, 46, 2)
        e('brass', 24, 62, 48, 4, 2)
        for x in (20, 60):
            surfaces.disc(m, 'zinc', x + 8, 32, 11, z, 1.4)
            e('iron', x + 7.5, 36, 1, 26, 0.4, 0)
    elif kind == 'pot':
        surfaces.disc(m, 'iron', cx, 46, 24, z, 3)
        surfaces.disc(m, 'tar', cx, 46, 19, z + 3, 0.4)
        for x in (26, 66):
            e('iron', x, 16, 5, 7, 2)
    elif kind == 'clasp':
        e('linen', 22, 40, 26, 14, 2)
        e('sand', 46, 42, 26, 14, 2.4)
        e('iron', 14, 36, 8, 22, 2)
        e('wine', 74, 38, 8, 22, 2)
        for i in range(4):
            e('linen', 44 + i * 4, 40 + i * 0.8, 3, 12, 2.8)
    elif kind == 'folder':
        e('sky', 22, 24, 52, 46, 2)
        e('sky', 22, 70, 24, 6, 2)
        e('cream', 28, 30, 40, 30, 2.4)
        for i in range(4):
            e('iron', 31, 34 + i * 6, 34 - (i % 2) * 8, 2, 1, 2.4)
    elif kind == 'book':
        e('enamel', 24, 22, 48, 56, 2.6)
        e('brass', 24, 22, 5, 56, 2.9)
        e('brass', 33, 60, 30, 4, 3.0)
        e('cream', 70, 24, 2, 52, 2.2)
    elif kind == 'face':
        surfaces.disc(m, 'linen', cx, cy, 24, z, 2)
        for x in (38, 54):
            e('iron', x, 52, 5, 5, 2.4)
        e('wine', 38, 36, 20, 5, 2.4)
        e('brass', 24, 62, 48, 7, 2.4)
    else:  # sign
        e('oak', 22, 34, 52, 38, 2)
        for i in range(4):
            e('cream', 28, 40 + i * 7, 40 - (i % 2) * 10, 2.4, 1, 2.2)
        e('oak', 28, 18, 5, 18, 2)
        e('oak', 64, 18, 5, 18, 2)


def warehouses(m, n):
    asphalt(m, n)
    slabs(m, 0, 0, 96, 96, 'plan_')
    top = G + 6
    if n == 10:
        for i in range(4):
            roof_slab(m, 10 + i * 20.5, 8, 17, 80, 'slate' if i % 2 else 'lead', top)
    elif n == 11:
        sawtooth(m, 8, 8, 54, 80, top, 'y', 6)
        roof_slab(m, 68, 8, 20, 80, 'lead', top)
    elif n == 12:
        sawtooth(m, 8, 54, 80, 34, top, 'x', 4)
        sawtooth(m, 8, 8, 80, 34, top, 'x', 4)
        m.box('paver', 8, 44, G + 1, 80, 8, 1)
    elif n == 13:
        sawtooth(m, 8, 8, 52, 80, top, 'y', 6)
        for i in range(5):
            m.box('oak' if i % 2 else 'wheat', 66, 10 + i * 16, G + 1, 20, 12, 5)
    else:
        sawtooth(m, 8, 8, 80, 80, top, 'y', 9)


def rails_with(m, n, left=None, right=None):
    asphalt(m, n)
    seen = Random(n)
    for x0, side in ((0, left), (60, right)):
        if side == 'masses':
            building(m, x0 + 4, 6, 28, 38, seen.choice(('tar', 'pitch')), seen)
            building(m, x0 + 4, 52, 28, 38, seen.choice(('tar', 'lantern')), seen)
        elif side == 'one':
            building(m, x0 + 6, 28, 22, 40, 'tar', seen)
        elif side == 'dark':
            m.box('iron', x0, 0, G, 36, 96, 3)
    elevated_band(m)


def plan_piece(m, n):
    if n == 0:   # an industrial yard: sheds each side of a rail siding
        lawn(m, 0)
        m.box('asphalt', 36, -16, G, 24, 128, 3)
        for x in (41, 53):
            m.box('zinc', x, -16, G + 3, 2.4, 128, 1)
        for y in (5, 35, 65):
            building(m, 6, y, 24, 24, 'lantern', Random(y))
            building(m, 66, y, 24, 24, 'tar', Random(y + 1))
    elif n in layout.COURTS:
        tones = {1: ('tar', 'tar', 'lantern', 'pitch'), 2: ('pitch', 'pitch', 'tar', 'flat'),
                 3: ('tar', 'pitch', 'flat', 'tar'), 15: ('flat', 'tar', 'flat', 'pitch'),
                 16: ('flat', 'pitch', 'tar', 'flat'), 17: ('pitch', 'flat', 'flat', 'tar'),
                 18: ('tar', 'flat', 'pitch', 'flat')}[n]
        city_block(m, n, tones)
    elif n in PLAQUE:
        plaque(m, n)
    elif n == 8:   # works with a round tank on a sawtooth roof
        asphalt(m, 8)
        slabs(m, 0, 0, 96, 96, 'plan_')
        sawtooth(m, 8, 8, 80, 80, G + 6, 'y', 9)
        surfaces.disc(m, 'zinc', 66, 66, 22, G + 7, 3)
        surfaces.disc(m, 'sky', 66, 66, 18, G + 10, 1)
    elif n == 5 or n in (68, 69, 70):    # a park: lawn, gravel walks, trees, and a covered walk
        lot(m, 'tblr' if n != 5 else 'tb', n)
        if n == 5:
            m.box('sand', 44, 0, -15.6, 8, 96, 0.5)
        if n != 5:
            for i in range(12):
                m.box('oak', 8 + i * 6.5, 40, -16, 5.4, 16, 5 + (i % 2) * 0.6)
            m.box('sand', 4, 38, -11, 88, 20, 1.2)
            m.box('enamel', 4, 46, -9.8, 88, 4, 0.6)
        trees(m, n, 6, (10, 82))
    elif 10 <= n <= 14:
        warehouses(m, n)
    elif 19 <= n <= 24 or n in layout.BRIDGES:
        canal(m, n)
    elif n in (25, 26, 27, 28, 29, 30, 31, 32, 33):
        lot(m, {25: 'l', 26: '', 27: 'tr', 28: 'tl', 29: 'b', 30: 'br', 31: 'bl', 32: 'r', 33: 't'}[n], n, 3)
    elif n == 34:
        rails(m, (0,), 34)
    elif n == 35:
        rails(m, (1,), 35)
    elif n == 36:
        rails(m, (0, 1), 36)
    elif n == 38:
        rails_with(m, n, 'one', 'dark')
    elif n == 39:
        rails_with(m, n, 'masses', 'masses')
    elif n == 41:
        rails(m, (0,), 41)
        elevated_band(m)
    elif n in (58, 59, 60):
        rails_with(m, n, 'masses', 'masses')
    elif n == 61:
        rails_with(m, n, 'dark', 'dark')
    elif n in (62, 63, 64, 65, 66, 67):
        lot(m, {62: 'tblr', 63: 'tbr', 64: 'tlr', 65: 'lrb', 66: 'tb', 67: 'lr'}[n], n, 4)
    else:        # unused numbers: plain paving
        asphalt(m, n)
        slabs(m, 0, 0, 96, 96, 'plan_')


def elevated_band(m):
    m.box('lead', 36, -16, G, 24, 128, 3.2)
    m.box('tar', 38, -16, G + 3.2, 20, 128, 0.6)
    for v in range(-4, 100, 8):
        m.box('oak', 37, v, G + 3.8, 22, 3.4, 1.2)
    for x in (41, 53):
        m.box('zinc', x, -16, G + 5, 2.6, 128, 1.2)


# ---------------------------------------------------------------- the renderer

def build_scene():
    from mathutils import Vector
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.world = bpy.data.worlds.new('Sky')
    studio.rig(scene)
    scene.cycles.samples = 10
    for light in [o for o in scene.objects if o.type == 'LIGHT']:
        bpy.data.objects.remove(light, do_unlink=True)
    # A fixed key from the upper left and a cool fill from the right. Sunlight, so that every piece
    # of the map is lit the same way wherever it sits.
    for direction, power, tint in (((0.55, -0.45, -0.70), 2.4, (1, 0.88, 0.72)),
                                   ((-0.6, 0.25, -0.75), 0.5, (0.74, 0.87, 1))):
        bpy.ops.object.light_add(type='SUN')
        obj = bpy.context.object
        obj.data.energy, obj.data.color, obj.data.angle = power, tint, radians(4)
        obj.rotation_euler = Vector(direction).to_track_quat('-Z', 'Y').to_euler()
    scene.camera.data.type = 'ORTHO'
    scene.camera.rotation_euler = (0, 0, 0)
    return scene


def paints_for():
    paints = {name: studio.paint(name, tuple(c * PAINT_LIGHT.get(name, 1) for c in color), roughness=0.65)
              for name, color in street.COLOURS.items() if name not in ROOF_PAINT and name != 'asphalt'}
    weather.ROOF = weather.ROOF | {'concrete'}
    for name, colour in ROOF_PAINT.items():
        paints[name] = studio.paint(name, colour, roughness=0.7)
        if name in ('slate', 'tile', 'clay', 'lead'):
            shade = 'shade_' + name
            paints[shade] = studio.paint(shade, tuple(c * 0.47 for c in colour), roughness=0.7)
    # The road is lighter than in the street view: a whole map of it must still read at 20 pixels.
    paints['asphalt'] = studio.paint('asphalt', tuple(c * ROAD_LIGHT for c in street.COLOURS['asphalt']), roughness=0.65)
    weather.GROUND = weather.GROUND | {'plan_paver', 'plan_chalk'}     # worn like the rooftop paving
    for name in ('joint', 'paver', 'chalk'):
        paints['plan_' + name] = studio.paint('plan_' + name, tuple(c * PLAN_PAVING for c in street.COLOURS[name]), roughness=0.65)
    paints['water'] = studio.paint('water', tuple(c * WATER_LIGHT for c in (0.022, 0.069, 0.125)), roughness=0.3)
    paints['ripple'] = studio.paint('ripple', tuple(c * WATER_LIGHT for c in (0.084, 0.18, 0.27)), roughness=0.3)
    for paint in paints.values():
        weather.weather(paint, distant=True)
    return paints


def jobs():
    """(file name, builder, output pixels, noise seed). One file per piece number."""
    for n in range(ROOFS):
        yield f'roof-{n:02d}', (lambda m, n=n: roof_piece(m, n)), ROOF_SIZE, n
    for roof, numbers in layout.VARIANTS.items():
        for v, n in enumerate(numbers):
            name = Path(layout.roof_name(n)).stem
            yield name, (lambda m, roof=roof, v=v: alternate(m, roof, v)), ROOF_SIZE, n
    for n in range(BORDERS):
        yield f'border-{n}', (lambda m, n=n: frame(m, FACING[n])), ROOF_SIZE, 100 + n
    for n in range(PLAN):
        yield f'plan-{n:02d}', (lambda m, n=n: plan_piece(m, n)), PLAN_SIZE, 200 + n
    for n in layout.COURTS:
        for v, styles in enumerate((('stone', 'tar', 'pitch'), ('pitch', 'stone', 'stone'),
                                    ('tar', 'stone', 'flat')), 1):
            seed = n * 3 + v + 400
            yield f'court-{n:02d}-{v}', (lambda m, s=seed, t=styles: city_block(m, s, t)), PLAN_SIZE, seed
    for n in range(LOWBORDERS):
        yield f'lowborder-{n}', (lambda m, n=n: frame(m, FACING[n])), PLAN_SIZE, 300 + n


def main(output, selected):
    output.mkdir(parents=True, exist_ok=True)
    scene = build_scene()
    paints = paints_for()
    from buildings import landmarks
    for group, key in layout.LANDMARKS:
        name = layout.landmark_name(group, key)
        if selected and not any(name.startswith(s) for s in selected):
            continue
        obj = landmarks.build(group, key).finish(name, paints)
        scene.camera.location = (0, 0, 30)
        scene.camera.data.ortho_scale = 288 * XY
        scene.render.resolution_x = scene.render.resolution_y = 3 * ROOF_SIZE * SAMPLES
        scene.view_settings.exposure = EXPOSURE - .34
        path = output / f'{name}.png'
        scene.render.filepath = str(path)
        bpy.ops.render.render(write_still=True)
        street.remove_stamps(path)
        mesh = obj.data
        bpy.data.objects.remove(obj, do_unlink=True)
        bpy.data.meshes.remove(mesh)
    for name, build, pixels, number in jobs():
        if selected and not any(name.startswith(s) for s in selected):
            continue
        # Wear is tied to model space: move each piece to its own part of it so that
        # a long run of the same piece does not repeat one stain.
        m = Top(dx=(number * 37) % 400, dy=(number * 53) % 400)
        build(m)
        obj = m.finish(name, paints)
        scene.camera.location = (m.dx * XY, m.dy * XY, 30)
        scene.camera.data.ortho_scale = 96 * XY
        scene.render.resolution_x = scene.render.resolution_y = pixels * SAMPLES
        path = output / f'{name}.png'
        scene.view_settings.exposure = exposure(name)
        scene.render.filepath = str(path)
        bpy.ops.render.render(write_still=True)
        street.remove_stamps(path)
        mesh = obj.data
        bpy.data.objects.remove(obj, do_unlink=True)
        bpy.data.meshes.remove(mesh)
    if not selected or any('traffic-'.startswith(s) for s in selected):
        from vehicles import map_traffic
        map_traffic.render(scene, output)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', type=Path, help='PNG output folder')
    parser.add_argument('names', nargs='*', help='optional name prefixes: roof-, border-, plan-, lowborder-, landmark-, traffic-')
    args = parser.parse_intermixed_args(sys.argv[sys.argv.index('--') + 1:])
    main(args.output.resolve(), args.names)
