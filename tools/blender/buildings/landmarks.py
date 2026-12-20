# SPDX-License-Identifier: GPL-3.0-or-later
"""Joined landmark models for the two overhead scales, built from the street modules.

One 288-unit square spans the nine inner cells. Model on the street axes,
then undo the street camera's diagonal at the end. This also rotates gables,
awnings, prism faces and other geometry that is not a rectangular box.
"""
from . import render as street, roofs, station, surfaces


def part(m, build, x, y, w, d, z=0, height=.36, turn=False):
    """Fit a 96-unit street module to a bay, keeping its roof fittings."""
    sub = street.Module()
    build(sub)
    start = len(m.vertices)
    for a, b, c in sub.vertices:
        u, v = 48 + (a-b)*street.SCALE/2, 48 + (a+b)*street.SCALE/2
        if turn:
            u, v = 96-v, u
        u, v = x + u*w/96, y + v*d/96
        m.vertices.append(((u+v-96)/street.SCALE, (v-u)/street.SCALE, z/street.RISE + c*height))
    m.faces.extend(tuple(start+i for i in face) for face in sub.faces)
    m.inks.extend(sub.inks)


def deck(m, x, y, w, d, top, ink='lead', rim='cream'):
    m.box(ink, x, y, 0, w, d, top)
    for u in (x, x+w-5):
        m.box(rim, u, y, top, 5, d, 6)
    for v in (y, y+d-5):
        m.box(rim, x, v, top, w, 5, 6)


def glass(m, x, y, w, d, top):
    m.box('iron', x-3, y-3, top, w+6, d+6, 4)
    m.box('sky', x, y, top+4, w, d, 2, 8)
    for u in range(0, w, 17):
        m.box('zinc', x+u, y, top+6, 3, d, 1, 8)
    m.box('chalk', x, y+d-3, top+13, w, 3, 2)


def stack(m, x, y, r=13, z=10):
    # Tall brick flue, banded cap, hollow bore. The off-centre shadow is
    # important: a stack seen from directly above is otherwise just a ring.
    for ink, radius, lift, h in [('rust', r, 0, 53), ('cream', r+2, 53, 5),
                                  ('clay', r+1, 58, 8), ('iron', r-4, 66, 1)]:
        surfaces.disc(m, ink, x, y, radius, z+lift, h)


def merchant(m, key):
    if key == 31:
        part(m, street.shop, 13, 13, 262, 262, height=.2)
        deck(m, 8, 8, 272, 272, 28, 'slate')
        for x in (32, 159):
            for y in (96, 183):
                glass(m, x, y, 96, 62, 28)
    elif key == 67:
        part(m, street.bank, 16, 16, 256, 256, height=.26)
        deck(m, 14, 14, 260, 260, 32, 'sand', 'stone')
        part(m, street.hall_roof, 64, 89, 160, 160, 30)
        for x in (26, 230):
            glass(m, x, 96, 28, 132, 32)
    elif key == 68:
        # U-shaped court, mansard wings and a raised central penthouse.
        for x in (14, 198):
            part(m, roofs.mansard, x, 18, 76, 254, 20)
        part(m, roofs.mansard, 18, 180, 252, 90, 36)
        part(m, street.lantern, 106, 186, 76, 76, 44)
        deck(m, 78, 28, 132, 69, 12, 'slate')
    else:
        part(m, roofs.mansard, 8, 101, 272, 86, 18)


def shed(m, x, y, w, d, ink='tile'):
    part(m, street.warehouse, x, y, w, d, height=.16)
    m.box(ink, x-2, y-2, 13, w+4, d/2+2, 4, 19)
    m.box('lead' if ink == 'zinc' else 'shade_tile', x-2, y+d/2, 32, w+4, d/2+2, 4, -19)
    m.box('sand', x-2, y+d/2-2, 36, w+4, 4, 2)
    for u in range(x+12, x+w-10, 38):
        m.box('sky', u, y+6, 20, 21, d/3, 2, 12)


