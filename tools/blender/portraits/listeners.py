# SPDX-License-Identifier: GPL-3.0-or-later
"""Shared emblems and the two groups of listening tabs."""
from math import cos, sin, tau

from controls import BLUE, DARK, GOLD, INK, PAPER, RED, WINE, money, solid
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


def bomb(b, p):
    b.block(-1, -1, 41, 41, '96582f')
    p.line(PAPER, 2, (19, 12), (19, 6), (24, 4), (32, 8))
    p.box(14, 9, 9, 7, GOLD)
    p.oval(18, 25, 13.5, 13.5, DARK, weight=2)
    p.line(BLUE, 3, (8, 26), (10, 20), (15, 16))
    p.oval(12, 19, 2, 2, PAPER, weight=.2)
    for j in range(8):
        p.line(GOLD, 1.7, (32, 8), (32+6*cos(j*tau/8), 8+6*sin(j*tau/8)))
    p.oval(32, 8, 3, 3, PAPER, RED)


def mark(i, b, p, sitter):
    """Crew, cash and iron: the map layers and listening keys share these."""
    b.block(-1, -1, 41, 41, ('9e7a59', '31524f', 'd7c8a4')[i])
    if i == 0:
        trio(sitter)
    elif i == 1:
        for j in range(3):
            y = 14-j*3
            p.shape('98b27d', (3, y), (31, y-4), (34, y+11), (6, y+16))
        p.line(PAPER, 3, (11, 8), (14, 22))
        p.oval(25, 24, 12, 12, 'bf7623')
        p.oval(24, 23, 11, 11, 'ffe3a3')
        money(p, 24, 23, .59)
    else:
        solid(reliefs.kill, scale=1.12)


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
