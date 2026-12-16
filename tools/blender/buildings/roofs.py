# SPDX-License-Identifier: GPL-3.0-or-later
"""Stack caps. Coordinates are measured from the top of the last wall."""


def patch(m, x, y, z, w, d):
    # A lapped sheet over a dark bed of pitch, pinned down at each corner.
    m.box('tar', x, y, z, w, d, 0.52)
    m.box('lead', x+1, y+1, z+0.52, w-2, d-2, 0.18)
    for u in (x+2, x+w-3):
        for v in (y+2, y+d-3):
            m.box('zinc', u, v, z+0.7, 1, 1, 0.32)


def deck(m):
    m.box('slate', 0, 0, 0, 96, 96, 3)
    for face in (m.front, m.side):
        face('iron', 0, 0, 96, 1, 1)
        face('sand', 0, 1, 96, 2, 1.5)


def pitched(m):
    deck(m)
    b = m.box
    # Low double pitch with a raised ridge, a toothed end wall and flashing.
    for y in range(0, 96, 4):
        rise = min(y, 96-y) / 2
        slope = 2 if y < 48 else -2
        b('rust', 0, y, 3, 96, 4, rise+1, slope)
        b('tile', 0, y, rise+4, 96, 4, 1, slope)
        b('clay', 0, y, rise+5, 96, 0.8, 0.45)
        for x in range((y//4 % 2)*3, 96, 6):
            b('rust', x, y, rise+5, 0.48, 4, 0.45, slope)
        b('sand', 94, y, rise+4, 2, 4, 2, slope)
    b('tile', 0, 46, 28, 96, 4, 2)
    for x in (22, 66):
        b('iron', x, 16, 13, 15, 19, 1, 9.5)
        b('sky', x+1, 17, 14.5, 13, 17, 0.5, 8.5)
        b('zinc', x+7, 17, 15, 1, 17, 0.5, 8.5)


def mansard(m):
    deck(m)
    b = m.box
    for i in range(10):
        d = 2*i
        b('slate' if i % 2 else 'lead', d, d, 3+d, 96-2*d, 96-2*d, 2)
    patch(m, 36, 26, 23, 14, 24)
    for i in range(22, 76, 7):
        b('zinc', i, 19, 23, 0.75, 58, 0.4)
    for face in (m.front, m.side):
        for x in (21, 61):
            # Recessed dormer with a copper hood.
            if face == m.front:
                b('iron', x, 3, 6, 14, 14, 12)
                b('sky', x+2, 2.5, 7, 10, 1, 9)
                b('cream', x+6, 2, 7, 1, 1, 9)
                b('enamel', x-1, 1, 18, 16, 16, 2)
            else:
                b('iron', 79, x, 6, 14, 14, 12)
                b('sky', 92.5, x+2, 7, 1, 10, 9)
                b('cream', 93, x+6, 7, 1, 1, 9)
                b('enamel', 79, x-1, 18, 16, 16, 2)


def tar(m, glazed=True):
    deck(m)
    b = m.box
    patch(m, 13, 68, 3, 17, 14)
    patch(m, 70, 7, 3, 20, 13)
    for x in range(6, 96, 9):
        b('lead', x, 2, 3, 0.8, 92, 0.45)
    for x, y, w, d in ((0, 0, 96, 3), (93, 3, 3, 93), (0, 3, 3, 93), (3, 93, 90, 3)):
        b('rust', x, y, 3, w, d, 7)
        b('cream', x, y, 10, w, d, 1)
    if not glazed:
        return
    for x in (22, 56):
        b('iron', x, 23, 3, 21, 41, 4)
        b('sky', x+1, 24, 7, 19, 39, 1, 5)
        for i in range(0, 21, 5):
            b('zinc', x+i, 23, 8, 1, 41, 0.8, 5)
        b('iron', x, 63, 7, 21, 1, 6)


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
