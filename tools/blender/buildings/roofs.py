# SPDX-License-Identifier: GPL-3.0-or-later
"""Stack caps. Coordinates are measured from the top of the last wall."""
from math import cos, sin, tau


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


def round_flue(m, x, y, z, height, metal=False):
    """A dark bore below a rolled rim, or a capped pipe with a zinc collar."""
    for i in range(12):
        a, b = tau*i/12, tau*(i+1)/12

        def band(ink, level, radius, thick, inner=0.1):
            points = tuple((x+r*cos(t), y+r*sin(t)) for r, t in
                           ((radius, a), (radius, b), (inner, b), (inner, a)))
            m.prism(ink, points, z+level, thick)

        if metal:
            band('lead', 0, 4, height)
            for level in (2, height/2, height-4):
                band('zinc', level, 4.6, 1.4)
            band('iron', height, 3, 3)
            band('zinc', height+3, 6, 1.5)
        else:
            band('clay', 0, 3.6, height)
            band('rust', 0, 4.5, 2)
            band('iron', height, 3, .3)
            band('ochre', height-1, 4.3, 2, 2.8)


def party_stack(m, choice):
    """Terraced roofs: stay inside the existing flashing and skyline."""
    box = m.box
    if choice == 0:
        # Broad original dressing, also the palette swatch.
        box('rust', 2, 33, 131, 22, 23, 49)
        for z in (157, 172, 179):
            box('sand', 1, 32, z, 24, 25, 2)
        for x in (5, 15):
            box('clay', x, 39, 181, 6, 6, 6)
            box('iron', x+1, 40, 187, 4, 4, .4)
        return
    # Width, depth, cap level, brick and flue heights. The pipe rises
    # from a low brick curb, clear of the slope even on the slate roofs.
    width, depth, cap, brick, flues = {
        1: (12, 13, 180, 'clay', (0,)),
        2: (20, 12, 171, 'rust', (12, 12)),
        3: (14, 14, 150, 'joint', ()),
        4: (22, 16, 163, 'clay', (0, 0)),
        5: (14, 16, 166, 'buff', (14,)),
        6: (13, 12, 174, 'rust', (9,)),
        7: (21, 14, 167, 'buff', (15, 10)),
    }[choice]
    x, y = 13-width/2, 44-depth/2
    box(brick, x, y, 131, width, depth, cap-131)
    for level in range(144, cap-3, 9):
        box('joint', x-.3, y-.3, level, width+.6, depth+.6, .9)
    box('lead', x-.6, y-.6, cap-2, width+1.2, depth+1.2, 2)
    box('sand', x-1, y-1, cap, width+2, depth+2, 2)
    if not flues:
        round_flue(m, 13, 44, cap+2, 25, metal=True)
    for i, height in enumerate(flues):
        centre = 13 if len(flues) == 1 else 8+10*i
        if height:
            round_flue(m, centre, 44, cap+2, height)
        else:
            box('iron', centre-3, 41, cap+2, 6, 6, .35)


def skylight(m, x, y, z, width, depth):
    b = m.box
    b('iron', x, y, z, width, depth, 4)
    b('sky', x+1, y+1, z+4, width-2, depth-2, 1, 5)
    for i in range(0, width, 5):
        b('zinc', x+i, y, z+5, 1, depth, 0.8, 5)
    b('iron', x, y+depth-1, z+4, width, 1, 6)


def hatch(m, x, y, z):
    # Open scuttle with a hinged lid, two battens and the top of a ladder.
    b = m.box
    b('lead', x, y, z, 17, 15, 3)
    b('iron', x+1, y+1, z+3, 15, 13, 0.3)
    b('zinc', x, y+13, z+3, 17, 5, 1, 11)
    for u in (x+2, x+13):
        b('lead', u, y+12.5, z+3, 2, 5, 1, 11)
    for u in (x+4, x+12):
        b('wheat', u, y+8, z+3, 1, 1, 7)
    for h in (5, 8):
        b('sand', x+4, y+7.5, z+h, 9, 1, 1)


