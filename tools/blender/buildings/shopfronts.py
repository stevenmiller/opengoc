# SPDX-License-Identifier: GPL-3.0-or-later
"""Ground-floor tenants. Dimensions are screen pixels before the isometric shear."""
from math import cos, pi, sin

from . import styles

# The full sign is fitted in render.py; no abbreviation or cropped letters.
BOARDS = {
    'bakery': ('BAKERY', 'wine'), 'grocer': ('GROCER', 'enamel'), 'diner': ('DINER', 'tile'),
    'clothier': ('TAILOR', 'oak'), 'jewels': ('JEWELER', 'iron'), 'pawnshop': ('PAWN SHOP', 'enamel'),
    'garage': ('GARAGE', 'wine'), 'barber': ('BARBER', 'smoke'), 'drugstore': ('PHARMACY', 'enamel'),
    'hardware': ('HARDWARE', 'oak'), 'office': ('OFFICES', 'lead'), 'bank': ('BANK', 'granite'),
    'hotel': ('HOTEL', 'wine'), 'leisure': ('CINEMA', 'tile'), 'undertaker': ('FUNERALS', 'iron'),
    'laundry': ('LAUNDRY', 'sky'), 'general': ('STORE', 'smoke'),
}


def lettering(points):
    """Fit the full ink outline between brass corners, inside the 16-pixel board."""
    xs, ys = zip(*points)
    cx, cy = (min(xs)+max(xs))/2, (min(ys)+max(ys))/2
    sy = 12 / (max(ys)-min(ys))
    sx = min(sy, 62 / (max(xs)-min(xs)))
    for x, y in points:
        yield 48 + (x-cx)*sx, 48 + (y-cy)*sy


def disc(f, ink, x, z, r, d):
    # Stepped corners, like a turned edge on an enamel sign.
    for a, b in ((1, .48), (.80, .80), (.48, 1)):
        f(ink, x-a*r, z-b*r, 2*a*r, 2*b*r, d)


def clock(f, x, z):
    disc(f, 'iron', x, z, 9, 6)
    disc(f, 'brass', x, z, 8, 6.4)
    disc(f, 'siding_white', x, z, 6.5, 6.8)
    f('iron', x-1, z-1, 2, 6, 7.2)
    f('iron', x, z-1, 4, 2, 7.3)


def canvas(m, x, width, cloth, stripe, drop=4):
    n = round(width/5)
    for i in range(n):
        colour = stripe if i % 2 else cloth
        left = x+i*width/n
        m.box(colour, left, -10, 32, width/n, 8, 1.5, 6)
        m.box(colour, left, -10, 32-drop, width/n, 1, drop)
        m.box(colour, left+.6, -10, 30-drop, width/n-1.2, 1, 2)


