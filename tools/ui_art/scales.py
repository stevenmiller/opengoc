# SPDX-License-Identifier: GPL-3.0-or-later
"""Balanced brass scales standing on a leather volume."""
from math import hypot

from .board import Board


CROPS = {'P1': (-210, 17, 1870, 1034), 'P2': (42, 20, 1368, 756)}
BRASS = '4a2d18 795127 b07b31 f1c365 97632b'
DARK = '462817 71451c 95662a 63401f'


def book(p):
    w = p.wash
    p.oval('594420', 715, 969, 670, 70, soft=42, opacity=184)
    w('3b1915 69271b 492017', [(122, 947), (1298, 856), (1343, 927),
                               (964, 1042), (144, 977)], bend=.05)
    w('8b5d33 d9b071 f3d393 cd9753', [(876, 838), (1316, 746), (1298, 831),
                                      (1317, 913), (940, 1018)], down=.42, bend=.04)
    for i in range(9):
        y = 851+17*i
        w('ffe0a2' if i%3 else '805228', [(982, y), (1288, y-89), (1158, y-47),
                                          (987, y+7)], opacity=119)
    w('491a15 873a26 62241c', [(135, 772), (462, 671), (1326, 712), (1340, 742),
                               (969, 873), (114, 831)], bend=.06)
    w('ad693c', [(133, 774), (939, 827), (1309, 720), (966, 846), (131, 793)])
    w('7c3021 461917 341914', [(151, 769), (977, 833), (940, 882), (945, 974),
                               (969, 1040), (131, 981), (91, 935), (89, 847)], down=1, bend=.15)
    for x in (146, 366, 648, 910):
        y = 771+.076*(x-146)
        for n, ink in [(-14, '3f1710'), (0, '945024 d1974e 6c341b'), (30, 'c59355 b27335 6f301c')]:
            w(ink, [(x+n+40, y-8), (x+n, y+21), (x+n-21, y+106), (x+n-11, y+198),
                    (x+n+5, y+205), (x+n-5, y+111), (x+n+12, y+23), (x+n+62, y-6)], bend=.29)
    p.oval('240f09', 704, 741, 366, 45, soft=25, opacity=201)


def pillar(p):
    # Turn the post and foot from horizontal sections, with a raised lip
    # catching the window light at the shoulder of each step.
    def turn(y, radius, depth, lower, height):
        p.wash(BRASS, [(725-radius, y), (725+radius, y), (725+lower, y+height),
                       (725+.69*lower, y+height+depth), (725, y+height+1.3*depth),
                       (725-.69*lower, y+height+depth), (725-lower, y+height)], bend=.24)
        p.oval(DARK, 725, y, radius, depth)
        p.oval('93632a f8cd75 9c692b', 725, y-3, radius-.5, depth*.8)

    turn(705, 207, 33, 238, 34)
    turn(658, 159, 29, 201, 46)
    turn(608, 69, 17, 132, 50)
    turn(581, 63, 12, 75, 20)
    turn(493, 41, 10, 53, 86)
    turn(471, 57, 10, 64, 20)
    turn(227, 32, 9, 51, 237)
    turn(216, 44, 8, 48, 20)
    turn(64, 32, 9, 38, 151)
    p.wash('ffda88', [(734, 272), (747, 359), (754, 454), (735, 460)], opacity=156)
    p.oval(BRASS, 725, 69, 45, 44)
    p.oval('ffdb80', 743, 54, 12, 10)


def beam(p, side):
    def paint(ink, *pts):
        p.wash(ink, [(725+side*x, y) for x, y in pts], bend=.31)

    paint(DARK, (0, 149), (167, 108), (338, 155), (392, 140), (395, 184),
          (305, 205), (177, 155), (0, 212))
    paint('855422 c99444 865421', (0, 136), (165, 93), (332, 147), (397, 127),
          (387, 171), (323, 185), (157, 139), (0, 192))
    paint('edc16e', (81, 117), (161, 91), (275, 126), (166, 108))
    x = 725+side*394
    p.oval(BRASS, x, 148, 39, 38)
    p.oval('f6c96d', x+11, 134, 12, 9)


def chain(p, x, dx):
    # Alternate broad and edge-on links along the sloping suspender.
    length = hypot(dx, 335)
    u, v = dx/length, 335/length
    for i in range(11):
        def link(offset, a, b, paint):
            points = []
            for t, s in [(0, -b), (a, -b), (a, b), (-a, b), (-a, -b)]:
                points.append((x+dx*i/10+t*u-(s+offset)*v, 209+33.5*i+t*v+(s+offset)*u))
            p.wash(paint, points, bend=.43, soft=.8)

        if i%2:
            link(0, 27, 6, DARK)
            link(-2, 20, 3, 'b7843a')
        else:
            link(0, 27, 15, DARK)
            link(0, 16, 6, 'cbb278')
            link(-10, 14, 4, 'd39843')


def pan(p, x):
    p.wash(DARK, [(x-213, 532), (x-149, 617), (x-64, 638), (x+87, 636),
                  (x+149, 613), (x+211, 532)], bend=.39)
    p.wash('452915 68461c a47227 d59b42 70441d', [(x-213, 530), (x-155, 597), (x-76, 621),
                                                  (x+74, 624), (x+152, 602), (x+215, 530)], bend=.31)
    p.oval(BRASS, x, 534, 218, 33)
    p.oval('72471c d39b47 865020 553517', x, 531, 204, 23)
    p.oval('f5ce82', x+54, 558, 89, 5)
    p.wash('f4c86e', [(x+53, 569), (x+122, 566), (x+74, 601), (x+37, 608)], opacity=130)
    for dx in (-167, 167):
        chain(p, x, dx)
    p.oval(DARK, x, 196, 25, 25)
    p.oval('b19a66', x, 197, 12, 13)


def illustration(crop=None):
    p = Board([162, 162, 118], [190, 185, 140])
    p.oval('f7dfab', 782, 355, 512, 491, soft=192, opacity=176)
    book(p)
    pillar(p)
    for side in (-1, 1):
        pan(p, 725+side*394)
        beam(p, side)
    p.wash(DARK, [(653, 113), (794, 107), (789, 209), (661, 216)])
    p.wash(BRASS, [(660, 107), (785, 104), (778, 201), (670, 203)])
    p.oval('845124 bd8d42', 727, 155, 37, 41)
    return p.finish(CROPS[crop] if crop else None)
