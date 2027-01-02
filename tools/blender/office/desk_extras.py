# SPDX-License-Identifier: GPL-3.0-or-later
"""Alternative desk still lifes, measured against the same open book."""
from math import cos, pi, sin, tau
from random import Random

from office import props as t
from office.desk_clutter import type_lines
from office.props import B, C, G, M, P, T, lathe, ring


def correspondence(p):
    # Folded 14 by 21 cm sheets. Leave room on the right for the fountain pen.
    for j, angle in enumerate((-.11, .06, -.025)):
        sheet = G(p, j-1, j*3-3, 1+j*1.3, angle)
        B(sheet, 0, 0, 0, 104, 156, 1.2, ('bd9e6c', 'c6b792', 'eedaae')[j], .5)
    P(sheet, [(-50, -10, .7), (50, -10, .7)], .6, 'c4a880')
    ink = '49473d'
    for sign in (-1, 1):
        B(sheet, 0, -61+sign*7, .7, 87, .75, .1, 'a9774a')
    T(sheet, 0, -61, 1, 'PRIVATE', 9, ink)
    face = G(sheet, z=.6)
    for y, count in ((-44, 5), (-1, 6), (36, 3)):
        type_lines(face, -42, y, 83, count, 4.5, y+50)
    P(sheet, [(10+i, 57+3*sin(i*.63)-i*.19, 1) for i in range(30)], .58, ink)
    # Small oval half-rims and two folded tortoiseshell arms, lying lengthways.
    specs = G(sheet, -14, -1, 3, 1.36)
    specs.scale = (13 * 104 / (14 * 134),) * 3
    horn = M('542416', .23)
    glass = M('c1cfb4', .13)
    glass.node_tree.nodes['Principled BSDF'].inputs['Transmission Weight'].default_value = .93
    for s in (-1, 1):
        P(specs, [(s*64, 0, 7), (s*66, 0, 1), (-s*23, s*11, 1)], 1.35, t.gold)
        P(specs, [(-s*23, s*11, 1), (-s*39, s*10, 1), (-s*53, -s*6, 1)], 2.1, horn)
        frame = G(specs, s*34, 0, 7)
        frame.scale.y = .88
        C(frame, 0, 0, 0, 25, 1, glass, .35)
        ring(frame, 0, 0, 0, 26, 2, horn)
        ring(frame, 0, 0, 1.3, 26, 1, t.gold)
        B(frame, s*29, 0, 0, 8, 5, 3, t.gold, 1)
    P(specs, [(-9, -2, 7), (-4, -6, 9), (4, -6, 9), (9, -2, 7)], 2, t.gold)


def extension(p):
    # A narrow black desk extension. The receiver lies across a stepped cradle.
    q = G(p, 0, 1, 0, .13)
    bakelite = M('17191c', .22, .23)
    B(q, 0, 4, 9, 111, 130, 18, bakelite, 10)
    B(q, 0, 3, 15, 105, 124, 10, t.bronze, 5)
    B(q, 0, 2, 19, 101, 121, 13, bakelite, 6)
    for s in (-1, 1):
        B(q, s*26, -41, 30, 9, 38, 19, t.bronze, 4)
        ear = G(q, s*48, -42, 26)
        C(ear, 0, 0, 0, 21, 7, bakelite, 3)
        ring(ear, 0, 0, 7, 19, 1.5, t.gold)
        lathe(ear, 0, 0, 7, [(0, 0), (20, 0), (18, 11), (11, 23), (0, 24)], bakelite)
    P(q, [(-49, -42, 46), (-32, -42, 55), (32, -42, 55), (49, -42, 46)], 10, bakelite)
    P(q, [(53, -43, 44), (75, -43, 24), (77, -30, 9), (72, -17, 4),
          (61, -15, 4), (51, -23, 6)], 3, t.black)
    dial = G(q, 0, 16, 25)
    C(dial, 0, 0, 0, 45, 8, bakelite, 4)
    C(dial, 0, 0, 8, 40, 3, t.gold, .9)
    ring(dial, 0, 0, 11, 38, .9, t.bronze)
    ring(dial, 0, 0, 11, 18, 1.5, t.black)
    C(dial, 0, 0, 11, 15, 1, t.cream)
    T(dial, 0, 0, 12.3, '214', 9, '312924')
    for i in range(10):
        a = -.21-i*.54
        x, y = 29*cos(a), 29*sin(a)
        C(dial, x, y, 11, 6.6, 1, t.black)
        T(dial, x, y, 12.1, (i+1) % 10, 8, t.cream)
    B(dial, 28, 18, 14, 18, 6, 6, t.bronze, 1, .52)


