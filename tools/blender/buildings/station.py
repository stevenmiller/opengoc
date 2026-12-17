# SPDX-License-Identifier: GPL-3.0-or-later
"""Elevated station and approach spans. All five cuts share the same rail bed."""
from . import surfaces


def track(m, platform, span=(-96, 192)):
    # Run through both ends: the oblique cuts can borrow almost a full bay
    # from a neighbour. The sleepers, knee braces and rivets repeat at 96.
    # The paved platform covers only `span`, along the line. Past it the
    # plain viaduct deck carries on, so the next module joins that deck
    # and the paving never ends on a module seam.
    b = m.box
    b('iron', -96, 6, 74, 288, 5, 6)
    b('iron', -96, 29, 78, 288, 59, 40)
    b('lead', -96, 88, 112, 288, 2, 12)
    b('grit', -96, 29, 118, 288, 58, 1)
    b('iron', -96, 11, 74, 288, 18, 45)
    for u in range(-96, 192, 8):
        b('oak', u, 30, 119, 4, 38, 2)
        for v in (35, 57):
            b('iron', u, v, 121, 4, 5, 0.6)
    for v in (36, 58):
        b('iron', -96, v, 121, 288, 3, 3)
        b('zinc', -96, v, 124, 288, 3, 1)
    # Riveted plate girder with crossed braces between the web stiffeners.
    b('lead', -96, 9, 79, 288, 2, 37)
    for z in (80, 113):
        b('iron', -96, 6, z, 288, 5, 3)
        b('zinc', -96, 6, z+3, 288, 3, 0.7)
    for u in range(-96, 192, 24):
        b('iron', u, 5, 79, 3, 5, 38)
        for z in range(83, 114, 7):
            b('zinc', u+0.7, 4.5, z, 1.6, 1, 1.6)
        for rise in (-28, 28):
            m.prism('slate', ((u+24, 7), (u+24, 8), (u+3, 8), (u+3, 7)),
                    84 if rise > 0 else 112, 2, slope=rise)
    lo, hi = span
    for v in (11, 69):
        for start, end, paved in ((-96, lo, False), (lo, hi, platform), (hi, 192, False)):
            if end > start:
                b('granite' if paved else 'slate', start, v, 119, end-start, 18, 5)
                b('sand' if paved else 'zinc', start, 27 if v == 11 else v, 124, end-start, 2, 0.6)
        if platform:
            for u in range(lo, hi, 6):
                b('paver', u, v+2, 124, 5.6, 14, 0.4)
        rail = 11 if v == 11 else 86
        for u in range(-96, 192, 8):
            b('iron', u, rail, 124, 1.5, 1.5, 12)
        for z in (129, 135):
            b('iron', -96, rail, z, 288, 1.6, 1.5)


def canopy(m, start):
    # One shelter on the middle platform. Both adjoining cuts see the
    # same four bays, translated by exactly one section of the track.
    b = m.box
    for i in range(5):
        u = start + 16*i
        b('iron', u, 84, 124, 2, 2, 32)
        b('lead', u, 70, 154, 2, 16, 2, 3)
        b('iron', u, 76, 153, 2, 8, 2, -7)
        if i < 4:
            b('smoke', u, 85, 130, 16, 1, 26)
            for j in (0, 8):
                b('sky' if j else 'smoke', u+j, 70, 156, 8, 17, 1, 3)
                b('zinc', u+j, 70, 157, 1, 17, 0.8, 3)
    b('lead', start, 69, 154, 66, 2, 3)
    b('zinc', start, 69, 157, 66, 2, 0.6)
    b('lead', start, 86, 158, 66, 2, 2)


