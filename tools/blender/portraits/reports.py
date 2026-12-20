# SPDX-License-Identifier: GPL-3.0-or-later
"""Report emblems and printing inks for the two rows of live amounts."""
from controls import BLUE, DARK, GOLD, INK, LIGHT, PAPER, RED, WINE, graph
from portraits import render as portrait


def shadow(b, p):
    b.oval(21, 18, 17, 17, GOLD, WINE)
    b.shape(INK, (3, 33), (4, 26), (14, 22), (13, 13), (8, 13), (8, 11),
            (13, 10), (15, 3), (26, 4), (28, 10), (34, 11), (34, 13),
            (28, 13), (27, 21), (36, 26), (38, 34))
    b.line(WINE, 1.5, (14, 9), (27, 9))
    for x in (16, 22):
        b.line(GOLD, 1, (x, 15), (x+2, 15))
    for i, top in enumerate((26, 20, 27, 23, 18, 24, 30)):
        x = i*6
        p.box(x, top, 6, 41-top, BLUE if i%2 else '87604b')
        p.line(LIGHT, .8, (x, 37), (x, top), (x+5, top))
        for j in range(top+2, 38, 4):
            p.line(PAPER, 1.6, (x+2, j), (x+3.5, j))


def map_key(p):
    for x in range(-15, 42, 13):
        for y in range(-12, 46, 12):
            u, v = x+y*.3, y-x*.3
            p.shape('948764' if y else '5e7363', (u, v), (u+9, v-3), (u+12, v+5), (u+3, v+8))
            p.line(PAPER, .9, (u+4, v+4), (u+3, v+1), (u+7, v))
    p.line(RED, 1.8, (4, 27), (20, 22), (17, 13), (32, 8))
    p.oval(32, 8, 3.4, 3.4, RED)
    p.oval(31, 7, 1.1, 1.1, PAPER, weight=.1)


def respect(p, sitter):
    # A bowed profile meets a signet on a hand extended from the right.
    sitter(10, 39, .48, 4, 1.06).rotation_euler.x = .40
    m = portrait.Model()
    for i in range(4):
        m.cord('db9060', [(23+i*2, -23, 10-i*1.65), (29+i, -23, 12-i*1.7),
                         (37, -23, 15-i*1.6)], [1.1, 1.2, 1.45])
        m.bead('db9060', 23+i*2, -23, 10-i*1.65, 1.1, 1.1, 1.1)
    m.bead('eead7e', 35, -23, 13, 6, 2.5, 4.6)
    m.cord('f2b987', [(22, -25, 11), (28, -25, 13), (35, -25, 16)], [1, 1.65, 1.75])
    m.bead('f2b987', 22, -25, 11, 1, 1, 1)
    m.cord('eb9b51', [(23, -25, 11.3), (26, -25, 12.3)], 2.1)
    m.bead(GOLD, 24.4, -27, 13.3, 2.8, 1, 2.2)
    m.bead(RED, 24.4, -28, 13.7, 1.9, 1, 1.4)
    m.bead(PAPER, 24, -29, 14, .55, .4, .4)
    m.place(0).location.z = -40
    p.shape(PAPER, (34, 21), (40, 19), (40, 36), (36, 34))
    p.line(DARK, 3, (39, 21), (41, 34))
    for x, y in ((26, 22), (29, 22), (32, 23)):
        p.line(GOLD, 1, (x, y), (x+1, y-2))


def poster(b, p, sitter):
    for x in range(-3, 41, 8):
        b.box(x, -1, 8, 42, '824626')
    b.shape('f9db9d', (1, 3), (37, 1), (39, 37), (4, 39))
    b.box(7, 13, 26, 19, 'ba8658')
    sitter(20, 31.65, .23, 0, .27)
    # Six separate hand-lettered capitals, with a clear one-unit gutter.
    letters = ('0015223540', '052045 1333', '05004540', '0040 2025',
               '40000545 0232', '05003041443505')
    for i, glyph in enumerate(letters):
        for run in glyph.split():
            p.line('241c19', 1.32, *((3+i*5.8+int(u), 5+1.1*int(v)) for u, v in zip(run[::2], run[1::2])))
    p.line(WINE, 1.8, (10, 35), (31, 35))
    for x in (5, 35):
        p.oval(x, 14, .94, .94, DARK)


def report(i, b, p, sitter):
    b.block(-1, -1, 41, 41, ('a65029', 'e0c596', '6b3842', BLUE, WINE, PAPER, PAPER, PAPER)[i])
    if i == 0:
        shadow(b, p)
    elif i == 1:
        map_key(p)
    elif i == 2:
        respect(p, sitter)
    elif i == 3:
        sitter(19, 46, .57, 0, .16)
        p.shape(INK, (10, 19), (18, 17), (29, 18), (27, 23), (20, 22), (14, 24))
        for x in (16, 24):
            p.line(PAPER, 1.24, (x, 20), (x+2, 20))
        p.shape(WINE, (9, 24), (20, 27), (31, 24), (23, 38), (16, 33))
        p.line(RED, 2, (11, 26), (20, 29), (28, 27))
    elif i == 4:
        poster(b, p, sitter)
    elif i == 6:
        graph(p)
    else:
        for j in range(7, 36, 6):
            b.line('a59470', .6, (j, 4), (j, 35))
            b.line('a59470', .6, (5, j), (36, j))
        p.line(INK, 1.8, (5, 4), (5, 35), (36, 35))
        p.line(RED, 2.7, (6, 27), (14, 15), (21, 21), (34, 6))
        if i == 7:
            p.line(BLUE, 2.7, (6, 9), (15, 13), (25, 27), (34, 18))


def tender(i, b, p, sitter):
    if i < 4:
        b.block(-1, -1, 41, 41, '8c5525')
        for r, colour in ((19, 'd59745'), (16, '633112'), (14, 'e7b666'), (11, '9c5426' if i%2 else 'b47936')):
            b.oval(20, 20, r, r, colour, '6c3f21', .72)
        b.line(PAPER, 1.8, (4, 14), (9, 7), (16, 4))
        d = 1 if i < 2 else -1
        p.line(INK, 5, (12, 20+4*d), (20, 20-4*d), (28, 20+4*d))
        p.line(GOLD if i%2 else PAPER, 2.4, (12, 19+4*d), (20, 19-4*d), (28, 19+4*d))
    elif i == 4:
        b.block(-1, -1, 41, 41, 'ffefd0')
        p.box(1, 3, 38, 34, 'fff5de', 'bd9967', .78)
        p.line('edd3ac', 1, (2, 32), (38, 32))
    else:
        # Two gradients of printer's ink. The existing glyph masks cut the type.
        inks = ('f0dbac', 'f9e8bf', 'fff4d3', 'fdefcf', 'fff0cc', 'f8eac7', 'ffedc2', 'f3dbaf') if i == 5 else (
            '88251c', '9f261d', 'b32a19', 'b33522', 'a32e18', '962b18', '922917', '762113')
        for j, ink in enumerate(inks):
            b.block(-1, 5*j-1, 41, 5*j+6, ink)
