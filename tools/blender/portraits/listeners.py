# SPDX-License-Identifier: GPL-3.0-or-later
"""Sort-key illustrations and the two groups of listening tabs."""
from math import cos, sin, tau

from controls import BLUE, DARK, GOLD, INK, PAPER, RED, WINE, money, solid
import hardware
import reliefs
from portraits import render as portrait


def trio(sitter):
    sitter(7, 41, .43, 4, .52, 12)
    sitter(33, 41, .43, 6, -.48, 12)
    sitter(20, 43, .47, 0, .14, -12)


def fist(p):
    p.shape('b96739', (7, 17), (11, 29), (12, 34), (28, 32), (29, 26),
            (35, 14), (28, 8), (11, 9), weight=1.6)
    for i, y in enumerate((8, 5, 6, 9)):
        x = 6+i*7
        p.shape('edac73', (x, y+3), (x+3, y), (x+7, y+1), (x+8, y+10), (x+4, y+13), (x, y+11))
        p.line(PAPER, 1, (x+1, y+4), (x+3, y+2), (x+5, y+2))
    p.shape('efa774', (10, 27), (5, 23), (4, 16), (10, 12), (21, 14),
            (22, 18), (19, 21), (12, 20), (15, 24), weight=1.6)
    p.line(WINE, 1.5, (21, 21), (20, 25), (16, 27))
    p.shape(PAPER, (10, 31), (30, 28), (31, 35), (11, 38))
    p.oval(26, 32, 1.5, 1.5, GOLD)


def mind(p):
    # A side view. The small ribbed cerebellum sits behind the brain stem.
    p.shape('b56644', (16, 20), (29, 23), (26, 29), (28, 36), (23, 36), (20, 29))
    p.oval(30, 26, 6, 5, 'cf8150')
    for j in range(3):
        p.line('784137', 1, (27+j, 30-j*2), (34+j, 28-j*2))
    p.shape('e9ac84', (3, 17), (4, 12), (8, 10), (10, 7), (16, 6), (20, 4),
            (26, 5), (29, 8), (33, 9), (36, 14), (38, 20), (36, 24), (30, 25),
            (23, 27), (17, 30), (13, 28), (11, 24), (6, 24), (3, 21), weight=1.8)
    for path in (((4, 18), (8, 16), (8, 13), (12, 11)),
                 ((11, 23), (15, 20), (22, 20), (25, 17), (30, 17)),
                 ((16, 7), (18, 11), (14, 14), (14, 17)),
                 ((23, 7), (22, 12), (25, 14)),
                 ((31, 11), (29, 14), (33, 18), (33, 21)),
                 ((17, 26), (20, 23), (25, 23), (28, 20))):
        p.line(WINE, 2, *path)
        p.line('ffe4b8', 1.5, *((x-1.2, y-1.2) for x, y in path))
    p.line(PAPER, 1.6, (6, 14), (12, 8), (15, 8))


def blaze(b, p):
    b.block(-1, -1, 41, 41, '6b392b')
    for x, y, r in ((4, 14, 7), (29, 10, 11), (35, 16, 10)):
        b.oval(x, y, r, r, '473741', weight=.5)
    b.shape('cb4920', (1, 23), (3, 5), (11, 14), (18, 4), (23, 14), (36, 3), (39, 25))
    p.shape(DARK, (0, 24), (22, 17), (40, 24), (40, 41), (0, 41))
    p.shape('68352b', (1, 25), (21, 19), (21, 41), (1, 41))
    for x in (4, 10, 16, 25, 31):
        y = 24+abs(x-20)//4
        p.box(x, y, 3.6, 7, 'ef7726')
        p.line('fff291', 1.45, (x+2, y+1), (x+2, y+4))
        p.box(x, y+9, 3.6, 7, '271e29')
    p.line(INK, 3, (0, 23), (21, 16), (40, 23))
    p.line('eb9f4e', 1, (0, 22), (21, 15), (40, 22))
    for x, y, h in ((9, 20, 14), (29, 20, 17), (19, 17, 14)):
        p.shape('ff7d17', (x-6, y), (x-5, y-7), (x-2, y-4), (x+1, y-h),
                (x+4, y-8), (x+6, y-10), (x+5, y), ink=RED)
        p.shape('fff7ae', (x-4, y), (x-3, y-5), (x, y-3), (x+2, y-9), (x+4, y), ink=GOLD)
    for x, y in ((7, 4), (14, 3), (25, 6), (36, 7)):
        p.line(GOLD, 1.4, (x, y), (x+1, y-2))


