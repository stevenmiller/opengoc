# SPDX-License-Identifier: GPL-3.0-or-later
"""Unlit emblems, studio portraits and a small brick walk-up."""
from controls import BLUE, DARK, GOLD, INK, LIGHT, PAPER, RED, WINE, field, solid
from listeners import fist, skill
import reliefs


def dove(p):
    p.shape(LIGHT, (10, 21), (13, 9), (21, 2), (20, 16))
    p.shape('fffbe4', (3, 33), (11, 23), (6, 17), (3, 5), (11, 11), (16, 14),
            (21, 20), (25, 15), (30, 14), (33, 18), (27, 24), (20, 28), (16, 28), (9, 36), (9, 31))
    p.shape(GOLD, (33, 17), (38, 19), (32, 20))
    p.oval(29, 17, .86, .86, INK)
    p.line('999388', 1, (8, 13), (13, 19), (18, 21))
    p.line('34492c', 1.2, (35, 19), (33, 25), (26, 32))
    for x, y in ((33, 25), (30, 28), (27, 31)):
        p.line('b9bc4a', 2.5, (x, y), (x-3, y-1))
        p.line('98b24c', 2.5, (x, y), (x+3, y+1))


def handshake(p):
    p.shape('be7951', (9, 13), (17, 10), (28, 16), (36, 21), (26, 32), (6, 22))
    p.shape('f2c48d', (31, 13), (22, 10), (17, 11), (12, 17), (14, 20), (21, 16), (31, 23))
    for i in range(4):
        for ink, width in ((INK, 5), ('f6c38c', 3)):
            p.line(ink, width, (10+3*i, 21+2*i), (8+3*i, 24+2*i))
    for i in range(3):
        p.line(INK, 1.25, (23+i*3, 26-i*2), (26+i*3, 30-i*2))
    for edge, d, colour in ((0, 1, DARK), (40, -1, WINE)):
        p.shape(PAPER, (edge, 7), (edge+12*d, 12), (edge+7*d, 25), (edge, 22))
        p.shape(colour, (edge, 4), (edge+10*d, 10), (edge+4*d, 26), (edge, 24))
        p.oval(edge+4*d, 18, 1.4, 1.4, GOLD)


def tenement():
    """Raised cornice, brick piers and warm sash windows at first light."""
    block = reliefs.block
    block('833820', 0, 0, 0, 27, 29, 2)
    block('542721', 14, 0, 0, 5, 29, 2)
    for z in (13, 11, -5, -14):
        block('472726', 1, z, 2, 31, 1.8, 1.2)
        block('d8af76', 1, z+.55, 3.4, 31, .85, .6)
    for x in (-10, -3, 4, 10):
        for z in (7, -.7, -9.2):
            block('271f26', x, z, 2, 4.9, 6.8, .9)
            block('ffcf70' if x != 10 else BLUE, x, z, 3, 3.3, 5.4, .5)
            block('543731', x, z+.4, 3.7, 4, .65, .6)
            block('ecc08a', x, z-3.3, 3.6, 5.5, .85, .9)


def dawn(b, p):
    b.block(-1, -1, 41, 41, 'e89d55')
    b.oval(32, 16, 7.5, 7.5, 'fff0aa', 'ffc55c')
    for x, y in ((27, 21), (33, 26), (37, 19)):
        b.box(x, y, 5, 41-y, WINE)
    # The water tank rises into the narrow transparent cap.
    b.box(7, 4, 8, 9, '634134')
    b.line(GOLD, 1, (9, 7), (9, 11))
    b.shape(DARK, (6, 5), (11, 0), (16, 5))
    solid(tenement, 14, 25)
    p.box(10, 31, 8, 10, DARK)
    p.box(11, 32, 6, 2, GOLD)
    p.line('e7c495', 1.5, (9, 31), (19, 31))
    # Iron landings and two alternating flights across the right bays.
    for y in (20, 28, 36):
        p.box(17, y-1, 11, 1.6, DARK, weight=.4)
        p.line(INK, .9, (17, y), (17, y-3.5), (28, y-3.5), (28, y))
    p.line(DARK, 1.5, (27, 20), (18, 28), (27, 36))