def vent(m, x, y, z, h=14):
    # Flashed pipe and a broad rain cap, with daylight under the lip.
    b = m.box
    b('lead', x-4, y-4, z, 8, 8, 1)
    b('zinc', x-1.5, y-1.5, z+1, 3, 3, h-1)
    b('iron', x-2, y-2, z+h, 4, 4, 2)
    b('stone', x-3, y-3, z+h+2, 6, 6, 1.3)


def tank(m, x, y, z):
    """Wood-stave cistern. Leave sky between the legs of the trestle."""
    b = m.box
    for u in (x-8, x+6):
        for v in (y-8, y+6):
            b('stone', u-1, v-1, z, 4, 4, 2)
            b('iron', u, v, z+2, 2, 2, 13)
    for h, rise in ((2, 11), (13, -11)):
        m.prism('lead', ((x-7, y-8), (x-7, y-9), (x+7, y-9), (x+7, y-8)), z+h, 1.5, rise)
        b('lead', x+7, y-7, z+h, 1.5, 14, 1.5, rise)
    b('iron', x-10, y-10, z+14, 20, 20, 2)
    # Wedge-shaped boards and hoops. The last course slopes inward to a cap.
    for i in range(20):
        a, c = tau*i/20, tau*(i+1)/20

        def course(ink, h, outer, inner, thick, rise=0):
            corners = ((x+r*cos(t), y+r*sin(t)) for r, t in
                       ((outer, a), (outer, c), (inner, c), (inner, a)))
            m.prism(ink, tuple(corners), z+h, thick, rise)

        course(('oak', 'ochre', 'wheat', 'ochre', 'buff')[i % 5], 16, 12, 10, 19)
        for h in (17, 26, 33):
            course('iron', h, 12.5, 11.5, 1.3)
        course('lead', 35, 13.5, 1, 1.6, 6)
    b('zinc', x-1.5, y-1.5, z+41, 3, 3, 3)
    for v in (y-3, y+3):
        b('iron', x+12, v, z, 1, 1, 37)
    for h in range(3, 37, 4):
        b('zinc', x+12, y-3, z+h, 1.5, 7, 1)


def billboard(m):
    # The legs sit on weighted sleepers; the braces fall away behind the board.
    b = m.box
    for x in (26, 50, 74):
        b('oak', x-2, 17, 2, 5, 22, 2)
        b('iron', x, 20, 4, 2, 2, 29)
        b('lead', x, 22, 29, 2, 15, 2, -25)
    b('iron', 20, 17, 12, 62, 3, 22)
    b('tile', 21, 16, 13, 60, 1, 20)
    for z in (14, 31):
        b('wheat', 22, 15, z, 58, 1, 1)
    letters = {'H': (5, 5, 7, 5, 5), 'O': (7, 5, 5, 5, 7), 'T': (7, 2, 2, 2, 2),
               'E': (7, 4, 6, 4, 7), 'L': (4, 4, 4, 4, 7)}
    for i, letter in enumerate('HOTEL'):
        for j, row in enumerate(letters[letter]):
            for k in range(3):
                if row & (4 >> k):
                    b('cream', 26+10.5*i+2.6*k, 14.8, 27-2.6*j, 2.6, 1.2, 2.6)


def coop(m, x, y, z):
    # A raised box of pigeon holes with landing ledges and a shed roof.
    b = m.box
    for u in (x, x+27):
        for v in (y, y+11):
            b('oak', u, v, z, 2, 2, 5)
    b('wheat', x, y, z+5, 29, 13, 16, -2.3)
    for h in (6, 13):
        b('oak', x-1, y-4, z+h, 31, 5, 1)
        for u in range(4):
            b('iron', x+2+7*u, y-0.5, z+h+1, 4, 1, 4.5)
    for h in (9, 13, 17):
        b('oak', x+29, y, z+h, 0.5, 13, 1)
    b('lead', x-2, y-2, z+21, 33, 17, 2, -3)
    for u, ink in ((6, 'cream'), (20, 'slate')):
        b(ink, x+u, y-3, z+14, 4, 2, 2)
        b(ink, x+u, y-4, z+16, 2, 2, 2)