def column(m, u, v):
    """A steel column under the front girder, 30 px wide in the picture so
    it stays inside one cell column."""
    b = m.box
    b('granite', u, v, -16, 15, 15, 5)
    b('iron', u+1.5, v+1.5, -11, 12, 12, 85)
    for d in (0.5, 10.5):
        b('lead', u+d, v+0.5, -11, 3, 14, 84)
        for z in range(-6, 66, 8):
            b('slate', u+d+1, v-0.5, z, 1, 1, 1)
    for z in (-10, 58, 66):
        b('lead', u+0.5, v+0.5, z, 14, 14, 3)
    # The brace on the girder side only: the floor side stays inside the cell.
    m.prism('iron', ((u+13, v+7), (u+13, v+10), (u+13+9, v+10), (u+13+9, v+7)), 42, 5, 22)


def viaduct(m, supported=True):
    track(m, False)
    if supported:
        # The approach can sit over a building, not just a pavement. Only
        # the left half of the support slot (x 80..95) is clear of the
        # neighbouring facade. Keep the post, shoe and cap within it.
        for z, width, height, ink in ((-16, 8, 5, 'granite'), (-11, 6, 82, 'lead'), (71, 8, 6, 'iron')):
            m.box(ink, 78-width/2, 10-width/2, z, width, width, height)
        m.box('zinc', 76, 6, -10, 1, 1, 81)


def stairs(m):
    # A dog-leg under the deck. The lower flight has to stay in the two
    # middle columns: at either side the map draws ordinary paving instead.
    b = m.box
    b('granite', 65, 0, -16, 23, 6, 2)
    for i in range(14):
        v = 4 + 2.5*i
        z = -14 + 5*i
        b('lead', 67, v, z, 19, 2.5, 4)
        b('granite', 67, v-0.3, z+4, 19, 2.8, 1)
        b('zinc', 67, v-0.4, z+4, 19, 0.6, 0.7)
    for u in (66, 85):
        b('iron', u, 4, -19, 2, 35, 9, 70)
        for i in (0, 3, 6, 9, 12, 14):
            v = 4 + 2.5*i
            b('iron', u, v, -15+5*i, 2, 1.5, 18)
            b('zinc', u, v, 1+5*i, 2, 1.5, 1)
        b('lead', u, 4, 2, 2, 36, 2, 72)
        b('brass', u, 4, 4, 2, 36, 0.7, 72)
        b('iron', u, 38, -16, 2, 3, 89)
        b('lead', u-1, 37, -16, 4, 5, 5)
        b('iron', u, 4, -15, 2, 35, 3)
        b('slate', u, 22, -12, 2, 16, 3, 38)
    # Cross landing and the upper return behind the plate girder.
    b('iron', 65, 39, 51, 44, 10, 5)
    for i in range(14):
        b('lead', 88, 37-2*i, 56+i*68/14, 20, 2, 68/14)
    b('iron', 88, 11, 116, 20, 27, 8, -63)


def station(m, end=None):
    # At the hall end the far column stands over a separate kerb and road.
    # Leave a single slab of overlap for the shoe and the edge of the square.
    surfaces.paving(m, margin=12 if end == 'hall' else 24)
    track(m, True, {'hall': (70, 192), None: (-96, 192), 'steps': (-96, 84)}[end])
    canopy(m, 28 + {'hall': 96, None: 0, 'steps': -96}[end])
    if end != 'steps':
        # Keep the pier and its knee braces within the centre two cells.
        b = m.box
        b('granite', 74, 2, -16, 20, 20, 5)
        b('iron', 77, 5, -11, 14, 14, 85)
        for u in (76, 89):
            b('lead', u, 4, -11, 3, 16, 84)
            for z in range(-6, 66, 8):
                b('slate', u+1, 3, z, 1, 1, 1)
        for z in (-10, 58, 66):
            b('lead', 75, 3, z, 18, 18, 3)
        for u, run in ((77, -11), (91, 16)):
            m.prism('iron', ((u, 10), (u, 14), (u+run, 14), (u+run, 10)), 42, 6, 26)
    if end == 'hall':
        # The far column of the run. The module edge leaves one cell column
        # (32 px across), just wide enough for a braced column.
        column(m, -3, 3)
    if end == 'steps':
        stairs(m)
