# SPDX-License-Identifier: GPL-3.0-or-later
"""Street architecture. All floors share the 96-unit corner and the drain at 72.

A style is a building system, not a tenant. In particular an industrial door,
a shop and a residence can sit under the very same run of upper windows.
"""
from random import Random

from .facades import FIRED, SCHEMES, Scheme, brickwork

STYLES = ('classic', 'walkup', 'brownstone', 'foundry', 'deco', 'clapboard')
NATURAL = Scheme(('clay', 'rust', 'buff'), 'sand', 'enamel', 'oak', 'wine', 'linen')


# Street-only linear RGB. The plan view keeps its own metal and glass.
# A dark interior under a weak reflection, not a pane of sky blue.
STREET = {
    'glass': (.026, .019, .013), 'smoke': (.052, .045, .038), 'sky': (.074, .086, .094),
    'iron': (.019, .016, .013), 'enamel': (.018, .085, .039),
    'slate': (.155, .143, .126), 'lead': (.103, .094, .083), 'zinc': (.34, .319, .28),
}


# Pale oil paints for timber, never the masonry of the corresponding scheme.
PAINTS = {
    'siding_white': (.98, .96, .89), 'siding_sage': (.48, .81, .58),
    'siding_blue': (.39, .61, .76), 'siding_straw': (.96, .71, .27),
    'siding_cream': (1, .87, .62), 'siding_mint': (.60, .87, .72),
    'siding_dove': (.52, .68, .78), 'siding_butter': (.95, .78, .43),
}
SIDING = tuple(PAINTS)


def roof_choice(style, scheme, paired=False):
    """One column for both the embedded and free-standing roof models."""
    if style in ('walkup', 'foundry', 'deco'):
        return 4 + scheme % 4  # tar behind a cornice
    if style == 'clapboard':
        return 2 * (scheme % 2)  # plain slate
    # Some grids trade a mansard for a pitched roof on a flip. Neither
    # view should acquire dormers just because the other cannot show them.
    if paired and scheme in (1, 3):
        return scheme - 1
    return scheme


def paint(m):
    scheme = SCHEMES[m.facade] or NATURAL
    if m.style == 'clapboard':
        return scheme._replace(bricks=(SIDING[m.facade],)*3)
    return scheme


def siding(m, face, bottom, height, start=0):
    # Each board leans back into the next. Leave a dark reveal under
    # the projecting lip, wide enough to read at street resolution.
    front = face == m.front
    footprint = ((start, -.92), (96, -.92), (96, 0), (start, 0)) if front else (
        (96, start), (96.92, start), (96.92, 96), (96, 96))
    for z in range(bottom, bottom+height, 4):
        m.prism(SIDING[m.facade], footprint, z, 4, lean=(0, .79) if front else (-.79, 0))
        face('slate', start, z+3, 96-start, 1, .36)
    for x in (0, 91):
        if x >= start:
            face('siding_white', x, bottom, 5, height, 1.75)


