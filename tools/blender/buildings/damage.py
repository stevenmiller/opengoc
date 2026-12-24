# SPDX-License-Identifier: GPL-3.0-or-later
"""Blender models for --damage-pngs. Use buildings/render.py --damage."""
from math import cos, sin
from random import Random

from . import surfaces


def opening():
    # A punched-out window must let the marker animation behind the wall
    # through, even though the undamaged model has solid masonry inside it.
    import bpy
    paint = bpy.data.materials.new('Opening')
    paint.use_nodes = True
    tree = paint.node_tree
    hole = tree.nodes.new('ShaderNodeHoldout')
    tree.links.new(hole.outputs[0], tree.nodes['Material Output'].inputs['Surface'])
    return paint


def plank(m, ink, u, v, z, angle, length, width, rise):
    # Broken roof timber, tipped about the short end.
    x, y = cos(angle), sin(angle)
    a, b = u+y*width, v-x*width
    du, dv = x*length, y*length
    m.prism(ink, ((u, v), (a, b), (a+du, b+dv), (u+du, v+dv)), z, 2, rise)


def rubble(m, rng, u, v, z, radius, count):
    for i in range(count):
        angle = rng.uniform(0, 6.28)
        r = rng.random()*radius
        x, y = u+r*cos(angle), v+r*sin(angle)
        h = rng.uniform(1, 5)*(1-r/radius)
        m.box(rng.choice(('grit', 'clay', 'tar', 'stone', 'rust', 'lead')), x, y, z,
              rng.uniform(2, 7), rng.uniform(1, 5), h+1, rng.uniform(-1, 1))