def action(i, b, p, sitter):
    b.block(-1, -1, 41, 41, ('ae966f', BLUE, 'e8d4ad', WINE, DARK, '788b89', DARK, GOLD)[i])
    if i == 0:
        handshake(p)
    elif i == 1:
        dove(p)
    elif i == 2:
        for width, colour in ((9, INK), (6, RED)):
            p.line(colour, width, (8, 8), (32, 32))
            p.line(colour, width, (8, 32), (32, 8))
    elif i == 3:
        fist(p)
    elif i == 4:
        skill(7, b, p, sitter)
    elif i == 5:
        sitter(31, 40, .43, 4, -.39, 11)
        sitter(11, 43, .51, 0, .21, -10)
    elif i == 6:
        field(b, DARK, roundel=True)
        path = [(12, 15), (13, 11), (17, 8), (23, 8), (28, 12), (28, 16), (20, 22), (20, 24)]
        p.line('8b511f', 6, *((x+1, y+1) for x, y in path))
        p.line(PAPER, 4.6, *path)
        p.oval(20, 31, 2.8, 2.8, GOLD)
    else:
        dawn(b, p)


def avenue(i, b, p, sitter):
    b.block(-1, -1, 41, 41, 'dfc79d')
    if i == 0:
        for x in (7, 23):
            p.box(x, 3, 10, 34, DARK, weight=2)
            p.line(BLUE, 2, (x+2, 34), (x+2, 6))
    elif i == 1:
        p.line(INK, 8, (22, 22), (35, 35))
        p.line(WINE, 4, (22, 22), (35, 35))
        p.oval(15, 15, 13, 13, BLUE, weight=3)
        p.line(LIGHT, 3, (8, 16), (10, 10), (16, 8))
    elif i in (2, 3):
        b.block(-1, -1, 41, 41, '7c9ca2')
        for x, height in ((0, 21), (10, 34), (21, 27), (31, 18)):
            p.box(x, 39-height, 10, height, BLUE if i == 2 else WINE)
            for y in range(15, height, 7):
                p.box(x+3, 40-y, 4, 5, GOLD)
        if i == 3:
            p.shape(DARK, (-1, 41), (16, 26), (23, 26), (41, 41))
            p.line(PAPER, 2, (20, 37), (20, 30))
        else:
            p.line(PAPER, 2, (1, 32), (38, 32))
    elif i == 4:
        p.line(INK, 3, (10, 5), (10, 36))
        p.shape(RED, (10, 5), (22, 8), (35, 5), (35, 22), (23, 25), (10, 22))
    elif i == 5:
        p.line(INK, 6, (6, 18), (8, 28), (20, 33), (33, 26), (33, 16), (26, 10), (14, 10))
        p.shape(RED, (3, 11), (18, 2), (18, 20))
    elif i == 6:
        for x, d in ((10, 1), (30, -1)):
            p.line(INK, 4, (x, 27), (x+23*d, 4))
            p.oval(x, 30, 7, 7, WINE)
            p.oval(x, 30, 3, 3, PAPER)
        p.oval(20, 17, 2.4, 2.4, GOLD)
    elif i == 7:
        p.box(3, 4, 34, 32, '996339', weight=2)
        for x in (7, 20, 33):
            p.line(PAPER, 2, (x, 6), (x, 34))
        p.line(GOLD, 3.5, (5, 32), (34, 7))
        p.line(GOLD, 3.5, (6, 7), (34, 32))
    else:
        for width, ink in ((10, INK), (6, '349755')):
            p.line(ink, width, (6, 19), (16, 30), (35, 8))