def display(m, x, second):
    """Fit a 22-unit light. Keep the merchandise clear of the valance."""
    f, trade = m.front, m.trade
    white = 'siding_white'
    if trade == 'bakery':
        f('wheat', x, 10, 22, 2, 3.8)
        for i in range(3):
            u = x+2+i*6
            f('brass', u, 1, 5, 7+i, 3.5)
            f('cream', u, 5, 4, 1.6, 4)
            disc(f, ('cream', 'wine', 'brass')[i], u+2, 16, 2.8, 3.7)
        if second:
            for i in range(3):
                f('tile', x+3+i*2, 1+3*i, 16-i*4, 3, 4.2)
                f(white, x+3+i*2, 3+3*i, 16-i*4, 1.5, 4.5)
    elif trade == 'grocer':
        for z in (9, 19):
            f('oak', x, z, 22, 2, 3.8)
            for i in range(4):
                u = x+2+5*i
                f(('wine', 'brass')[i%2], u, z+2, 4, 6, 3.6)
                f('cream', u, z+4, 4, 2, 3.8)
        f('cream', x, 1, 22, 3, 5)
        f('wine', x+4, 4, 14, 4, 4.5)
        for i in range(3):
            for j in range(2):
                disc(f, ('leaf', 'brick_ember', 'brass')[(i+j+second)%3], x+8+6*i, -3+4*j, 3, 8+j)
        for z in (-10, -6):
            f('wheat', x+4, z, 21, 3, 10)
    elif trade == 'diner':
        if second:
            f('oak', x+3, 14, 16, 21, 3.5)
            f('iron', x+4, 15, 14, 19, 3.8)
            for i in range(4):
                f('cream', x+6, 18+i*4, 10-i%2*4, 1.5, 4)
        for u in (x+3, x+13):
            f(white, u, 12, 5, 5, 3.4)
            f('zinc', u+1, 0, 3, 7, 3.7)
            f('wine', u-1, 6, 7, 4, 4)
        f('cream', x, 10, 22, 3, 3.8)
    elif trade == 'clothier':
        if second:
            for u, z in ((x+3, 18), (x+13, 24)):
                f('brass', u+2, 1, 2, z, 3.3)
                f('wheat', u, z, 7, 5, 4)
                f('cream', u-2, z, 11, 1.6, 4.4)
            for z in (1, 8):
                f('linen', x, z, 22, 1.5, 4.6)
                for u in (x+2, x+12):
                    f('oak', u, z+2, 8, 3, 4.3)
                    f('oak', u, z+4, 4, 2, 4.3)
        else:
            disc(f, 'linen', x+11, 29, 4, 3.5)
            f('wine', x+4, 17, 14, 8, 3.7)
            f('cream', x+9, 20, 4, 5, 4)
            for i in range(4):
                f('tile', x+6-i, 13-3*i, 10+i*2, 3, 3.7)
            f('brass', x+6, 15, 10, 2, 4)
    elif trade in ('jewels', 'bank'):
        if trade == 'jewels':
            for z in (2, 15):
                f('brass', x+1, z, 20, 11, 3.5)
                f('iron', x+2, z+1, 18, 9, 3.8)
                for u in (x+6, x+15):
                    disc(f, 'cream', u, z+5, 3, 4)
                    disc(f, 'brass', u, z+5, 1.5, 4.2)
            if second:
                f('brass', x+10, 28, 2, 12, 4.8)
                clock(f, x+11, 29)
        else:
            f('chalk', x, 0, 22, 34, 3)
        for i in range(4):
            f('iron', x+2+5*i, 0, 1 if trade == 'jewels' else 2.6, 37, 4.6)
        for z in (9, 25):
            f('iron', x, z, 22, 1.6, 4.9)
    elif trade in ('pawnshop', 'general'):
        for j in range(2):
            f('oak', x, j*12, 22, 2, 4)
            for i in range(3):
                h = 4+(i*3+j+second)%7
                f(('sky', 'brass', 'tile', 'cream')[i+j], x+1+i*7, 2+j*12, 6, h, 3.6)
        if trade == 'pawnshop' and not second:
            for i in range(3):
                u, z = x+4+9*i, 22-7*(i%2)
                f('brass', u, z, 1.5, 40-z, 6)
                disc(f, 'brass', u+1, z, 5, 7)
                disc(f, white, u, z+1, 2, 7.4)
    elif trade == 'barber':
        f('brass', x+3, 12, 16, 21, 3.4)
        f('siding_blue', x+5, 14, 12, 17, 3.7)
        f('zinc', x+9, 0, 4, 8, 4)
        f('tile', x+5, 6, 12, 11, 4.2)
        for u in (x+3, x+16):
            f('cream', u, 6, 3, 5, 4.6)
        f(white, x+7, 17, 8, 4, 4.5)
        if not second:
            f('iron', x+2, -2, 7, 40, 7)
            for i in range(9):
                for j in range(3):
                    m.box(white if i%2 else 'wine', x+3+2*j, -8, 1+i*3.5+j, 2, 1, 3.5)
            disc(f, 'cream', x+6, 35, 4, 8.2)
    elif trade == 'drugstore':
        for z in (0, 13):
            f('cream', x, z, 22, 2, 3.8)
            for i in range(3):
                u = x+2+i*7
                f(('leaf', 'wine', 'sky')[i], u, z+2, 5, 7, 3.6)
                f('brass', u+1, z+9, 3, 2, 3.5)
                f('linen', u, z+4, 5, 2, 4)
        if second:
            f(white, x+2, 16, 18, 20, 5)
            f('wine', x+8, 18, 6, 16, 5.4)
            f('wine', x+4, 23, 14, 6, 5.5)
    elif trade == 'hardware':
        if second:
            for u in (x+6, x+16):
                f('wheat', u, -9, 3, 43, 6)
            for z in range(-5, 34, 7):
                f('linen', x+6, z, 12, 2, 6.5)
        else:
            for i in range(2):
                u = x+5+10*i
                f('wheat', u, 9, 3, 20, 3.6)
                f('chalk', u-3, 21+i*4, 9, 5, 4)
            for z in (1, 5):
                f('brass', x+1, z, 20, 3, 4.2)
    elif trade == 'office':
        f('siding_blue', x, 1, 22, 29, 3)
        for z in (6, 22):
            f('smoke', x+2, z, 18, 1.5, 3.5)
        for u in (x+4, x+15):
            f('smoke', u, 10, 2, 10, 3.6)
        f('brass', x+6, 14, 9, 2, 3.7)
    elif trade == 'hotel':
        for u in (x, x+16):
            f('wine', u, 0, 6, 34, 3.2)
        f('brass', x+10, 0, 2, 18, 3.6)
        f('cream', x+6, 18, 10, 7, 4)
    elif trade == 'leisure':
        if second:
            f('wheat', x+2, 0, 18, 17, 4)
            f('brass', x, 15, 22, 3, 6)
            for u in (x+3, x+17):
                f('brass', u, 17, 2, 17, 4)
            disc(f, 'cream', x+11, 23, 4, 3.5)
        else:
            f('linen', x+2, 1, 18, 29, 3.2)
            f('wine', x+4, 5, 14, 23, 3.5)
            disc(f, 'cream', x+12, 19, 6, 3.7)
            f('iron', x+6, 6, 10, 9, 4)
            f('brass', x+4, 8, 14, 2, 4.2)
    elif trade == 'undertaker':
        for i in range(7):
            f('slate' if i%2 else 'lead', x+3*i, 0, 3, 36, 3.4)
        if not second:
            for i in range(12):
                a = i*pi/6
                disc(f, 'leaf' if i%3 else 'cream', x+11+8*cos(a), 18+10*sin(a), 3, 5)
            for u in (x+7, x+13):
                f('iron', u, 2, 3, 8, 5.5)
    elif trade == 'laundry':
        if second:
            for i in range(6):
                f(white if i%2 else 'siding_blue', x+2+i%2, 2+i*3, 17, 2.7, 4)
            f('lead', x+4, 21, 13, 5, 4)
            for i in range(3):
                disc(f, 'chalk', x+9+i%2*3, 28+3*i, 2+i, 4.5)
        else:
            f('brass', x+10, 26, 2, 10, 3.6)
            f(white, x+2, 17, 18, 9, 4)
            f(white, x+6, 6, 10, 18, 4.1)
            f('sky', x+9, 22, 4, 4, 4.4)


