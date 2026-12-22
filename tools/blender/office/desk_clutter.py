# SPDX-License-Identifier: GPL-3.0-or-later
"""Lower layer of the organiser desk, in the same studio units as desk_props.py."""
from math import cos, pi, sin, tau
from random import Random

from office import props as t
from office.props import B, C, G, M, P, T, lathe, ring


def type_lines(p, x, y, width, rows, pitch, seed):
    """Uneven lines of ink, with a short final line and ragged word spaces."""
    rng = Random(seed)
    ink = M('514839')
    for line in range(rows):
        end = width * (.58 if line == rows-1 else rng.uniform(.89, 1))
        at = 0
        while at < end-2:
            word = min(end-at, rng.uniform(6, 19))
            B(p, x+at+word/2, y+pitch*line, .1, word, rng.uniform(.6, 1.25), .17, ink)
            at += word+2.1


def folder(p):
    # A buff tab and the corners of two carbons stick out from the statement.
    file = G(p, 0, 1, 0, -.18)
    board = M('c59255', grit=84)
    B(file, 0, 0, 1, 150, 144, 2, board, .85)
    B(file, -41, -72, 1, 53, 17, 2, board, .8)
    T(file, -42, -76, 2.1, 'ACCOUNTS', 5, '513724')
    B(file, 0, 1, 3, 142, 139, 1, '875731', .4, .035)
    B(file, -2, 0, 4, 134, 134, 1, 'a09979', .4, -.045)
    page = G(file, 2, -3, 5, .1)
    B(page, 0, 0, -.5, 130, 134, 1, M('e5d7af', grit=87), .4)
    T(page, 1, -52, .1, 'STATEMENT', 9, '3e3930')
    B(page, 0, -46, .1, 109, 1, .2, '8b5942')
    type_lines(page, -50, -37, 101, 4, 5, 7)
    type_lines(page, -50, -11, 96, 9, 5, 27)
    T(page, 26, 49, .4, 'PAID', 12, '994132', -.27)
    # Bent steel clip gripping the top corner.
    P(page, [(-54, -68, -2), (-53, -70, 0), (-52, -68, 1), (-51, -50, 1),
             (-49, -48, 1), (-46, -48, 1), (-44, -50, 1), (-45, -68, 1), (-46, -69, -1)],
      .83, M('bab6a5', .25, .87))
    specs = G(page, -7, 14, 3, -.32)
    specs.scale = (13 * 150 / (21 * 110),) * 3
    frame = M('9d672d', .27, .74)
    horn = M('41251c', .24)
    glass = M('d6e7d5', .08)
    glass.node_tree.nodes['Principled BSDF'].inputs['Transmission Weight'].default_value = .96
    for sign in (-1, 1):
        x = sign*28
        P(specs, [(sign*51, 0, 6), (sign*55, 1, 4), (sign*54, sign*4, 0),
                  (-sign*19, sign*9, 0)], 1.12, frame)
        P(specs, [(-sign*15, sign*9, 0), (-sign*27, sign*10, 0), (-sign*35, sign*6, 0),
                  (-sign*42, -sign*5, 0)], 1.9, horn)
        C(specs, x, 0, 5, 21, .9, glass, .32)
        ring(specs, x, 0, 5.6, 21.5, 1.6, horn)
        ring(specs, x, 0, 6.7, 21.5, .65, frame)
        B(specs, 51*sign, 0, 6.5, 6, 4, 3, frame, 1)
    P(specs, [(-7, -1, 6), (-4, -5, 7), (0, -6, 8), (4, -5, 7), (7, -1, 6)], 1.5, frame)


def newspaper(p):
    # Three-to-two fold. Set the type on the shorter page rather than
    # stretching a square print to the new proportions.
    q = G(p, 0, 0, 0, .13)
    for i, colour in enumerate(('8d8064', 'b6aa89', 'aaa285', 'c9bda0', 'ded1b0')):
        B(q, 0, 1-i*.5, .6+i*1.2, 165, 110, 1.2, colour, .53, .025*sin(i*3+1))
    page = G(q, 0, -1, 6, .025*sin(13))
    ink = '302f2a'
    for dx in (-.6, 0, .6):
        T(page, -4+dx, -38, .2, 'THE DAILY', 18, ink)
    ring(page, 65, -38, .4, 8, .75, ink)
    T(page, 65, -38, .5, '5c', 8, ink)
    for y, weight in [(-50, .7), (-27, 1.8), (-24, .5), (-4, .7)]:
        B(page, 0, y, .12, 152, weight, .2, ink)
    T(page, 0, -14, .15, 'LATE EDITION', 16, ink)
    for x in (-65, 65):
        T(page, x, -14, .3, '*', 14, ink)
    B(page, -38, 15, .2, 73, 31, .26, 'aba58b')
    rng = Random(15)
    for i in range(11):
        h = rng.uniform(11, 29)
        B(page, -71+6.6*i, 30-h/2, .5, 6.5, h, .2, ink)
        for j in range(1, int(h/4)):
            B(page, -72+6.6*i, 30-4*j, .7, 1.5, 1.8, .2, 'd2c5a1')
    type_lines(page, -74, 34, 73, 4, 3.5, 11)
    type_lines(page, 3, 0, 72, 14, 3.5, 12)
    P(page, [(-76, 50, .3), (76, 50, .3)], .66, ink)
    P(page, [(-79, 53, -1), (79, 53, -1)], 1.9, 'd6c7a4')


