# SPDX-License-Identifier: GPL-3.0-or-later
"""Street dressings for the intact wall modules. All dimensions are projected pixels.

One scheme per address, including the returns and all the upper floors. The map
chooses the scheme; the local seed only arranges details within a render.
"""
from random import Random
from typing import NamedTuple


class Scheme(NamedTuple):
    bricks: tuple[str, str, str]
    stone: str
    frame: str
    door: str
    cloth: str
    stripe: str


# Column zero stays in the training atlas. Five of the seven alternate
# dressings use kiln reds, from hard-fired darks to bright face brick.
FIRED = {
    'brick_scarlet': (.76, .033, .009), 'brick_red': (.48, .018, .008),
    'brick_oxblood': (.21, .012, .008), 'brick_chestnut': (.32, .052, .021),
    'brick_ember': (.64, .084, .023),
}
SCHEMES = (
    None,
    Scheme(('stone', 'chalk', 'cream'), 'stone', 'oak', 'wine', 'rust', 'linen'),
    Scheme(('brick_red', 'brick_scarlet', 'brick_oxblood'), 'granite', 'iron', 'enamel', 'enamel', 'enamel'),
    Scheme(('brick_scarlet', 'brick_ember', 'brick_red'), 'coping', 'enamel', 'oak', 'brass', 'linen'),
    Scheme(('brick_oxblood', 'brick_red', 'brick_chestnut'), 'slate', 'oak', 'wine', 'wine', 'wine'),
    Scheme(('chalk', 'stone', 'coping'), 'quay_stone', 'cream', 'oak', 'linen', 'enamel'),
    Scheme(('brick_chestnut', 'brick_oxblood', 'brick_red'), 'zinc', 'enamel', 'rust', 'enamel', 'enamel'),
    Scheme(('brick_ember', 'brick_scarlet', 'brick_chestnut'), 'chalk', 'wine', 'oak', 'linen', 'wine'),
)


def brickwork(face, height, bricks, rng):
    """Stagger the joints, including half bricks at the returns."""
    for z in range(0, height, 4):
        for x in range(-4 if z % 8 else 0, 96, 8):
            left = max(0, x)
            ink = rng.choice((*bricks, bricks[0], bricks[0]))
            face(ink, left, z, min(x+8, 96)-left-.65, 3.35, .2)


def cornice(face, style, height):
    """Different profiles within the same five-pixel floor joint."""
    s = SCHEMES[style]
    if style in (1, 5, 7):
        face('granite', 0, height-6, 96, 4, 1.85)
        for x in range(1, 96, 6):
            face(s.stone, x, height-6, 4, 4, 2.2)
        face('coping', 0, height-2, 96, 2, 2.5)
    elif style in (2, 4):
        face(s.frame, 0, height-5, 96, 4, 2)
        face('zinc', 0, height-3, 96, 1, 2.4)
    else:
        for x in range(1, 96, 12):
            face(s.stone, x, height-7, 4, 5, 2.1)
            face('coping', x-1, height-4, 6, 2, 2.4)


def board(face, style, x, z, width, height, depth):
    """A framed trade board with a geometric device, not a claim about the tenant."""
    s = SCHEMES[style]
    face('brass', x, z, width, height, depth)
    face(s.frame, x+1, z+1, width-2, height-2, depth+.3)
    mid = x + width/2
    for left in (x+3, mid+6):
        for offset in (3, height-4):
            face('linen', left, z+offset, width/2-9, 1, depth+.6)
    for i in range(-3, 4):
        h = (4-abs(i), 1+abs(i), 4 if i % 2 == 0 else 1)[style % 3]
        face('cream', mid+i*1.5-.7, z+height/2-h, 1.4, 2*h, depth+.8)


def awning(m, x, width, z):
    """Flat, striped or scalloped canvas; the original shop projects nine pixels."""
    v = m.facade
    s = SCHEMES[v]
    if v == 4:  # Retracted roller and an exposed transom.
        m.front(s.cloth, x, z+5, width, 3, 4)
        m.front('brass', x-1, z+5, width+2, 1, 4.3)
        return
    count = (4 if v in (1, 3) else 6) * (2 if width > 30 else 1)
    pitch = width / count
    for i in range(count):
        ink = s.stripe if i % 2 else s.cloth
        u = x+i*pitch
        m.box(ink, u, -9, z, pitch, 8, 1.4, 6)
        m.box(ink, u, -9, z-4, pitch, 1, 4)
        if v in (2, 5, 7):
            m.box(ink, u+.5, -9, z-6, pitch-1, 1, 2)
    if s.cloth == s.stripe:
        m.front('linen', x, z-3, width, 1, 9.2)


def shop(m):
    v = m.facade
    s = SCHEMES[v]
    x, width = {1: (6, 81), 2: (8, 48), 3: (7, 51), 4: (8, 48),
                5: (7, 80), 6: (6, 82), 7: (8, 50)}[v]
    awning(m, x, width, 38)
    board(m.front, v, 6, 46, 82, 11, 3.5)
    if v in (2, 4, 7):
        # A second, smaller board in the blind bay beside the drain.
        board(m.side, v, 8, 51, 50, 10, 2.5)
    for i in range(v % 3 + 1):
        # Notices tucked inside the display, behind the brass sash bars.
        m.front(('linen', 'brass', s.cloth)[i], 12+15*i, 16+i%2, 9, 7, 2.5)
        m.front('iron', 14+15*i, 20+i%2, 5, 1, 2.6)


def window(face, x, z, w, h, style):
    s = SCHEMES[style]
    rng = Random(3181*style + x*29 + z)
    # Short blinds, half-drawn shades and tied curtains behind the frame.
    drop = rng.randint(2, h//2)
    face('linen' if style % 2 else 'wheat', x+1, z+h-drop, w-2, drop, 1.2)
    if style in (1, 3, 4, 7):
        for edge in (x+1, x+w-4):
            face(s.frame, edge, z+1, 3, h-2, 1.3)
    if h > 30 and style in (2, 3, 5, 6):
        # Painted shutters. Fit inside the bay, including its corner pilaster.
        for edge in (x-4, x+w+1):
            face(s.door, edge, z, 3, h, 1.4)
            for dz in (4, h-6):
                face('iron', edge, z+dz, 3, 1, 1.6)
    if h > 30 and rng.randrange(4) == 0:
        face(s.frame, x, z-2, w, 5, 3)
        for i in range(2, w-1, 3):
            face(rng.choice(('leaf', 'moss')), x+i, z+3, 3, rng.randint(2, 5), 2.7)
            face(rng.choice(('wine', 'linen')), x+i, z+5, 2, 2, 3.1)


def wear(m, height):
    """A few re-pointed courses, with old darker joints under the coping."""
    rng = Random(1103*m.facade + height)
    for face in (m.front, m.side):
        for _ in range(height//8):
            row = rng.randrange(1, height//2-3)
            x = 6*rng.randrange(1, 14)-3*(row % 2)
            face(rng.choice(('mortar', 'sand', 'granite')), x, row*2, 5.6, 1.5, .27)
        for _ in range(4):
            x = rng.randrange(2, 92)
            length = rng.randrange(3, 11)
            face('joint', x, height-5-length, 1, length, .29)