def garage(m, frame):
    f = m.front
    f(frame, 6, -12, 84, 53, 3.5)
    for i in range(4):
        x = 8+20*i
        f('granite', x, -10, 18, 47, 3.8)
        f('glass', x+1, 14, 16, 18, 4)
        for z in (15, 24):
            f('sky' if z == 24 else 'glass', x+2, z, 14, 7, 4.2)
        f('zinc', x+8, 15, 2, 16, 4.4)
    for i in range(3):
        f('iron', 68+i%2, -10+i*6, 19, 6, 9)
        f('lead', 69+i%2, -6+i*6, 17, 1.5, 9.3)
    f('wine', 14, -10, 13, 34, 9)
    f('linen', 16, 12, 9, 9, 9.5)
    f('iron', 26, 0, 3, 17, 10)
    disc(f, 'cream', 21, 29, 6, 9.6)
    disc(f, 'wine', 21, 29, 3, 10)


def build(m):
    f, s, trade = m.front, styles.paint(m), m.trade
    _, ground = BOARDS[trade]
    frame = {'clapboard': 'siding_white', 'brownstone': s.stone}.get(m.style, s.frame)
    if trade == 'undertaker':
        frame = 'iron'
    # Keep the existing left, centre and right door positions between the piers.
    door = {'brownstone': 1, 'foundry': 1, 'deco': 0}.get(m.style, 2)
    dx = 7+30*door
    if trade == 'garage':
        garage(m, frame)
    else:
        styles.entry(m, dx, False)
        for second, x in enumerate(u for u in (7, 37, 67) if u != dx):
            f(frame, x-2, -13, 26, 55, 2.1)
            f('glass', x, 0, 22, 39, 2.5)
            f('smoke', x, 27, 22, 11, 2.6)
            f(s.door, x+2, -10, 18, 7, 2.6)
            f('brass', x, -2, 22, 2, 3)
            display(m, x, second)
            if trade in ('bakery', 'general', 'grocer', 'diner'):
                cloth = {'bakery': 'wine', 'grocer': 'leaf', 'diner': 'tile'}.get(trade, s.cloth)
                canvas(m, x-1, 25, cloth, 'cream' if trade == 'bakery' else cloth)
        if trade in ('drugstore', 'office'):
            f('brass', dx+15, 11, 10, 8, 4)
            f('oak', dx+16, 14, 8, 1.5, 4.3)
        elif trade == 'bank':
            f('iron', dx-1, -10, 24, 50, 3.5)
            for u in (dx+1, dx+12):
                f('oak', u, -8, 9, 45, 4)
                for z in (-5, 14):
                    f('rust', u+1, z, 7, 16, 4.3)
            clock(f, dx+11, 30)
        elif trade == 'hotel':
            f('wine', dx+3, -14, 16, 4, 6)
            canvas(m, dx-3, 29, 'wine', 'wine', 6)
            for u in (dx-2, dx+22):
                f('brass', u, 10, 2, 13, 5)
                disc(f, 'cream', u+1, 20, 4, 6)
        elif trade == 'leisure':
            f('wine', 8, 32, 82, 7, 10)
            for u in range(10, 90, 5):
                f('siding_white', u, 34, 3, 3, 10.5)
    # The lintel stays below the lowest cornice. Lettering sits proud of
    # the casing, with brackets or a cap moulding cut to suit the style.
    f(frame, 5, 39, 86, 18, 4.5)
    f('sign_' + ground, 7, 40, 82, 16, 5)
    if m.style == 'deco':
        for z in (39, 55):
            f('brass', 5, z, 86, 2, 6)
        for i in range(3):
            for x in (7+3*i, 87-3*i):
                f('cream', x, 42+i*2, 2, 12-4*i, 5.6)
    elif m.style == 'foundry':
        for x in (2, 32, 62, 92):
            for i in range(3):
                f(frame, x-2-i, 32+2*i, 4+2*i, 2, 4)
                f('brass', x-1, 33+2*i, 2, 1, 4.4)
    elif m.style == 'clapboard':
        for u in (dx-3, dx+22):
            f(frame, u, -11, 3, 50, 4.4)
        f(frame, 4, 56, 88, 2, 6)
    elif m.style == 'brownstone':
        for u in (1, 31, 61, 91):
            f(frame, u, -11, 4, 50, 4)
            f('sand', u-1, 35, 6, 4, 4.5)
    else:
        for u in (10, 81):
            f('brass', u, 46, 5, 4, 5.5)