def laundry(m):
    # The line sags between the posts. Break the hems with hanging sleeves
    # and a pair of trouser legs so the wash reads at street size.
    b = m.box
    for y in (10, 62):
        b('stone', 62, y-2, 3, 6, 6, 2)
        b('oak', 64, y, 5, 2, 2, 23)
    b('iron', 64, 11, 26, 1, 26, 1, -3)
    b('iron', 64, 37, 23, 1, 26, 1, 3)
    for y, width, h, ink in ((15, 9, 13, 'cream'), (28, 8, 6, 'smoke'),
                             (38, 10, 14, 'linen'), (52, 7, 10, 'cream')):
        top = 24 + abs(y+width/2-37)*3/26
        b(ink, 64, y, top-h, 1, width, h)
        if ink == 'smoke':
            for v in (y, y+5):
                b(ink, 64, v, top-h-9, 1, 3, 9)
        elif ink == 'cream':
            b(ink, 64, y-2, top-5, 1, width+4, 4)
        for v in (y+1, y+width-2):
            b('wheat', 64, v, top-1, 1.5, 1, 2)


def bulkhead(m, x, y, z, brick='rust'):
    """Stair head with a flashed shed cap, steel door, transom and side grille."""
    b = m.box
    b('lead', x-1, y-1, z, 23, 25, 1.5)
    b(brick, x, y, z+1, 21, 23, 20, 3)
    for h in range(4, 21, 4):
        b('clay', x, y-.2, z+h, 21, .4, .55)
        b('clay', x+20.8, y, z+h, .4, 23, .55)
    b('iron', x+4, y-.7, z+1, 12, 1, 18)
    b('enamel', x+5, y-1, z+1, 10, 1, 15)
    b('sky', x+5, y-1, z+17, 10, 1, 2)
    b('brass', x+12, y-1.4, z+8, 2, 1, 1)
    b('stone', x+3, y-3, z+1, 14, 3, 1)
    b('iron', x+21, y+9, z+11, .5, 9, 7)
    for h in (12, 14, 16):
        b('zinc', x+21, y+9, z+h, 1, 9, .7)
    b('iron', x-1, y-2, z+20, 23, 26, 1.5, 3)
    b('zinc', x-1, y-2, z+21.5, 23, 26, 1, 3)


def factory_fittings(m):
    if m.variant < 4:
        if m.variant == 1:
            skylight(m, 16, 18, 2, 16, 32)
        elif m.variant == 2:
            skylight(m, 45, 18, 2, 36, 32)
        stack(m, (0, 69, 18, 58)[m.variant], 55, 2, 22)
    elif m.variant == 4:
        tank(m, 53, 34, 2)
        skylight(m, 16, 18, 2, 16, 28)
        bulkhead(m, 67, 48, 2)
    elif m.variant == 5:
        billboard(m)
        bulkhead(m, 22, 43, 2)
        stack(m, 63, 52, 2, 18)
    elif m.variant == 6:
        coop(m, 19, 31, 2)
        bulkhead(m, 54, 53, 2, 'clay')
    else:
        skylight(m, 42, 16, 2, 16, 25)
        bulkhead(m, 16, 44, 2)
        for x in (55, 66):
            vent(m, x, 52, 2, 20)


def deck(m):
    m.box(('slate', 'joint', 'lead', 'granite')[m.variant % 4], 0, 0, 0, 96, 96, 3)
    for face in (m.front, m.side):
        face('iron', 0, 0, 96, 1, 1)
        face(('sand', 'cream', 'zinc', 'wheat')[m.variant % 4], 0, 1, 96, 2, 1.5)