def skill(i, b, p, sitter):
    b.block(-1, -1, 41, 41, ('466879', '9e7a59', '31524f', 'd7c8a4', '75362e',
                              '7e9181', '282438', '96582f', '763b27', '927752', '394852')[i])
    if i == 0:
        mind(p)
    elif i == 1:
        trio(sitter)
    elif i == 2:
        for j in range(3):
            y = 14-j*3
            p.shape('98b27d', (3, y), (31, y-4), (34, y+11), (6, y+16))
        p.line(PAPER, 3, (11, 8), (14, 22))
        p.oval(25, 24, 12, 12, 'bf7623')
        p.oval(24, 23, 11, 11, 'ffe3a3')
        money(p, 24, 23, .59)
    elif i == 3:
        solid(reliefs.kill, scale=1.12)
    elif i == 4:
        hardware.knuckles()
        p.shape(PAPER, (10, 31), (29, 29), (31, 36), (11, 38))
        p.oval(26, 33, 1.6, 1.6, GOLD)
    elif i == 5:
        solid(hardware.blade, scale=1.07, angle=.78)
    elif i == 6:
        blaze(b, p)
    elif i == 7:
        p.line(PAPER, 2, (19, 12), (19, 6), (24, 4), (32, 8))
        p.box(14, 9, 9, 7, GOLD)
        p.oval(18, 25, 13.5, 13.5, DARK, weight=2)
        p.line(BLUE, 3, (8, 26), (10, 20), (15, 16))
        p.oval(12, 19, 2, 2, PAPER, weight=.2)
        for j in range(8):
            p.line(GOLD, 1.7, (32, 8), (32+6*cos(j*tau/8), 8+6*sin(j*tau/8)))
        p.oval(32, 8, 3, 3, PAPER, RED)
    elif i == 8:
        sitter(19, 55, .76, 3, -.2, hat=False)
        p.line(INK, 1.9, (8, 15), (15, 17))
        p.line(INK, 1.9, (20, 17), (28, 14))
        for x in (3, 32):
            p.line(GOLD, 1.5, (x, 4), (x+3, 9))
    elif i == 9:
        for y in (29, 33, 37):
            b.line('cfae78', 1, (1, y), (39, y))
        hardware.saloon()
    else:
        sitter(26, 42, .49, 0, -.74)
        p.block(-1, 0, 13, 41, '564136')
        for j in range(7):
            p.box(-1, j*6, 13+j%2*5, 6, 'a3724a')
        p.shape('e6a171', (11, 27), (17, 27), (20, 32), (21, 37), (18, 38), (13, 34))
        for y in (27, 29, 31, 33):
            p.line(INK, 2.8, (11, y), (16, y))
            p.line('f2b580', 1.6, (11, y), (16, y))


def receiver(booth):
    # Mouthpiece and ear cap touch the face. The palm goes behind the bow;
    # four fingers curl back over it, with a thumb crossing from below.
    m = portrait.Model()
    m.cord(DARK, [(28, -16, -7), (24, -17, 7), (20, -18, 14)], [7.5, 6.4, 5.2])
    m.cord(PAPER, [(22, -18, 10), (20, -18, 14)], 5.5)
    m.cord('bf7045', [(20, -18, 14), (18, -18, 20)], [4, 5.6])
    m.bead('ba6638', 20, -17, 20, 5, 4, 5)
    m.cord('101622', [(8, -21, 19), (14, -22, 16), (19, -22, 19),
                      (24, -22, 26), (25, -22, 32)], 2.9)
    for x, z in ((7, 19), (24, 31)):
        m.bead('141422', x, -21, z, 4.5, 4, 5)
        m.bead('6c5941', x, -24, z, 2.8, 2, 3.6)
        m.bead('161422', x, -25, z, 2.1, 2, 2.8)
        m.bead('858075', x-1, -27, z+1, .55, .3, .92)
    for i in range(4):
        x, z = 17.5-i, 24.5-i*2.06
        m.cord('e7a06a', [(x, -24, z), (x+2, -26, z+.4), (x+6, -26, z-1), (x+7, -23, z-3)],
               [1, 1.19, 1.2, 1.05])
        m.bead('f4b981', x, -24, z, 1, 1, 1)
    m.cord('df9769', [(15, -18, 16), (14, -20, 20), (15, -23, 22)], [2.8, 2.3, 1.5])
    m.bead('ecab81', 15, -23, 22, 1.5, 1.5, 1.7)
    phone = m.place(3 if booth else 0)
    phone.location.z = -55 if booth else -56
    if booth:
        phone.scale = (.8,)*3


def listener(i, b, p, sitter):
    active, slot = divmod(i, 6)
    band = ('e82118', '14bb49', '266ce2', 'f69d0f', 'fff3ca', 'd5bc84')[slot]
    b.block(-1, -1, 35, 57, '987359' if active else '756454')
    for x in range(1, 34, 6):
        b.line('c39765', .7, (x, 2), (x, 54))
    if slot == 5:
        b.box(2, 1, 30, 54, WINE, weight=2)
        b.box(5, 4, 24, 7, PAPER)
        b.box(6, 13, 22, 38, BLUE)
        b.line(INK, 2, (17, 13), (17, 51))
        for y in (26, 39):
            b.line(INK, 2, (6, y), (28, y))
        if active:
            sitter(16, 57, .51, 0, -.94)
        else:
            sitter(11, 55, .46, 0, .66)
    else:
        sitter(17, 57, .66, 0, -.95)
        # The band and lapel are printed accents, identical in shape across gangs.
        p.shape(band, (4, 16), (29, 12), (30, 16), (3, 20), weight=.65)
        if not active:
            p.shape(band, (9, 54), (26, 43), (31, 45), (16, 56), weight=.8)
    if active:
        receiver(slot == 5)
        p.line(INK, 1.5, (9 if slot == 5 else 7, 40), (6, 47), (10, 51), (10, 56))