def shipyard(m):
    # Basin opens north; rotate the whole model when the river is south.
    shed(m, 9, 9, 270, 67)
    shed(m, 9, 97, 77, 128, 'zinc')
    for x in (99, 183):
        m.box('water', x, 94, 1, 67, 200, 2)
        for u in (x+4, x+57):
            m.box('oak', u, 94, 3, 7, 194, 4)
            m.box('zinc', u, 94, 7, 3, 194, 2)
        for y in range(104, 270, 22):
            m.box('wheat', x+6, y, 4, 54, 6, 2)
    # Tapered hull in one slip, exposed ribs in the other.
    for i in range(21):
        r = min(23, 9+i*4, 3+(20-i)*3)
        m.box('wine', 132-r, 109+8*i, 8, 2*r, 8, 7)
        m.box('sand', 136-r, 109+8*i, 15, 2*r-8, 8, 2)
    m.box('cream', 118, 136, 17, 28, 46, 9)
    stack(m, 132, 158, 9, 26)
    for x, y, s in ((48, 242, 1), (267, 144, -1)):
        surfaces.disc(m, 'slate', x, y, 20, 0, 36)
        m.box('brass', x-14, y-17, 36, 28, 34, 14)
        for v in (-8, 6):
            m.box('brass', min(x, x+s*91), y+v, 50, 92, 5, 4)
        for j in range(6):
            m.box('wheat', x+16*j*s, y-7, 54, 4, 16, 3)


