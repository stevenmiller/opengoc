# SPDX-License-Identifier: GPL-3.0-or-later
"""Sculpted book props, photographed in the same light as the sitters."""
from math import cos, sin, tau

from portraits.render import Model
from reliefs import DARK, GOLD, STEEL, block, line, oval, slab

IVORY = 'fff4ce'
BRONZE = '965027'


def balance():
    # Turned stem, a pivoting arm with pierced ends and three cords per pan.
    m = Model()
    m.loft('efaa3a', [(4, 12, 6, 0), (6, 11, 6, 0), (7, 7, 5, 0), (9, 6, 4, 0),
                      (10, 3, 3, 0), (13, 2, 2, 0), (30, 1.3, 1.3, 0), (33, 2, 2, 0),
                      (39, 1, 1, 0)])
    m.bead(GOLD, 0, 0, 40, 2.3, 2.3, 2.9)
    m.bead(BRONZE, 0, -3, 34, 3.8, 1, 3.8)
    m.bead(IVORY, 0, -5, 34, 2.2, .9, 2.2)
    for sign in (-1, 1):
        m.cord(GOLD, [(0, -2, 34), (6*sign, -2, 35), (12*sign, -2, 33),
                      (17*sign, -2, 33)], [2.1, 1.7, 1.25, 1.4])
        x = 16*sign
        m.bead(GOLD, x, -2, 33, 1.8, 1, 1.8)
        for dx in (-7, 0, 7):
            m.cord(IVORY, [(x, -2, 32), (x+dx, -3, 18)], .58)
        m.loft('ca782e', [(12, .3, .3, -2), (13, 4, 3, -2), (15, 7, 5, -2),
                          (18, 8.5, 6, -2)], lambda a, b, c, t: (a+x, b, c))
        m.bead(GOLD, x, -4, 18, 8.9, 4.8, 1.35)
    m.place(55).location.z = -49


def blade():
    # Split the ground faces along a bright ridge, not a painted centre stripe.
    slab(DARK, 0, 2, [(-4, -4), (4, -4), (3.6, 10), (0, 22), (-3.6, 10)])
    slab('677d8d', 2, 1, [(0, -4), (3.4, -4), (3, 10), (0, 21)], .11)
    slab('f3fbff', 2, 1, [(-3.4, -4), (0, -4), (0, 21), (-3, 10)], .11)
    line(STEEL, 3.2, .43, (0, -3), (0, 17))
    block('471f16', 0, -12, 2, 5.4, 15, 3, 1)
    for j in range(4):
        block('a34c24', 0, -9-2.35*j, 5, 5, 1.7, 1, .42, .22)
    oval(GOLD, 0, -19, 4, 6.5, 4, 2, .78)
    line(BRONZE, 5, 1.85, (-7, -3), (-4, -5), (4, -5), (7, -3))
    line(GOLD, 7, 1.04, (-7, -2.5), (-4, -4.4), (4, -4.4), (7, -2.5))
    oval(GOLD, 0, -5, 6, 6, 5)
    oval('b5241a', 0, -5, 7, 3, 3)


def strongbox():
    # The open door swings to the left. View its inside with the bolts thrown.
    block('262935', 41, -26, 1, 46, 42, 6, 2)
    block('89939b', 41, -25, 7, 43, 39, 2, .96)
    block('3c4755', 41, -25, 9, 37, 34, 2)
    block('181828', 41, -25, 11, 34, 31, 1)
    block('595563', 41, -25, 12, 33, 1.6)
    for j in range(3):
        block('78966d', 36, -23+j*2.5, 13, 17, 2)
        block('ecd69b', 36, -23+j*2.5, 14, 4, 2)
    for j in range(4):
        block(GOLD, 32+j*6, -37, 13, 5.6, 5, 3, .8)
    slab(DARK, 14, 5, [(3,-46), (24,-42), (24,-8), (3,-3)], .9)
    slab('607886', 19, 2, [(5,-44), (22,-40), (22,-10), (5,-6)])
    for z in (-15, -35):
        block(STEEL, 23, z, 21, 4, 9, 2, .8)
    for z in (-14, -24, -34):
        block('bbc8cf', 5, z, 21, 6, 3.5, 2, .6)
    oval(DARK, 14, -24, 21, 13, 22)
    oval(GOLD, 14, -24, 22, 11, 19)
    oval('393342', 14, -24, 23, 8, 15)
    for i in range(3):
        a = i*tau/3
        line(STEEL, 25, .9, (14,-24), (14+5*cos(a),-24+9*sin(a)))
    oval(GOLD, 14, -24, 26, 4, 5)