def breach(face, rng, x, z, width, height, burnt):
    # Singed brick around the lintel; a few jagged teeth of glass left
    # in the top of the frame, a buckled transom and a split sill.
    for i in range(-4, width+4, 4):
        for j in range(0, rng.randrange(3, 9) if burnt else rng.randrange(1, 4)):
            face(rng.choice(('grit', 'tar', 'repair', 'mortar')), x+i, z+height+2*j, 3.8, 1.9, 3.4)
    face('opening' if burnt else 'iron', x, z, width, height, 3.7)
    for i in range(width):
        h = rng.uniform(0, 3) + (4 if i % 13 < 3 else 0)
        face('smoke' if burnt else 'sky', x+i, z+height-h, 1, h, 4)
    for i in range(width//2):
        face('tar' if burnt else 'oak', x+2*i, z+height*.39+i*.48, 2, 2, 4.5)
    for i in range(0, width, 6):
        face(rng.choice(('stone', 'slate', 'grit')), x+i, z-rng.uniform(1, 3), 5, 2, 5)
    if not burnt:
        for i in range(11):
            face('wheat', x+width*.6-i*.66, z+i, 3, 1.2, 5)


def facade(m, name, builders, allowance):
    rng = Random(41)
    part, _, burnt = name.partition('-')
    builders[part](m)
    allowance(m, part)
    if burnt:
        # Char the actual courses, joinery and awnings of the source model.
        soot = {'rust': 'tar', 'clay': 'mortar', 'wheat': 'grit', 'buff': 'repair',
                'sand': 'joint', 'cream': 'granite', 'oak': 'iron', 'linen': 'grit',
                'enamel': 'tar', 'wine': 'mortar', 'brass': 'rust', 'sky': 'tar'}
        m.inks = [soot.get(ink, ink) for ink in m.inks]
    bays = {
        'shop': ((10, 5, 44, 33), (66, 7, 15, 33)), 'cafe': ((7, 1, 24, 34), (65, 1, 24, 34)),
        'depot': ((11, -8, 48, 47), (72, 12, 16, 29)), 'flats': ((12, 3, 21, 41), (50, 11, 33, 37)),
        'bank': ((10, 6, 17, 39), (37, 3, 21, 41), (68, 6, 17, 39)),
        'hall': ((12, 0, 22, 40),), 'civic': ((22, 4, 18, 42), (56, 4, 18, 42)),
        'corner': ((12, 28, 14, 36), (40, 28, 14, 36), (68, 28, 14, 36)),
    }
    for face in (m.front, m.side):
        windows = bays[part]
        if face == m.side and part in ('shop', 'cafe', 'flats', 'depot'):
            windows = ((14, 11, 17, 35), (42, 11, 17, 35))
        for bay in windows:
            breach(face, rng, *bay, burnt)
        for i in range(18):
            face(rng.choice(('rust', 'grit', 'tar', 'stone')), rng.uniform(0, 90),
                 rng.uniform(-15, -10), rng.uniform(2, 6), rng.uniform(2, 5), rng.uniform(3, 9))
    if part == 'cafe':
        # The entrance shares a narrow pavement cut with the intact
        # frontage. Bank the fallen brick under the two broken windows,
        # not across the stair where the foot of the pile is sliced off.
        for x in (9, 69):
            for i in range(5):
                m.front(rng.choice(('rust', 'stone', 'clay')), x+4*i, -15, 4, rng.uniform(3, 8), 4)
        plank(m, 'rust' if burnt else 'oak', 11, -3, -11, 0, 18, 2, 8)
    else:
        rubble(m, rng, 38, -7, -15, 15, 38)
        plank(m, 'rust' if burnt else 'oak', 16, -6, -13, .04, 27, 3, 16)


def partition(m, side, h, rng):
    # Standing party wall at the back of a ruined tile. Splintered joist
    # ends hang below it, in the space once occupied by the floor below.
    left = side == 'left'

    def block(ink, x, z, width, depth, height):
        if left:
            m.box(ink, 0, x, z, depth, width, height)
        else:
            m.box(ink, x, 96-depth, z, width, depth, height)

    block('iron', 0, 0, 96, 5, h)
    for z in range(0, h, 4):
        for x in range(-(z % 8), 96, 10):
            ink = rng.choice(('tar', 'repair', 'mortar', 'grit', 'lead'))
            block(ink, max(0, x), z, min(96, x+10)-max(0, x)-.45, 5.5, 3.6)
    block('oak', 0, -4, 96, 7, 5)
    for x in range(6, 96, 12):
        block(rng.choice(('tar', 'rust', 'mortar')), x, -7, 4, rng.uniform(10, 24), 5)
        # Charred joists splay downwards from the sill.
        if left:
            plank(m, 'mortar', 3, x, -3, 0, 29, 4, -18)
        else:
            plank(m, 'mortar', x, 91, -3, -1.57, 29, 4, -18)


def heap(m, rng):
    m.box('grit', 0, 0, -16, 96, 96, 5)
    for i in range(9):
        rubble(m, rng, 16+30*(i%3), 14+31*(i//3), -11, 15, 42)
    # Change the fall of the timbers on adjacent tiles, but not the edge
    # of the standing wall or its connection to the next course.
    debris = Random(319 + m.variant)
    for i in range(22):
        plank(m, debris.choice(('oak', 'slate', 'mortar', 'rust')), debris.uniform(25, 65),
              debris.uniform(25, 65), -9, debris.uniform(0, 6.28), debris.uniform(18, 32), 4, debris.uniform(3, 24))
    for i in range(8):
        if m.variant:
            # A slipped tin cap and a skewed frame leaning against it.
            m.box('zinc' if i % 2 else 'lead', 46+4*i, 35, 7-i, 3.9, 38, 2, 14)
            plank(m, 'oak', 21+i, 18+4*i, -4, -.26, 33, 2, 15)
        else:
            m.box('lead' if i % 2 else 'slate', 18+4*i, 12, -5+i*.6, 3.9, 34, 2, 17)
            m.box('rust' if i % 2 else 'tile', 40+4*i, 40, 9-i*.6, 3.9, 33, 2, -11)
    for i in range(16):
        h = rng.randrange(3, 12) + max(0, 5-i)*8
        for z in range(-15, h, 4):
            m.box(rng.choice(('grit', 'mortar', 'tar')), 6*i, 0, z, 5.6, 5, 3.8)
            m.box(rng.choice(('tar', 'repair', 'lead')), 91, 90-6*i, z, 5, 5.6, 3.8)
    m.box('tar', 87, 81, -12, 5, 8, 75)
    plank(m, 'rust', 90, 85, 57, -2.1, 38, 5, -49)
    m.box('mortar', 2, 85, -12, 9, 9, 75)
    m.box('grit', 1, 84, 61, 11, 11, 4)


def frame(m, name):
    h = 56 if name == 'low-deck' else 88
    for face in (m.front, m.side):
        for x in range(0, 96, 30):
            face('oak', x, -12, 5, h+12, 5)
        for z in (-10, h-6):
            face('mortar', 0, z, 96, 6, 6)
        # The work mask goes in front of the shop. Leave the openings
        # clear behind a pair of braced bays and a planked access ladder.
        for x in range(0, 60, 2):
            rise = x if x < 30 else 60-x
            face('rust', x, -5 + rise*1.45, 2, 5, 7)
            face('oak', x, h-14 - rise, 2, 4, 7)
        for x in (67, 83):
            face('ochre', x, -8, 3, h+6, 8)
        for z in range(-4, h-4, 9):
            face('sand', 68, z, 17, 2, 9)
        for z in (7, h-19):
            face('oak', 0, z, 63, 3, 8)
        if name == 'brace':
            # A striped site barrier and iron straps at street level.
            face('cream', 2, 9, 56, 10, 9)
            for x in range(5, 52, 14):
                for j in range(10):
                    face('rust', x + j*.5, 9+j, 6, 1, 10)
        for x in (0, 30, 60, 90):
            face('iron', x, h-9, 5, 6, 9)
    if name != 'brace':
        m.box('mortar', 0, 0, 0, 96, 96, h-4)
        for x in range(0, 96, 6):
            m.box('oak' if x % 12 else 'ochre', x, 0, h-4, 5.6, 96, 4)


def build(m, name, builders, allowance):
    rng = Random(917)
    kind, _, side = name.partition('-')
    if kind in ('heap', 'wall', 'stub'):
        if kind == 'heap':
            heap(m, rng)
        for wall in ('left', 'right'):
            if side in (wall, 'both'):
                partition(m, wall, 32 if kind == 'stub' else 64, Random(23))
    elif name in ('deck', 'brace', 'low-deck'):
        frame(m, name)
    elif name == 'collapse':
        heap(m, rng)
    elif name == 'cinders':
        m.box('tar', -8, -8, -20, 112, 112, 4)
        m.box('repair', 0, 0, -16, 8, 96, 80)
        m.box('tar', 0, 88, -16, 96, 8, 80)
        rubble(m, rng, 45, 46, -16, 49, 230)
    elif name == 'pile':
        # Splintered joists thrown across each other over a little brick.
        rubble(m, rng, 48, 48, 0, 15, 45)
        for i in range(17):
            length = rng.uniform(20, 42)
            angle = rng.gauss(.75, .5) + (3.14 if i % 2 else 0)
            u, v = 48 + rng.uniform(-13, 13) - .5*length*cos(angle), 48 + rng.uniform(-13, 13) - .5*length*sin(angle)
            plank(m, ('oak', 'rust', 'oak', 'clay')[i % 4], u, v, 1 + .55*i, angle, length, rng.uniform(2, 4), rng.uniform(-3, 9))
    elif name == 'half':
        builders['attic'](m)
        allowance(m, 'attic')
    elif name in ('posts', 'sleepers'):
        surfaces.lawn(m)
        if name == 'posts':
            for x in (0, 85):
                for y in (0, 85):
                    m.box('rust', x, y, -16, 11, 11, 8)
                    m.box('stone', x-1, y-1, -8, 13, 13, 3)
        else:
            for x in range(0, 96, 9):
                m.box('oak', x, 32, -16, 4, 32, 2)
            for y in (37, 58):
                m.box('lead', 0, y, -14, 96, 2, 2)
    else:
        facade(m, name, builders, allowance)