def pitched(m, street=False):
    deck(m)
    b = m.box
    tile, lap = (('tile', 'clay'), ('slate', 'zinc'), ('ochre', 'buff'), ('enamel', 'slate'),
                 ('lead', 'slate'), ('clay', 'rust'), ('granite', 'joint'), ('slate', 'lead'))[m.variant]
    # Keep the back slope visible and the ridge inside the first
    # available strip at x=48. The camera falls half a pixel per unit.
    pitch = 3/8 if street else 1/2
    for y in range(0, 96, 4):
        rise = min(y, 96-y) * pitch
        slope = 4*pitch if y < 48 else -4*pitch
        b('rust', 0, y, 3, 96, 4, rise+1, slope)
        b(tile, 0, y, rise+4, 96, 4, 1, slope)
        b(lap, 0, y, rise+5, 96, 0.8, 0.45)
        for x in range((y//4 % 2)*3, 96, 6):
            b('rust', x, y, rise+5, 0.48, 4, 0.45, slope)
        b('sand', 94, y, rise+4, 2, 4, 2, slope)
    b(tile, 0, 46, 4+48*pitch, 96, 4, 1 if street else 2)
    stacks = ((), (65,), (41,), (20,), (29, 63), (), (52,), (32, 52))
    lights = ((), (), (16, 64), (40,), (), (39,), (), ())
    for x in stacks[m.variant]:
        stack(m, x, 35, 10+16*pitch, 12)
    if m.variant == 5:
        for x in (34, 58):
            vent(m, x, 41, 18)
    elif m.variant == 6:
        vent(m, 72, 32, 14)
    for x in lights[m.variant]:
        z = 5+16*pitch
        b('iron', x, 16, z, 15, 19, 1, 19*pitch)
        b('sky', x+1, 17, z+1.5, 13, 17, 0.5, 17*pitch)
        b('zinc', x+7, 17, z+2, 1, 17, 0.5, 17*pitch)


def parapet(m, v):
    # Keep the two rear edges at the height of the first course of slate.
    # The row house's open chimney cut follows this exact skyline.
    b = m.box
    b('lead', 0, 0, 3, 96, 96, 2)
    b(('slate', 'joint', 'granite', 'lead')[v-4], 3, 3, 5, 90, 90, .35)
    for x in range(8, 92, 11):
        b('lead', x, 3, 5.35, .65, 90, .3)
    for face in (m.front, m.side):
        face('iron', 0, 2, 96, 1, 1.5)
        face('sand', 0, 3, 96, 2, 1.7)
    for x, y, w, d in ((2, 2, 92, 3), (91, 5, 3, 89)):
        b('rust', x, y, 5, w, d, 2)
        b('stone', x+1, y+1, 7, w-2, d-2, 1)
    if v == 4:
        bulkhead(m, 31, 37, 5)
        vent(m, 52, 17, 5)
    elif v == 5:
        bulkhead(m, 58, 31, 5, 'clay')
        for x in (23, 41):
            stack(m, x, 20, 5, 13)
        patch(m, 30, 50, 5, 17, 24)
    elif v == 6:
        bulkhead(m, 39, 21, 5, 'stone')
        skylight(m, 58, 52, 5, 21, 16)
    else:
        bulkhead(m, 52, 43, 5)
        hatch(m, 24, 29, 5)
        for x in (56, 70):
            vent(m, x, 21, 5, 17)


def mansard(m, choice=None, swatch=False):
    deck(m)
    b = m.box
    v = m.variant if choice is None else choice
    if v >= 4:
        parapet(m, v)
        return
    courses = (('lead', 'slate'), ('rust', 'clay'), ('smoke', 'slate'), ('lead', 'enamel'))[v]
    hood = ('enamel', 'lead', 'rust', 'zinc')[v]
    for i in range(10):
        d = 2*i
        b(courses[i % 2], d, d, 3+d, 96-2*d, 96-2*d, 2)
    if v == 0:
        if swatch:
            patch(m, 36, 26, 23, 14, 24)
        else:
            hatch(m, 39, 29, 23)
    elif v == 1:
        skylight(m, 31, 28, 23, 31, 26)
    elif v == 2:
        stack(m, 56, 33, 23, 9)
    elif v == 3:
        stack(m, 39 if choice is not None else 32, 43, 23, 10)
        stack(m, 58, 43, 23, 10)
    for i in range(22, 76, 7):
        b('zinc', i, 19, 23, 0.75, 58, 0.4)
    if not swatch and v not in (1, 3):
        return
    dormers = ((21, 61), (17, 41, 65), (29, 56), (39,))
    for face in (m.front, m.side):
        for x in dormers[v]:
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
        b(('rust', 'stone', 'iron', 'clay')[m.variant % 4], x, y, 3, w, d, 7)
        b(('cream', 'lead', 'zinc', 'sand')[m.variant % 4], x, y, 10, w, d, 1)
    # The plain cap also repeats on large buildings and under towers.
    if not glazed or m.variant == 0:
        return
    if m.variant == 1:
        if not m.swatch:
            bulkhead(m, 31, 54, 3)
        stack(m, 69, 47, 3, 22)
    elif m.variant == 2:
        skylight(m, 32, 47, 3, 46, 18)
        stack(m, 12, 27, 3, 15)
    elif m.variant == 3:
        for x in (16, 68):
            stack(m, x, 38, 3, 20)
    elif m.variant == 4:
        tank(m, 54, 33, 3)
        bulkhead(m, 21, 39, 3)
        vent(m, 69, 60, 3)
    elif m.variant == 5:
        bulkhead(m, 38, 15, 3, 'clay')
        skylight(m, 42, 43, 3, 31, 20)
        vent(m, 23, 51, 3)
    elif m.variant == 6:
        laundry(m)
        bulkhead(m, 24, 26, 3, 'stone')
        stack(m, 42, 60, 3, 15)
    else:
        coop(m, 30, 37, 3)
        bulkhead(m, 57, 11, 3)
        stack(m, 70, 42, 3, 20)


def cutaway(m, ground=False):
    # The upper cut shows an open floor, not a roof. Keep the dividing walls
    # low so that each cut fits both the tall and the street-level masks.
    deck(m)
    # The ground-level cut crops most of the two far walls. Inset their
    # inside faces to leave an unbroken course even in the shallowest cut.
    m.box('granite', 0, 0, 3, 96, 96, 1)
    for i in range(0, 90, 5):
        m.box('ochre' if i % 15 else 'oak', i+4, 3, 4, 4.6, 89, .8)
    rim = 20 if ground else 11
    for x, y, w, d in ((0, 0, rim, 96), (rim, 96-rim, 96-rim, rim), (rim, 44, 39-rim, 4),
                       (53, 44, 43, 4), (57, 48, 4, 15), (57, 73, 4, 23-rim)):
        m.box('slate', x, y, 4, w, d, 7)
        m.box('zinc', x, y, 11, w, d, 1)
    # A flight across the back room. Contrast each tread with the riser;
    # an uninterrupted stringer used to read as a triangular wall.
    for i in range(7):
        x, y, z = 22+5*i, 72-rim, 14-i*1.5
        m.box('iron', x, y, 4, 5, 19, z-4)
        m.box('wheat', x, y, z, 5.5, 19, 1)
        if i % 2 == 0:
            m.box('iron', x, y, z+1, 1.5, 1.5, 6)
            m.box('brass', x, y, z+7, 1.5, 1.5, 1)
    for face in (m.front, m.side):
        face('slate', 0, 3, 96, 6, 1)
        face('zinc', 0, 9, 96, 1, 1.4)
