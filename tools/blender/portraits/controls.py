# SPDX-License-Identifier: GPL-3.0-or-later
"""Square and round inset illustrations. Coordinates use a forty-unit paper square."""
from math import cos, sin, tau
from pathlib import Path
import sys

import bpy

sys.path.append(str(Path(__file__).resolve().parents[2]/'ui_art'))
import dollar
import reliefs

INK, PAPER, GOLD, RED = '302323', 'fff1cf', 'f1be48', 'd43a23'
BLUE, LIGHT, WINE, DARK = '486879', 'e2ebe8', '76352c', '202739'


def solid(draw, x=20, y=20, scale=1, angle=0):
    before = set(bpy.context.scene.objects)
    draw()
    for item in set(bpy.context.scene.objects) - before:
        item.location.x, item.location.z = x, -y
        item.scale = (scale,)*3
        item.rotation_euler.y = angle


def field(p, tone='c1a278', rim='ead6a2', roundel=False):
    p.block(-1, -1, 41, 41, tone)
    if roundel:
        for size, colour in ((19, '99704c'), (17.8, rim), (15.6, tone)):
            p.oval(20, 20, size, size, colour, weight=.8)
        p.line(PAPER, 1, (5, 12), (9, 7), (15, 4))
    else:
        p.box(1, 1, 38, 38, rim)
        p.box(3, 3, 34, 34, tone)
        p.line(PAPER, .9, (2, 35), (2, 2), (36, 2))


def memo(p, x=9, y=6, scale=1):
    def poly(points, colour, outline=INK):
        p.shape(colour, *((x+u*scale, y+v*scale) for u, v in points), ink=outline)
    poly([(2, 3), (23, 0), (26, 28), (6, 31)], '806247')
    poly([(0, 2), (21, 0), (24, 26), (3, 28)], PAPER)
    for i in range(5):
        p.line(WINE if not i else INK, (2 if not i else 1.1)*scale,
               (x+(4+i*.4)*scale, y+(6+4*i)*scale), (x+(17-i%2*5)*scale, y+(5+4*i)*scale))
    p.oval(x+20*scale, y+21*scale, 5*scale, 5*scale, RED)
    p.oval(x+20*scale, y+21*scale, 2*scale, 2*scale, GOLD, WINE)


def money(p, x=20, y=20, scale=1):
    for colour, width, bias in ((INK, 5.6, 0), (GOLD, 3.2, 0), (PAPER, 1, -.7)):
        for points in (dollar.bowls(0, 0, 7.3, -10), dollar.bar(0, 0, 10)):  # the bar last, in front
            p.line(colour, scale*width, *((x+u*scale+bias, y+v*scale+bias) for u,v in points))


def dial(p, colour):
    field(p, colour, roundel=True)
    for i in range(12):
        u, v = sin(i*tau/12), cos(i*tau/12)
        p.line(INK, .88, (20+13*u, 20+13*v), (20+15*u, 20+15*v))
    p.line('fff1ce', 1.5, (10, 14), (13, 11), (18, 9))


def graph(p):
    for i, (h, ink) in enumerate(((9, BLUE), (17, RED), (13, GOLD), (24, '4e8361'))):
        p.box(7+i*7, 33-h, 5.5, h, ink)
    p.line(INK, 2.8, (6, 20), (16, 10), (23, 14), (32, 6))
    p.line(RED, 1.6, (6, 20), (16, 10), (23, 14), (32, 6))


def book(p):
    p.box(3, 10, 34, 23, WINE, weight=1.5)
    for sign in (-1, 1):
        def at(u, v):
            return (20+u*sign, v)
        p.shape(PAPER, at(0, 11), at(7, 7), at(15, 7), at(15, 28), at(7, 28), at(0, 31))
        p.line('ad8156', 1.3, at(1, 12), at(1, 29))
        for i in range(4):
            y = 12+i*4
            p.line(WINE if not i else INK, 1.6 if not i else 1,
                   at(4, y+1.5), at(8, y), at(13, y))
    p.shape(RED, (23, 17), (26, 16), (26, 33), (24, 31), (22, 34), weight=.75)