def smoke(p):
    # Fluted brass dish, a partly smoked cigar and fresh flecks in the well.
    tray = G(p, -5, 7)
    lathe(tray, 0, 0, 0, [(0, 0), (39, 0), (53, 9), (54, 17), (49, 20),
                           (43, 20), (38, 8), (34, 5), (0, 5)], t.bronze)
    for r in (44, 51):
        ring(tray, 0, 0, 19, r, 1.6, t.gold)
    for i in range(32):
        a = i*tau/32
        B(tray, 48*cos(a), 48*sin(a), 20, 7, 3, 2, t.gold, .9, a)
    C(tray, 0, 0, 5, 36, 2, M('23413e', .2), .8)
    rng = Random(649)
    for _ in range(65):
        x, y = rng.gauss(-8, 8), rng.gauss(13, 6)
        B(tray, x, y, 8, rng.uniform(1, 6), 3, 2, rng.choice(('332b23', '867566', 'baa891')), .6, x)
    cigar = G(tray, 9, -10, 24, -.92)
    # A slim 1.7 cm cigar, just shorter than the 15 cm dish.
    cigar.scale = (14 * 108 / (15 * 99), .51, .51)
    cigar.rotation_euler.y = -.14
    stick = G(cigar)
    stick.rotation_euler.y = pi/2
    lathe(stick, 0, 0, 0, [(0, -47), (11, -47), (12, 36), (10, 43), (5, 47), (0, 47)], M('793922', .46, grit=94))
    for j in range(-44, 31, 15):
        P(stick, [(11.8*cos(i/6), 11.8*sin(i/6), j+i*.34) for i in range(39)], .45, '4b2416')
    for z, h, r, m in ((-52, 6, 11, 'b2a79c'), (-47, 2, 11.3, 'd05428'),
                       (7, 19, 12.4, t.gold), (10, 13, 12.7, '8c1920')):
        C(stick, 0, 0, z, r, h, m, .6)
    C(cigar, 16, 0, 12, 6, 1, t.gold)
    C(cigar, 16, 0, 13, 3.7, 1, '602420')


def rocks(p):
    # Cut crystal with a thick foot, amber meniscus and two melting ice cubes.
    glass = M('dbebdf', .095, .08)
    glass.node_tree.nodes['Principled BSDF'].inputs['Transmission Weight'].default_value = .91
    lathe(p, 0, 0, 0, [(0, 0), (42, 0), (47, 7), (51, 78), (50, 81),
                       (47, 81), (43, 15), (0, 15)], glass, 16)
    C(p, 0, 0, 15, 44, 27, M('a5460c', .14, .17, .19), 1, 32)
    ring(p, 0, 0, 42, 43, 1.3, M('ff9b28', .22, .17, .6))
    ring(p, 0, 0, 81, 49, 1, M('e5ebdb', .14, .68))
    for x, y, a in [(-16, -10, .3), (14, 13, -.5)]:
        t.ice(p, x, y, 49, 34, a)


def clip(p):
    # Folded bills peeking out from a sprung gold money clip.
    q = G(p, a=.29)
    # The long edge of each 15.6 by 6.6 cm note is folded in half.
    q.scale.y = (72 * 7.8 / 6.6) / 84
    for i in range(5):
        B(q, i-2, 0, .8+1.5*i, 72, 84, 1.5, ('9ba681', 'e1dcad')[i % 2], .5, .025*(i-2))
    face = G(q, 2, 0, 8, .05)
    ink = '284a39'
    for sign in (-1, 1):
        for x in (-28, 28):
            C(face, x, 32*sign, 0, 6, .6, ink)
            T(face, x, 32*sign, 1, '5', 8, t.cream)
        for d in (0, 3):
            P(face, [(-34+d, 0, 0), (-34+d, sign*(39-d), 0), (34-d, sign*(39-d), 0),
                     (34-d, 0, 0)], .6, ink)
        T(face, 0, sign*30, .5, 'FIVE', 6, ink)
    C(face, 0, 0, 0, 22, .8, ink)
    ring(face, 0, 0, 1, 19, .6, t.cream)
    B(q, 9, -2, 10, 57, 20, 4, t.gold, 2)
    B(q, 37, -2, 6, 5, 20, 11, t.gold, 2)
    for i in (-1, 1):
        B(q, 10, -2+7*i, 12, 50, .85, .6, t.bronze)
    # Keep the stamped denomination centred between the two ends of the band.
    stamp = G(q, 10, -2, 12)
    C(stamp, 0, 0, 0, 6, 1, t.bronze)
    T(stamp, 0, 0, 1, 'V', 8, t.cream)


EXTRAS = [(correspondence, 78), (extension, 96), (smoke, 82), (rocks, 77), (clip, 70)]