def works(m, key):
    if key == 124:
        shipyard(m)
        return
    if key == 152:
        for j in range(3):
            shed(m, 10, 10+94*j, 268, 73, 'tile' if j != 1 else 'zinc')
        return
    if key == 142:
        part(m, roofs.tar, 10, 9, 268, 146, 13)
        part(m, street.spire, 74, 132, 140, 140, 15, .55)
        for x in (42, 242):
            stack(m, x, 223, 9, 0)
        return
    if key == 139:
        for y in (18, 109, 200):
            shed(m, 12, y, 264, 67, 'zinc')
        return
    # One assembly per industrial business. Vary bay count, secondary
    # shed, heat plant and stockyard, never individual tiles of the roof.
    part(m, street.mill, 10, 68, 266, 209, height=.17)
    bays = 3 + key % 4
    w = 198 if key % 3 else 169
    for j in range(bays):
        pitch = 204 / bays
        y = 70 + pitch*j
        m.box(('zinc', 'lead', 'tile')[key%3], 10, y, 15, w, pitch-10, 3, 14)
        m.box('sky', 10, y+pitch-10, 29, w, 10, 2, -14)
        for x in range(24, w, 32):
            m.box('iron', x, y+pitch-10, 31, 2, 10, 1, -14)
    # Ridge ventilation: stagger cupolas and glazing down the works.
    for i in range(1 + (key//3) % 4):
        x = 25 + 37*i
        y = 77 + (key//7 % bays) * pitch
        m.box('iron', x, y, 28, 22, 14, 5)
        m.box('sand', x-2, y-2, 33, 26, 18, 3)
    if key % 2:
        shed(m, 10, 8, 168, 48)
    else:
        deck(m, 10, 8, 176, 47, 15, 'slate', 'zinc')
        glass(m, 24, 19, 146, 24, 15)
    for i in range(1 + key//4 % 3):
        stack(m, 245, 240-51*i, 17, 2)
    if key == 141:
        # Bale store and exposed rows of pale rolls.
        for y in (25, 59, 93):
            for x in (221, 254):
                surfaces.disc(m, 'chalk', x, y, 15, 2, 18)
                surfaces.disc(m, 'oak', x, y, 5, 20, 1)
    elif key == 144:
        # A pair of furnaces with a copper uptake and bridge to the main shed.
        for y in (36, 101):
            m.box('iron', 155, y-13, 37, 78, 26, 5)
            surfaces.disc(m, 'iron', 234, y, 32, 1, 43)
            surfaces.disc(m, 'tile', 234, y, 25, 44, 8)
            surfaces.disc(m, 'brass', 234, y, 16, 52, 1)
    elif key in (118, 126, 136, 137, 149):
        for i in range(5):
            m.box('oak' if i%2 else 'sand', 209, 12+i*17, 1, 61, 14, 7)
    else:
        for y in (34, 90):
            surfaces.disc(m, 'iron', 240, y, 25, 1, 15)
            surfaces.disc(m, 'chalk' if key%2 else 'lead', 240, y, 22, 16, 4)


def public(m, key):
    # The civic hall, courts and institutions share the stone street shell.
    # Keep their footprints distinct even when the map reuses a roof id.
    if key == 10:
        part(m, lambda s: station.track(s, True), 96, 96, 96, 96, height=.28, turn=True)
        for y in (16, 111, 206):
            part(m, lambda s: station.canopy(s, 0), 96, y, 96, 103, height=.28, turn=True)
            for x in (100, 167):
                glass(m, x, y, 20, 69, 46)
        return
    if key == 8:
        works(m, 120)
        for x in (69, 161):
            stack(m, x, 220, 23, 33)
        return
    if key == 13:
        for x in (76, 209):
            for y in (77, 211):
                for r, ink, z in ((65, 'stone', 0), (58, 'slate', 6), (50, 'water', 12)):
                    surfaces.disc(m, ink, x, y, r, z, 6)
                m.box('zinc', x-54, y-3, 18, 108, 7, 2)
        return
    if key == 5:
        deck(m, 89, 8, 110, 272, 23, 'stone')
        for x in (9, 199):
            deck(m, x, 89, 80, 110, 23, 'stone')
        for x in (22, 213):
            glass(m, x, 116, 52, 54, 23)
        for y in (22, 215):
            glass(m, 116, y, 56, 49, 23)
        m.box('cream', 89, 89, 29, 110, 110, 2)
        m.box('enamel', 128, 98, 31, 32, 92, 3)
        m.box('enamel', 98, 128, 32, 92, 32, 3)
        return
    if key == 0:
        part(m, street.civic, 62, 62, 164, 164, height=.43)
        for x in (12, 211):
            part(m, street.corner, x, 30, 65, 222, height=.22)
        for y in (20, 228):
            deck(m, 97, y, 94, 39, 18, 'sand')
        return
    if key == 4:
        for i in range(3):
            shed(m, 12, 12+i*91, 183, 72)
        part(m, street.spire, 197, 169, 83, 104, height=.42)
        for i in range(2):
            deck(m, 210, 14+i*76, 64, 62, 21, 'wine')
        return
    if key == 11:
        part(m, roofs.pitched, 12, 166, 264, 102, 18)
        for x in (12, 209):
            part(m, roofs.pitched, x, 12, 67, 160, 15, turn=True)
        for i in range(6):
            m.box('sand', 98+16*i, 26, 1, 6, 109, 2)
        return
    # Courts, exchange, federal offices, museum, police, baths, post.
    deck(m, 11, 11, 266, 266, 22, ('lead', 'slate', 'zinc')[key%3])
    if key in (1, 6, 9):
        for y in (27, 204):
            glass(m, 33, y, 222, 54, 22)
        if key == 9:
            glass(m, 46, 100, 194, 82, 22)
        else:
            part(m, street.hall_roof if key == 1 else street.lantern, 63, 90, 162, 106, 23)
    elif key in (3, 7):
        for x in (20, 197):
            part(m, roofs.mansard, x, 24, 70, 241, 24)
        part(m, street.spire if key == 3 else street.tower, 87, 147, 114, 116, 24, .26)
        glass(m, 99, 42, 89, 70, 23)
        if key == 7:
            m.box('enamel', 33, 125, 47, 222, 19, 5)
    else:
        for i in range(4):
            glass(m, 34+59*i, 61 if key == 2 else 24, 43, 171, 23)
        if key != 12:
            for x in (52, 144, 236):
                stack(m, x, 42, 11, 22)


def build(group, key):
    m = street.Module()
    m.box('granite', -4, -4, -6, 296, 296, 6)
    if group == 8:
        public(m, key)
    elif group == 7 and key == 0:
        part(m, street.cafe, 99, 99, 90, 90, height=.19)
        deck(m, 99, 99, 90, 90, 24, 'enamel', 'sand')
        glass(m, 113, 112, 60, 27, 24)
        stack(m, 142, 164, 14, 24)
    elif group == 7 and key == 1:
        m.box('grass', 0, 0, 0, 288, 288, 2)
        part(m, street.nave, 24, 120, 235, 48, 4, .19)
        part(m, street.nave, 76, 100, 40, 88, 6, .2, True)
        part(m, street.steeple, 196, 109, 69, 70, 5, .17)
        # The finial is otherwise sub-pixel from directly above.
        m.box('brass', 226, 125, 78, 8, 38, 3)
        m.box('brass', 217, 145, 80, 26, 7, 3)
    elif group == 7:
        for y in (18, 182):
            part(m, roofs.pitched, 15, y, 258, 85, 14)
        part(m, roofs.pitched, 101, 40, 86, 205, 20, turn=True)
    elif key in (31, 67, 68, 103):
        merchant(m, key)
    else:
        works(m, key)
    # One top-down gate covering exactly three tiles, regardless of origin.
    m.vertices = [((a-b)/2**.5 - 96*2**.5/street.SCALE, (a+b)/2**.5 - 96*2**.5/street.SCALE, z)
                  for a, b, z in m.vertices]
    return m