def privacy(p, sitter):
    # A low hat and a turned-up collar frame the eyes. Keep the bright finger
    # against the dark lapel so the gesture reads on the smaller card too.
    sitter(20, 36, .38, 0, -.22).rotation_euler.x = .13
    p.shape(DARK, (6, 15), (12, 13), (29, 12), (34, 15), (28, 17), (11, 19))
    p.line('c48332', 1.5, (10, 14), (27, 11))
    p.shape('192033', (11, 18), (28, 16), (28, 20), (19, 22), (13, 21))
    for x in (14, 21):
        p.shape(PAPER, (x, 18.4), (x+4, 18.7), (x+1, 20.5), ink=PAPER, weight=.4)
    p.line(WINE, 1.4, (15, 24), (22, 24))
    for points in (((7, 21), (19, 29), (20, 36), (10, 31)),
                   ((32, 19), (30, 31), (20, 36), (22, 27))):
        p.shape(DARK, *points)
        p.line(BLUE, 1.3, points[0], points[-1])
    p.shape('c27a58', (16, 27), (23, 27), (26, 31), (23, 36), (18, 36), (15, 31))
    for x in (24, 21):
        p.line(INK, 3.8, (x, 29), (x+1, 31))
        p.line('f1ad78', 2.2, (x, 29), (x+1, 31))
    for ink, weight in ((INK, 5.2), ('f7be86', 3.2)):
        p.line(ink, weight, (17.5, 22.5), (18, 31))
    p.line(PAPER, 1, (17, 22.5), (17.2, 27))
    for radius, colour in ((15.6, INK), (16.8, 'ead6a2'), (18, INK)):
        p.line(colour, 1.6, *((20+radius*sin(j*.1), 20+radius*cos(j*.1)) for j in range(-11, 12)))


def repeat(p):
    # A clockwise arrow with its point turned back towards the tapered tail.
    path = [(20+10*cos(a/100), 20+10*sin(a/100)) for a in range(8, 525, 10)]
    for colour, width in ((INK, 6.4), (RED, 4)):
        p.line(colour, width, *path)
    p.shape(RED, (19, 15), (28, 6), (32, 19), weight=1.4)
    p.line('ffb165', .9, (11, 20), (13, 15), (17, 12), (21, 12))
    p.line(INK, 2.5, (20, 8), (20, 19))
    p.line(PAPER, 1, (20, 8), (20, 18))


def motor(p):
    p.shape(DARK, (4, 27), (4, 20), (10, 18), (13, 10), (26, 10), (31, 18), (36, 20), (36, 27))
    for x in (12, 21):
        p.box(x, 12, 7, 6, LIGHT)
    for x in (10, 29):
        p.oval(x, 27, 5, 5, INK, PAPER)
        p.oval(x, 27, 2, 2, GOLD)
    p.line(PAPER, 1, (5, 21), (34, 21))


# First 22 wells follow paintings.OFFICE. The remaining reliefs have their own rims.
def control(i, b, p, sitter):
    circle = 8 <= i <= 19 or i >= 24
    field(b, 'dbca9f' if i not in (3, 6, 13, 23) else BLUE, roundel=circle)
    if i == 1:
        graph(p)
    elif i == 5:
        book(p)
    elif i in (2, 9, 11, 29):
        memo(p, 10, 8, .78) if circle else memo(p)
    elif i in (3, 6):
        money(p, scale=.9)
    elif i in (7, 14, 20):
        motor(p)
    elif i == 10:
        p.shape(RED, (16, 8), (24, 8), (22, 23), (18, 23))
        p.oval(20, 28, 3, 3, RED)
    elif i == 13:
        sitter(20, 37, .36, 0, .39)
        p.line(GOLD, 1.2, (6, 29), (11, 34), (20, 37), (29, 34), (34, 29))
    elif i in (15, 23):
        solid(reliefs.kill, scale=.83 if i == 15 else 1.03)
    elif i in (16, 17, 18, 19):
        dial(p, 'be271d' if i%2 else 'f3e4bf')
    elif i == 21:
        # Bidirectional exchange, with two distinct arrowheads at small size.
        field(b, DARK)
        p.shape(GOLD, (6, 10), (23, 10), (23, 5), (35, 13), (23, 21), (23, 16), (6, 16))
        p.shape(PAPER, (34, 24), (17, 24), (17, 19), (5, 27), (17, 35), (17, 30), (34, 30))
    elif i == 22:
        for j in range(3):
            b.line(WINE, 1.3, (5+j*2, 24+j*3), (10+j, 21+j*3))
        solid(reliefs.fire, scale=1.05)
    elif i in (24, 25):
        # Centre the check on the dial and leave paper between its long
        # stroke and the bezel, even with the compact pressed ring.
        path = [(12.5, 19), (18, 26.25), (27.5, 13.75)] if i == 24 else [(12, 12), (28, 28)]
        for ink, width in ((INK, 6.3), ('35855a' if i == 24 else RED, 4)):
            p.line(ink, width, *path)
            if i == 25:
                p.line(ink, width, (28, 12), (12, 28))
    elif i in (26, 27):
        d = 1 if i == 26 else -1
        p.shape(WINE, (20-10*d,20), (20+3*d,9), (20+3*d,16), (20+10*d,16),
                (20+10*d,24), (20+3*d,24), (20+3*d,31))
    elif i == 28:
        money(p, scale=.68)
    elif i == 30:
        p.shape(RED, (10, 25), (20, 11), (30, 25), (20, 21))
    elif i == 31:
        privacy(p, sitter)
    elif i == 33:
        repeat(p)
    elif i == 32:
        p.oval(20, 20, 11, 11, PAPER)
        p.line(INK, 2, (20, 11), (20, 20), (26, 23))