def matches(p):
    # A discarded ace under the matchbook. Raise the book and loose
    # sticks together so they still cast contact shadows on the card.
    card = G(p, -7)
    # The ace and book share the same exposure. Match the two card axes
    # independently: 6.3 by 8.9 cm beside the 4 cm matchbook.
    card.scale = (6.3 * 43 / (4 * 68), 8.9 * 43 / (4 * 98), 1)
    t.card(card, 0, 0, -.08, 0, 'A', False)
    p = G(p, z=1.5)
    q = G(p, 12, -5, 0, .38)
    B(q, 0, 0, 3, 42, 54, 6, 'ac9063', 1.6)
    B(q, 0, 0, 6, 43, 55, 1.4, '802a24', .6)
    for y in (-24, 14):
        B(q, 0, y, 7, 40, 1.5, .4, 'd7ac61')
    B(q, 0, 21, 7, 39, 8, .5, M('462c22', grit=110))
    ring(q, 0, -10, 7, 10, .86, t.cream)
    T(q, 0, -10, 7, 'M', 14, t.cream)
    T(q, 0, 7, 7, 'CLUB', 8, t.cream)
    for x, y, a in [(-32, -8, 1.24), (-13, 33, -.42)]:
        stick = G(p, x, y, 1.5, a)
        B(stick, 0, 0, 0, 33, 2.6, 2.6, 'd69f58', .45)
        P(stick, [(15, 0, 0), (19, 0, 0), (23, -1, .5)], 1.53, '532e17')
        C(stick, 23, -1, -1.4, 2.5, 3.8, '27231d', 1.3)


def change(p):
    copper, nickel = M('a2603c', .44, .63), M('b8ac99', .41, .76)
    for x, y, z, a, m in [(-7, -6, 0, .3, nickel), (12, -19, 0, .8, copper),
                           (-11, 25, 0, -.65, nickel), (5, 7, 2.7, -.4, copper)]:
        q = G(p, x, y, z, a)
        C(q, 0, 0, 0, 11, 2.6, m, .6)
        # Leave dark tarnish inside the milling and the stamped numerals.
        patina = M('615849' if m == nickel else '66371e', .53, .42)
        C(q, 0, 0, 2.6, 9, .3, patina)
        ring(q, 0, 0, 2.6, 9.6, .87, m)
        C(q, 0, 0, 2.9, 7.6, .25, m)
        for j in range(16):
            C(q, 8.2*cos(j*tau/16), 8.2*sin(j*tau/16), 2.9, .54, .45, m, .1, 8)
        T(q, 0, 0, 3.3, '5' if m == nickel else '1', 13, patina)


def whisky(p):
    p.scale = (.77,)*3
    t.drink(p, 0, 0)


def telephone(p):
    p.scale = (.92,)*3
    t.telephone(p, -4, 6, .2, loop=True)


def pad(p):
    q = G(p, -9, 0, 0, -.21)
    B(q, 0, 0, 2, 102, 147, 4, '412419', 1)
    B(q, 0, 0, 9, 99, 145, 11, 'b9a886', 1.2)
    page = G(q, 0, 0, 15, .03)
    B(page, 0, 0, 0, 99, 145, 1, 'eddfb5', .38)
    for i in range(16):
        B(page, 0, -47+i*7.4, .6, 98, .55, .1, '829e9c')
    B(page, -34, 0, .7, .82, 143, .2, 'b96c5d')
    B(q, 0, -67, 15, 102, 15, 4, M('5c2625', grit=45), 1.3)
    rng = Random(29)
    for i in (0, 1, 2, 4, 5, 6, 7):
        P(page, [(-29+1.5*j, -50+i*7.4+sin(j*2.6)*rng.uniform(.5, 2), 1)
                 for j in range(rng.randrange(14, 41))], .46, '3d4545')
    pencil = G(q, 24, 1, 20, .38)
    axis = G(pencil)
    axis.rotation_euler.x = pi/2
    C(axis, 0, 0, -58, 4.6, 112, M('b87722', .35), .3, 6)
    C(axis, 0, 0, -68, 4.7, 11, M('c2bda8', .26, .72), .4)
    C(axis, 0, 0, -75, 4.1, 7, 'ad5750', .8)
    lathe(axis, 0, 0, 54, [(4.6, 0), (1.2, 12)], 'dcb783', 6)
    lathe(axis, 0, 0, 66, [(1.2, 0), (.25, 4)], '242425', 6)


# Half-widths in studio units include the contact shadows.
CLUTTER = [(folder, 100), (newspaper, 100), (matches, 66), (change, 36),
           (whisky, 63), (telephone, 101), (pad, 90)]
