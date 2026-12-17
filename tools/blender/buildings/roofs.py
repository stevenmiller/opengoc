# SPDX-License-Identifier: GPL-3.0-or-later
"""Stack caps. Coordinates are measured from the top of the last wall."""


def patch(m, x, y, z, w, d):
    # A lapped sheet over a dark bed of pitch, pinned down at each corner.
    m.box('tar', x, y, z, w, d, 0.52)
    m.box('lead', x+1, y+1, z+0.52, w-2, d-2, 0.18)
    for u in (x+2, x+w-3):
        for v in (y+2, y+d-3):
            m.box('zinc', u, v, z+0.7, 1, 1, 0.32)


def stack(m, x, y, z, height=14):
    """A flashed chimney with two pots, kept well inside the roof cut."""
    m.box('lead', x-2, y-2, z, 16, 12, 2)
    m.box('clay', x, y, z+1, 12, 8, height-1)
    m.box('sand', x-1, y-1, z+height, 14, 10, 2)
    for u in (x+1, x+7):
        m.box('rust', u, y+2, z+height+2, 4, 4, 4)
        m.box('iron', u+0.5, y+2.5, z+height+6, 3, 3, 0.35)


def skylight(m, x, y, z, width, depth):
    b = m.box
    b('iron', x, y, z, width, depth, 4)
    b('sky', x+1, y+1, z+4, width-2, depth-2, 1, 5)
    for i in range(0, width, 5):
        b('zinc', x+i, y, z+5, 1, depth, 0.8, 5)
    b('iron', x, y+depth-1, z+4, width, 1, 6)


def deck(m):
    m.box(('slate', 'joint', 'lead', 'granite')[m.variant], 0, 0, 0, 96, 96, 3)
    for face in (m.front, m.side):
        face('iron', 0, 0, 96, 1, 1)
        face(('sand', 'cream', 'zinc', 'wheat')[m.variant], 0, 1, 96, 2, 1.5)


def pitched(m):
    deck(m)
    b = m.box
    tile, lap = (('tile', 'clay'), ('slate', 'zinc'), ('ochre', 'buff'), ('enamel', 'slate'))[m.variant]
    # Low double pitch with a raised ridge, a toothed end wall and flashing.
    for y in range(0, 96, 4):
        rise = min(y, 96-y) / 2
        slope = 2 if y < 48 else -2
        b('rust', 0, y, 3, 96, 4, rise+1, slope)
        b(tile, 0, y, rise+4, 96, 4, 1, slope)
        b(lap, 0, y, rise+5, 96, 0.8, 0.45)
        for x in range((y//4 % 2)*3, 96, 6):
            b('rust', x, y, rise+5, 0.48, 4, 0.45, slope)
        b('sand', 94, y, rise+4, 2, 4, 2, slope)
    b(tile, 0, 46, 28, 96, 4, 2)
    if m.variant:
        stack(m, (0, 65, 41, 20)[m.variant], 35, 18, 12)
    for x in ((22, 66), (17, 36), (16, 64), (40, 59))[m.variant]:
        b('iron', x, 16, 13, 15, 19, 1, 9.5)
        b('sky', x+1, 17, 14.5, 13, 17, 0.5, 8.5)
        b('zinc', x+7, 17, 15, 1, 17, 0.5, 8.5)


def mansard(m):
    deck(m)
    b = m.box
    v = m.variant
    courses = (('lead', 'slate'), ('rust', 'clay'), ('smoke', 'slate'), ('lead', 'enamel'))[v]
    hood = ('enamel', 'lead', 'rust', 'zinc')[v]
    for i in range(10):
        d = 2*i
        b(courses[i % 2], d, d, 3+d, 96-2*d, 96-2*d, 2)
    if v == 0:
        patch(m, 36, 26, 23, 14, 24)
    elif v == 1:
        skylight(m, 31, 28, 23, 31, 26)
    elif v == 2:
        stack(m, 56, 33, 23, 9)
        skylight(m, 25, 32, 23, 16, 33)
    else:
        stack(m, 32, 43, 23, 10)
        stack(m, 58, 43, 23, 10)
    for i in range(22, 76, 7):
        b('zinc', i, 19, 23, 0.75, 58, 0.4)
    for face in (m.front, m.side):
        for x in ((21, 61), (17, 41, 65), (29, 56), (39,))[v]:
            # Recessed dormer with a copper hood.
            if face == m.front:
                b('iron', x, 3, 6, 14, 14, 12)
                b('sky', x+2, 2.5, 7, 10, 1, 9)
                b('cream', x+6, 2, 7, 1, 1, 9)
                b(hood, x-1, 1, 18, 16, 16, 2)
            else:
                b('iron', 79, x, 6, 14, 14, 12)
                b('sky', 92.5, x+2, 7, 1, 10, 9)
                b('cream', 93, x+6, 7, 1, 1, 9)
                b(hood, 79, x-1, 18, 16, 16, 2)


def tar(m, glazed=True):
    deck(m)
    b = m.box
    patch(m, 13, 68, 3, 17, 14)
    patch(m, 70, 7, 3, 20, 13)
    for x in range(6, 96, 9):
        b('lead', x, 2, 3, 0.8, 92, 0.45)
    for x, y, w, d in ((0, 0, 96, 3), (93, 3, 3, 93), (0, 3, 3, 93), (3, 93, 90, 3)):
        b(('rust', 'stone', 'iron', 'clay')[m.variant], x, y, 3, w, d, 7)
        b(('cream', 'lead', 'zinc', 'sand')[m.variant], x, y, 10, w, d, 1)
    if not glazed:
        return
    if m.variant == 0:
        for x in (22, 56):
            skylight(m, x, 23, 3, 21, 41)
    elif m.variant == 1:
        skylight(m, 18, 21, 3, 41, 31)
        stack(m, 69, 47, 3, 22)
    elif m.variant == 2:
        for y in (19, 47):
            skylight(m, 32, y, 3, 46, 18)
        stack(m, 12, 27, 3, 15)
    else:
        skylight(m, 39, 25, 3, 16, 42)
        for x in (16, 68):
            stack(m, x, 38, 3, 20)


def cutaway(m):
    # The upper cut shows an open floor, not a roof. Keep the dividing walls
    # low so that each cut fits both the tall and the street-level masks.
    deck(m)
    for i in range(0, 96, 4):
        m.box('oak' if i % 12 else 'buff', i, 0, 3, 3.65, 96, 1)
    for x, y, w, d in ((0, 0, 3, 96), (3, 93, 93, 3), (3, 46, 26, 3),
                       (43, 46, 53, 3), (58, 49, 3, 23), (58, 84, 3, 9)):
        m.box('sand', x, y, 4, w, d, 10)
        m.box('cream', x, y, 14, w, d, 1)
    for i in range(8):
        m.box('oak', 5, 56+4*i, 4, 17, 4, 1.45*i+1)
    for face in (m.front, m.side):
        face('clay', 0, 3, 96, 5, 1)
        face('sand', 0, 8, 96, 1, 1.4)
