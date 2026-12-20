# SPDX-License-Identifier: GPL-3.0-or-later
"""A five-step chart painted on warm, foxed paper."""
from math import hypot
from random import Random

from PIL import ImageDraw

from .board import Board
from .tailors import MARGIN


CROPS = {'A': (-133, 81, 1716, 936), 'B': (132, 121, 1309, 714)}


def illustration(crop=None):
    p = Board([195, 143, 70], [206, 155, 81])
    p.wash('f1cd91 ffe7bb f5d298', [(-24, 28), (1461, 19), (1477, 1078), (-27, 1070)],
           soft=112, bend=.08, down=.64)
    p.oval('ffeac1', 707, 543, 743, 554, soft=169, opacity=112)
    rng = Random(87)
    brush = ImageDraw.Draw(p.image, 'RGBA')

    def stroke(a, b, width, colour):
        # The ragged ends and the long lighter bristles follow the hand,
        # not the angle of the paper grain.
        x, y = a
        u, v = b
        dx, dy = u-x, v-y
        length = hypot(dx, dy)
        dx, dy = dx/length, dy/length
        rgb = bytes.fromhex(colour)
        for _ in range(3*width):
            offset = rng.uniform(-.52, .52)*width
            start, end = rng.uniform(-6, 8), rng.uniform(-7, 6)
            shift = rng.randint(-21, 25)
            ink = tuple(c+shift for c in rgb)
            brush.line((MARGIN+x-dy*offset+dx*start, y+dx*offset+dy*start,
                        MARGIN+u-dy*offset+dx*end, v+dx*offset+dy*end),
                       (*ink, rng.randrange(80, 185)), rng.randint(1, 3))

    # Rule the square grid before applying the heavier paint.
    for x in range(246, 1400, 161):
        stroke((x, 118), (x+rng.randrange(-5, 6), 949), 11, 'b5b17b')
    for y in range(153, 925, 161):
        stroke((91, y), (1393, y+rng.randrange(-4, 5)), 11, 'b5b17b')

    for i, top in enumerate((760, 651, 551, 428, 309)):
        left = 145+248*i
        right = left+192
        p.wash('782128 9a2b2c 791921', [(left, top), (right, top-3),
                                       (right+2, 942), (left-3, 945)], bend=.024, down=.32)
        for x in range(left+9, right, 19):
            stroke((x, top+3), (x+rng.randrange(-4, 5), 940), 21,
                   rng.choice(('882029', '8d2025', '8c242b', '912525')))
        stroke((left, top+6), (right, top+4), 13, '872129')

    brown = '543220'
    stroke((83, 960), (85, 159), 29, brown)
    stroke((73, 957), (1365, 957), 28, brown)
    p.wash('482817 684126', [(40, 197), (86, 105), (131, 199), (85, 179)], bend=.045)
    p.wash('603821 492919', [(1327, 916), (1414, 956), (1326, 997), (1340, 957)], bend=.035)

    path = [(142, 684), (451, 420), (610, 491), (888, 264), (1037, 321), (1315, 183)]
    for a, b in zip(path, path[1:]):
        stroke(a, b, 38, '81211f')
    p.wash('761d19 91221e', [(1219, 176), (1377, 141), (1290, 271), (1281, 207)], bend=.042)
    return p.finish(CROPS[crop] if crop else None, detail=True)