def shell(m, height):
    s = paint(m)
    rng = Random(719 + m.facade)
    fired = s.bricks[0] in FIRED
    m.box('stone' if fired else 'mortar', 0, 0, 0, 96, 96, height)
    for face in (m.front, m.side):
        if m.style == 'clapboard':
            siding(m, face, 0, height)
            face('slate', 0, height-5, 96, 2, 1.2)
            face('siding_white', 0, height-3, 96, 3, 2.6)
            continue
        brown = m.style == 'brownstone'
        if fired:
            brickwork(face, height, s.bricks, rng)
        elif m.style == 'deco':
            face(s.bricks[0], 0, 0, 96, height, .4)
        else:
            w, h = (16, 8) if brown else (8, 4)
            for j in range(height//h):
                for x in range(-(j % 2)*w//2, 96, w):
                    u = max(0, x)
                    face(rng.choice((*s.bricks, s.bricks[0], s.bricks[0])), u, j*h,
                         min(x+w, 96)-u-.38, h-.38, .35)
        if m.style == 'deco':
            # Fluted uprights continue past the spandrels.
            for x in (1, 31, 61, 91):
                face(s.stone, x-1, 0, 6, height, 1.8)
                face('coping', x+1, 0, 2, height, 2.6)
            for z, ink in ((height-6, s.frame), (height-3, 'cream')):
                face(ink, 0, z, 96, 2, 1.3)
        elif m.style == 'foundry':
            face(s.frame, 0, height-8, 96, 8, 2)
            face('brass', 0, height-6, 96, 1.4, 2.4)
            for x in (1, 31, 61, 91):
                face(s.frame, x, 0, 4, height, 2.7)
                face('zinc', x, 4, 1.2, height-10, 3)
                for z in (0, height-9):
                    face(s.frame, x-1, z, 6, 4, 3.4)
                    face('brass', x-1, z, 6, 1.3, 3.6)
        elif brown:
            face('mortar', 0, height-7, 96, 6, 1.2)
            for x in range(2, 96, 8):
                face(s.stone, x, height-8, 4, 6, 2.6)
            face('sand', 0, height-4, 96, 3, 3.5)
            face('cream', 0, height-2, 96, 2, 4)
        else:
            for x in range(0, 96, 6):
                face(s.bricks[1], x, height-6, 4, 4, 1.4)
            face(s.bricks[2], 0, height-4, 96, 2, 1.9)
            face(s.stone, 0, height-2, 96, 2, 2.5)
        face(s.stone, 0, 0, 96, 2, 1)


def window(m, face, x, z, w, h):
    s = paint(m)
    style = m.style
    face('iron', x-1, z-1, w+2, h+2, 1.1)
    face('glass', x, z, w, h, 1.2)
    face('smoke', x, z+h*.48, w, h*.52, 1.3)
    # A reflected sky and blinds in different states behind the glazing.
    drop = (x*7 + m.facade*11 + z) % max(2, h//3)
    face('sky', x+1, z+h*.58, w-2, h*.34, 1.4)
    if drop > 2:
        face('linen', x+1, z+h-drop, w-2, drop, 1.5)
    panes = {'walkup': 1, 'brownstone': 2, 'foundry': 4, 'deco': 3, 'clapboard': 2}[style]
    trim = s.frame if style in ('foundry', 'deco') else 'cream'
    for i in range(panes+1):
        face(trim, x+i*(w-1)/panes, z, 1, h, 1.7)
    for t in ((.33, .66) if style == 'foundry' else (.75,) if style == 'deco' else (.5,)):
        face(trim, x, z+h*t, w, 1.5, 1.9)
    face(s.stone, x-1, z-3, w+2, 2.5, 2.7)
    if style == 'walkup':
        # Segmental brick hood and a pale keystone.
        for i in range(3):
            face(s.bricks[1], x-2+2*i, z+h+i, w+4-4*i, 1.5, 2.1+i*.1)
        face(s.stone, x+w/2-1.5, z+h, 3, 4, 2.5)
    elif style == 'brownstone':
        face(s.stone, x-2, z+h, w+4, 3, 2.6)
        face('cream', x-3, z+h+2, w+6, 1.4, 3)
        if h > 20:
            m.gable(s.stone, 'front' if face == m.front else 'side', x-2, z+h+3, w+4, 5, 2)
    elif style == 'clapboard':
        for dx in (-2, w):
            face('siding_white', x+dx, z, 2, h, 1.9)
        for dz in (-3, h):
            face('siding_white', x-3, z+dz, w+6, 3, 2.8)
        for edge in (x-7, x+w+2):
            face(s.frame, edge, z, 5, h, 1.7)
            for dz in range(2, h-1, 4):
                face('iron', edge+.5, z+dz, 4, 1, 1.95)
    elif style == 'deco' and h > 20:
        face(s.frame, x, z-10, w, 7, 1.6)
        for i in range(-2, 3):
            face('brass', x+w/2+i*3-1, z-10, 2, 7-2*abs(i), 2)


# Front lights; the first two bays on the right return stop before the
# shared drain plate. A half-storey repeats the same piers, not half a sash.
BAYS = {
    'walkup': ((7, 14), (27, 14), (54, 14), (74, 14)),
    'brownstone': ((10, 17), (39, 17), (68, 17)),
    'foundry': ((7, 22), (37, 22), (67, 22)),
    'deco': ((8, 20), (38, 20), (68, 20)),
    'clapboard': ((12, 13), (42, 13), (71, 13)),
}


def escape(m):
    # A straight stair seen against the return, sloped rails outside it.
    # Start and end at the same landings in each 64-unit repeat.
    b = m.box
    b('iron', 96, 5, 7, 9, 52, 2)
    for z in (10, 21):
        b('iron', 104, 5, z, 1.4, 52, 1.6)
    for y in range(5, 58, 4):
        b('iron', 104, y, 9, 1, 1, 12)
    for y in (5, 56):
        b('iron', 96, y, 21, 9, 1, 1.6)
    for i in range(16):
        b('iron', 97, 9+2.5*i, 4*i, 7, 2.5, 1.5)
    b('iron', 104, 9, 0, 1.6, 40, 1.6, 64)
    b('iron', 104, 9, 11, 1.6, 32.5, 1.6, 52)
    for i in range(0, 14, 2):
        b('iron', 104, 9+2.5*i, 4*i, 1, 1, 11)


def hood(m, x):
    # Pitched porch cap on two square timber posts with stepped brackets.
    for u in (x-3, x+22):
        m.box('siding_white', u, -8, -13, 3, 3, 55)
        m.box('stone', u-.5, -8.5, -14, 4, 4, 7)
        for i in range(3):
            m.box('siding_white', u-1-i, -8.2, 39+i*2, 5+2*i, 4, 2)
    m.front('siding_white', x-5, 43, 32, 3, 8.5)
    m.box('lead', x-6, -10, 46, 34, 10, 2, 6)
    m.front('siding_white', x-6, 45, 34, 2, 10.1)


def entry(m, x, raised):
    s = paint(m)
    f = m.front
    f('iron', x-2, -12, 26, 59, 1.8)
    f(s.door, x, -10, 22, 54, 2.2)
    for dx in (2, 12):
        f('glass', x+dx, 10, 8, 29, 2.4)
        f('brass', x+dx, 31, 8, 1.5, 2.5)
        f('sand', x+dx, 4, 8, 2, 2.5)
    f('brass', x+17, 9, 2, 6, 3)
    if raised:
        for i in range(6):
            f('sand', x-2, -16+i*3, 26, 3, 16-i*2)
        for u in (x-4, x+22):
            m.box('iron', u, -16, -3, 2, 14, 2, 17)
            for i in (0, 3, 5):
                m.box('iron', u, -16+2*i, -15+i*3, 2, 2, 14)
            f(s.stone, u, 0, 4, 48, 3)
        f('cream', x-6, 47, 34, 3, 5)
        m.gable(s.stone, 'front', x-5, 50, 32, 7, 4)
    else:
        for i in range(3):
            f(s.stone, x-1, -16+2*i, 24, 2, 5-i)
        if m.style == 'clapboard' and not m.trade:
            hood(m, x)
        else:
            f(s.stone, x-3, 45, 28, 3, 3.6)


def storefront(m):
    s = paint(m)
    f = m.front
    # Left, central and right vestibules, with separate plate glass bays.
    door = {'walkup': 2, 'brownstone': 1, 'foundry': 1, 'deco': 0, 'clapboard': 2}[m.style]
    for i in range(3):
        x = 7+30*i
        if i == door:
            entry(m, x, False)
            continue
        f(s.frame, x-1, -13, 24, 59, 1.8)
        f('glass', x, -1, 22, 43, 2.1)
        f('sky', x, 24, 22, 16, 2.3)
        for j in range(3):
            f(('brass', 'linen', s.door)[j], x+2+6*j, 1, 5, 5+(i*7+j*4+m.facade)%9, 2.4)
        for z in (-4, 23, 39):
            f('brass', x, z, 22, 1.5, 2.6)
        for dx in (6, 14):
            f(s.frame, x+dx, 24, 1.5, 16, 2.7)
        if m.style in ('clapboard', 'brownstone', 'walkup'):
            for j in range(6):
                ink = s.stripe if j % 2 else s.cloth
                m.box(ink, x-1+j*4, -9, 34, 4, 8, 1.5, 7)
                m.box(ink, x-1+j*4, -9, 30, 4, 1, 4)
    if m.style == 'deco':
        for z, ink, d in ((41, s.frame, 7), (43, 'brass', 8), (45, s.frame, 7)):
            f(ink, 3, z, 90, 2, d)
    elif m.style == 'foundry':
        for x in (2, 32, 62, 92):
            for i in range(4):
                f(s.frame, x-2-i, 42+3*i, 4+2*i, 3, 4)
    else:
        f(s.frame, 5, 48, 86, 7, 2.5)
        for x in (9, 55):
            f('linen', x, 51, 32, 1.5, 2.7)


def wall(m, role, height):
    shell(m, height)
    style = m.style
    z, h = (7, 12) if height == 32 else (12, height-28)
    bays = BAYS[style]
    if style == 'clapboard' and role not in ('upper', 'attic'):
        for face in (m.front, m.side):
            face('lead', 0, -15, 96, 13, 1.48)
            face('siding_white', 0, -3, 96, 3, 2.1)
    # Keep the blind returns as bare masonry. Only the other bays have windows.
    blind = style != 'clapboard' and role in ('shop', 'depot') and m.facade in (0, 1, 4, 7)
    if not blind:
        for x, w in bays[:2]:
            window(m, m.side, x, z, w, h)
    if role in ('upper', 'attic'):
        for x, w in bays:
            window(m, m.front, x, z, w, h)
        if role == 'upper' and style == 'walkup':
            escape(m)
    elif role in ('cafe', 'shop'):
        if m.trade:
            from . import shopfronts
            shopfronts.build(m)
        else:
            storefront(m)
    elif role == 'depot':
        s = paint(m)
        m.front('iron', 5, -14, 55, 61, 1.8)
        for i in range(10):
            m.front(s.door, 7+5*i, -12, 4.6, 56, 2)
            m.front('smoke', 7+5*i, 24, 4, 15, 2.2)
        for u in (6, 30, 33, 56):
            m.front(s.frame, u, -12, 2, 58, 2.5)
        m.front('lead', 4, 46, 57, 3, 7)
        window(m, m.front, 69, z, 17, h)
    else:
        centre = role != 'home' or style in ('brownstone', 'foundry')
        entry(m, 37 if centre else 9, style == 'brownstone')
        for i in ((0, -1) if centre else (1, -1)):
            x, w = bays[i]
            window(m, m.front, max(x, 38) if i == 1 else x, z, w, h)
