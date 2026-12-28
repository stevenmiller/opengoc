# SPDX-License-Identifier: GPL-3.0-or-later
"""Recipes for the organiser's page sprites, built from the kit (kit.py): tiles, round buttons, rails, side tabs,
cards, paper, photo frames, clips, digits, gauges, bars, arrows, vignettes, side views of weapons and cars, flags.

Every recipe takes the sprite's width and height and returns an RGBA picture of exactly that size, with alpha
0 or 255. `catalog.py` says which recipe draws which sprite.
"""
from functools import cache
import math
import os
from pathlib import Path
from string import digits

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

import catalog
import enamel
from corners import soften
import dollar
import illustrations
import kit
import marks
import paintings
import verbs
import vault
from kit import Glyph

STATE_RIM = {'n': kit.BRASS, 'p': kit.LACQUER_RED, 'b': (150, 142, 128)}
GANG = [(176, 40, 44), (40, 128, 60), (52, 92, 168), (210, 150, 40)]


# Pictograms beyond the toolbar set (100-unit grid, one ink and one accent) ----------------------------------------

def icon(pic, name, x, y, size, ink=kit.INK, accent=kit.LACQUER_RED, paper=kit.CARD):
    if name is None:
        return
    if ink == kit.INK and enamel.stamp(pic, name, x, y, size):
        return
    g = Glyph(pic, x, y, size)
    if name in marks.NAMES:
        return marks.draw(g, name, ink, accent, paper)
    if isinstance(name, int):
        return verbs.draw(g, name, ink, accent, paper)
    p = pic
    P = lambda m, c: p.paint(m, c)  # noqa: E731
    if name in ('trend','compare'):
        P(g.line([(7,8),(7,89),(95,89)],3),ink)
        P(g.line([(9,67),(29,22),(46,49),(68,30),(93,74)],5),accent)
        if name == 'compare':
            P(g.line([(9,19),(39,66),(62,50),(75,63),(92,12)],4),GANG[2])
            P(g.line([(9,70),(29,62),(48,78),(76,39),(92,50)],4),GANG[1])
    elif name == 'priority':
        P(g.rect(21, 6, 30, 95), ink)
        P(g.poly([(30, 10), (96, 10), (77, 30), (96, 54), (30, 54)]), accent)
        P(g.rect(9, 86, 45, 95), ink)
    elif name == 'repeat':
        P(g.arc(13, 13, 87, 87, 32, 191, 11), ink)
        P(g.arc(13, 13, 87, 87, 212, 371, 11), ink)
        for x, y, d in ((13, 22, 1), (87, 78, -1)):
            P(g.poly([(x, y), (x - 17*d, y + 32*d), (x + 18*d, y + 32*d)]), accent)
    elif name == 'wait':
        P(g.poly([(10, 10), (90, 10), (56, 50), (86, 88), (14, 88), (44, 50)]), ink)
        P(g.poly([(20, 22), (80, 22), (50, 56)]), accent)
        for v in (4, 85):
            P(g.rect(8, v, 92, v+11), ink)
    elif name == 'calendar':
        P(g.rect(4, 14, 96, 93, 5), ink)
        P(g.rect(11, 37, 89, 86), paper)
        for u in (24, 65):
            P(g.rect(u, 2, u+11, 25), accent)
        P(g.stroke([(27, 61), (73, 61)], 9), ink)
        P(g.poly([(53, 41), (79, 61), (53, 81)]), accent)
    elif name == 'boot':
        P(g.poly([(30, 10), (54, 10), (56, 58), (88, 66), (92, 82), (24, 84), (26, 58)]), ink)
        P(g.rect(22, 84, 94, 92, 2), accent)
    elif name == 'sleep':
        P(g.ellipse(8, 50, 60, 92), ink)
        P(g.rect(4, 74, 70, 94, 6), paper)
        P(g.rect(4, 78, 70, 94, 6), ink)
        for k, (u, v, s) in enumerate(((60, 40, 14), (72, 22, 11), (82, 8, 8))):
            P(g.stroke([(u, v), (u + s, v), (u, v + s), (u + s, v + s)], 3.4), accent)
    elif name in ('promote', 'demote'):
        for u in (22, 58):
            P(g.rect(u, 8, u + 6, 94), ink)
        for v in range(16, 94, 16):
            P(g.rect(22, v, 64, v + 4), ink)
        up = name == 'promote'
        P(g.stroke([(80, 82 if up else 18), (80, 30 if up else 70)], 7), accent)
        P(g.poly([(68, 34), (92, 34), (80, 14)] if up else [(68, 66), (92, 66), (80, 86)]), accent)
    elif name == 'dollar':
        P(g.ellipse(10, 10, 90, 90), accent)
        P(g.ellipse(16, 16, 84, 84), paper)
        P(g.stroke(dollar.bowls(50, 50, 14, -20), 6), ink)
        P(g.stroke(dollar.bar(50, 50, 20, 1.5), 4.5), ink)
    elif name == 'cabinet':
        P(g.rect(18, 6, 82, 94, 4), ink)
        for v in (12, 40, 68):
            P(g.rect(24, v, 76, v + 22, 2), paper)
            P(g.rect(42, v + 8, 58, v + 13, 2), accent)
    elif name == 'grave':
        P(g.rect(28, 10, 72, 84, 20), ink)
        P(g.stroke([(50, 24), (50, 60)], 5), paper)
        P(g.stroke([(38, 36), (62, 36)], 5), paper)
        P(g.rect(10, 84, 90, 94, 3), accent)
    elif name == 'jail':
        P(g.rect(8, 8, 92, 92, 3), ink)
        P(g.rect(16, 16, 84, 84), paper)
        for u in (24, 40, 56, 72):
            P(g.rect(u, 16, u + 6, 84), ink)
    elif name == 'walker':
        P(g.ellipse(42, 4, 60, 22), ink)
        P(g.stroke([(50, 26), (46, 56)], 12), ink)
        P(g.stroke([(46, 56), (32, 92)], 8), ink)
        P(g.stroke([(46, 56), (64, 90)], 8), ink)
        P(g.stroke([(50, 30), (66, 48)], 6), ink)
        P(g.rect(64, 46, 86, 66, 3), accent)
    elif name == 'fist':
        P(g.rect(22, 24, 80, 66, 12), ink)
        for u in (26, 39, 52, 65):
            P(g.stroke([(u + 6, 30), (u + 6, 44)], 1.6), paper)
        P(g.rect(34, 62, 72, 94, 4), ink)
        P(g.rect(30, 86, 76, 94), accent)
    elif name == 'pistol':
        P(g.rect(2, 18, 67, 38, 3), ink)
        P(g.rect(8, 12, 16, 21), ink)
        P(g.ring(51, 49, 15, 9), ink)
        P(g.stroke([(58, 23), (73, 10)], 7), ink)
        P(g.stroke([(64, 30), (74, 48), (76, 65), (87, 80)], 24), ink)
        P(g.stroke([(69, 41), (77, 64), (86, 77)], 15), accent)
        P(g.rect(32, 14, 63, 44, 5), paper)
        for v in (19, 28, 37):
            P(g.rect(34, v, 54, v+4), ink)
    elif name in ('tommy', 'knife'):
        side_view(pic, name, x, y + size * 0.2, size, size * 0.6, ink)
    elif name == 'bomb':
        P(g.ellipse(12, 26, 80, 94), ink)
        P(g.rect(52, 22, 66, 34, 2), ink)
        P(g.stroke([(60, 22), (68, 12), (80, 10)], 3), ink)
        P(g.poly([(80, 2), (92, 10), (82, 18), (94, 22), (78, 20)]), accent)
        P(g.ellipse(26, 40, 40, 54), paper)
    elif name == 'door':
        P(g.rect(24, 6, 76, 94, 3), ink)
        P(g.rect(31, 13, 69, 94), paper)
        P(g.rect(31, 13, 69, 50), (196, 176, 130))
        P(g.ellipse(58, 56, 66, 64), accent)
    elif name in ('car', 'truck'):
        side_view(pic, 'sedan' if name == 'car' else 'truck', x, y + size * 0.15, size, size * 0.7, ink, accent)
    elif name == 'house':
        P(g.poly([(8, 40), (50, 8), (92, 40)]), accent)
        P(g.rect(16, 40, 84, 94), ink)
        P(g.rect(24, 50, 44, 70), paper)
        P(g.rect(56, 50, 76, 70), paper)
        P(g.rect(42, 72, 58, 94), paper)
    elif name == 'cuffs':
        for cx in (32, 68):
            P(g.ellipse(cx - 20, 44, cx + 20, 84), ink)
            P(g.ellipse(cx - 12, 52, cx + 12, 76), paper)
        P(g.stroke([(44, 44), (50, 30), (56, 44)], 5), accent)
    elif name == 'bribe':
        P(g.poly([(6, 70), (40, 60), (70, 62), (70, 74), (44, 76), (40, 90), (6, 90)]), ink)
        P(g.ellipse(52, 14, 88, 50), accent)
        P(g.ellipse(58, 20, 82, 44), (226, 180, 90))
        P(g.stroke([(70, 24), (70, 40)], 3), accent)
    elif name == 'rope':
        for r in (40, 30, 20):
            P(g.ellipse(50 - r, 50 - r * 0.8, 50 + r, 50 + r * 0.8), ink)
            P(g.ellipse(50 - r + 5, 50 - r * 0.8 + 5, 50 + r - 5, 50 + r * 0.8 - 5), paper)
        P(g.stroke([(86, 56), (94, 94)], 6), ink)
    elif name == 'fire':
        P(g.poly([(50, 4), (74, 40), (80, 70), (64, 94), (36, 94), (20, 70), (28, 44), (40, 58)]), accent)
        P(g.poly([(52, 44), (64, 68), (58, 90), (42, 90), (38, 72)]), (236, 176, 70))
    elif name == 'star':
        pts = []
        for k in range(10):
            r = 46 if k % 2 == 0 else 19
            a = -math.pi / 2 + k * math.pi / 5
            pts.append((50 + r * math.cos(a), 52 + r * math.sin(a)))
        P(g.poly(pts), accent)
    elif name == 'badge':
        P(g.poly([(50, 3), (94, 15), (86, 66), (50, 97), (14, 66), (6, 15)]), paper)
        P(g.poly([(50, 11), (85, 21), (78, 62), (50, 87), (22, 62), (15, 21)]), accent)
        P(g.ellipse(23, 20, 77, 74), ink)
        icon(pic, 'star', x + size * .23, y + size * .19, size * .54, ink, paper, paper)
    elif name == 'bowl':
        P(g.poly([(8, 50), (92, 50), (80, 80), (20, 80)]), ink)
        P(g.rect(30, 80, 70, 90, 2), ink)
        for u in (34, 50, 66):
            P(g.stroke([(u, 42), (u - 5, 32), (u + 5, 20), (u, 10)], 3), accent)
    elif name == 'note':
        P(g.ellipse(14, 66, 46, 90), ink)
        P(g.rect(38, 12, 46, 78), ink)
        P(g.poly([(38, 10), (80, 22), (80, 40), (46, 30)]), ink)
        P(g.ellipse(56, 56, 86, 80), accent)
        P(g.rect(78, 22, 86, 68), ink)
    elif name == 'disc':
        P(g.ellipse(6, 6, 94, 94), ink)
        for r in (34, 26):
            P(g.ring(50, 50, r, r - 1.5), (90, 80, 72))
        P(g.ellipse(36, 36, 64, 64), accent)
        P(g.ellipse(47, 47, 53, 53), paper)
    elif name == 'trophy':
        P(g.poly([(20, 10), (80, 10), (74, 44), (58, 56), (42, 56), (26, 44)]), kit.BRASS)
        P(g.rect(44, 56, 56, 76), kit.BRASS_DARK)
        P(g.rect(28, 76, 72, 92, 3), ink)
        for cx in (14, 86):
            P(g.ring(cx, 26, 12, 7), kit.BRASS_DARK)
    elif name == 'play':
        P(g.poly([(24, 10), (84, 50), (24, 90)]), accent)
    elif name == 'stop':
        P(g.rect(16, 16, 84, 84, 4), accent)
    elif name == 'coin':
        P(g.ellipse(6, 6, 94, 94), kit.BRASS_DARK)
        P(g.ellipse(12, 12, 88, 88), kit.BRASS)
        P(g.ring(50, 50, 30, 26), kit.BRASS_DARK)
    elif name in ('zoom', 'zoom_in'):
        P(g.stroke([(63, 63), (91, 91)], 16), accent)
        P(g.ellipse(4, 4, 77, 77), ink)
        P(g.ellipse(13, 13, 68, 68), (217, 236, 235))
        P(g.rect(21, 35, 60, 46), ink)
        if name == 'zoom_in':
            P(g.rect(35, 21, 46, 60), ink)
    elif name == 'flag_roof':
        P(g.rect(41, 3, 48, 42), ink)
        P(g.poly([(48, 3), (94, 3), (85, 15), (94, 28), (48, 28)]), accent)
        P(g.rect(14, 55, 86, 94), accent)
        P(g.poly([(2, 59), (47, 32), (98, 59)]), ink)
        P(g.rect(42, 66, 58, 94), paper)
        for u in (22, 66):
            P(g.rect(u, 65, u+12, 77), paper)
    elif name == 'split_bolt':
        # Two sides in conflict, separated by a flash.
        P(g.poly([(4, 24), (32, 24), (24, 46), (32, 58), (14, 83), (4, 83)]), ink)
        P(g.poly([(96, 17), (81, 17), (68, 43), (76, 54), (66, 78), (96, 78)]), ink)
        P(g.poly([(50, 4), (77, 4), (52, 43), (70, 43), (24, 97), (45, 55), (30, 55)]), accent)
    elif name == 'portico':
        P(g.rect(11, 32, 89, 82), ink)
        P(g.poly([(1, 32), (50, 4), (99, 32)]), paper)
        P(g.poly([(21, 27), (50, 11), (79, 27)]), accent)
        P(g.rect(6, 33, 94, 39), accent)
        for u in (13, 34, 56, 77):
            P(g.rect(u, 39, u+10, 81), paper)
            P(g.rect(u-3, 39, u+13, 45), paper)
            P(g.rect(u-3, 75, u+13, 81), paper)
        for step, colour in enumerate((paper, accent, paper)):
            edge = 10 - 4*step
            P(g.rect(edge, 81+5*step, 100-edge, 86+5*step), colour)
    elif name == 'skyline':
        for u, v, c in ((4, 47, ink), (36, 7, accent), (68, 32, ink)):
            P(g.rect(u, v, u+27, 93), c)
            for row in range(v+7, 83, 17):
                P(g.rect(u+7, row, u+20, row+9), paper)
    elif name == 'hotspots':
        # A domino mask over a cluster of red incident marks.
        P(g.poly([(3, 20), (50, 29), (97, 20), (88, 61), (66, 68), (50, 55), (34, 68), (12, 61)]), ink)
        for u in (28, 72):
            P(g.ellipse(u-10, 36, u+10, 49), paper)
        for u in (29, 50, 71):
            P(g.ellipse(u-7, 76, u+7, 90), accent)
    elif name == 'clear_map':
        icon(pic, 'plan', x, y, size, ink, ink, paper)
        P(g.stroke([(14, 14), (86, 86)], 10), accent)
        P(g.stroke([(14, 86), (86, 14)], 10), accent)
    elif name == 'exclaim':
        P(g.stroke([(50, 12), (50, 62)], 14), ink)
        P(g.ellipse(42, 74, 58, 90), accent)
    elif name == 'document':
        P(g.poly([(20, 6), (66, 6), (82, 22), (82, 94), (20, 94)]), paper)
        P(g.stroke([(20, 6), (66, 6), (82, 22), (82, 94), (20, 94), (20, 6)], 4), ink)
        for v in range(30, 88, 11):
            P(g.stroke([(30, v), (72, v)], 3), ink)
        P(g.ellipse(52, 66, 76, 90), accent)
    elif name in ('up', 'down', 'left', 'right'):
        arrow_shape(pic, name, x + size * 0.12, y + size * 0.12, size * 0.76, size * 0.76, accent, ink)
    elif name == 'scrap':
        P(g.poly([(8, 12), (88, 6), (94, 84), (12, 92)]), paper)
    elif name == 'ship':
        P(g.poly([(4, 60), (96, 60), (84, 86), (16, 86)]), ink)
        P(g.rect(26, 40, 74, 60), paper)
        P(g.rect(36, 18, 48, 40), accent)
        P(g.rect(54, 18, 66, 40), accent)
    else:
        kit.pictogram(pic, name, x, y, size, ink, accent, paper)


def arrow_shape(p, d, x, y, w, h, colour, edge):
    """A bold arrow pointing up, down, left or right, filling the box."""
    if d in ('left', 'right'):
        shaft = (h * 0.3)
        tip = w * 0.45
        pts = [(0, h / 2), (tip, 0), (tip, h / 2 - shaft), (w, h / 2 - shaft), (w, h / 2 + shaft), (tip, h / 2 + shaft), (tip, h)]
        if d == 'right':
            pts = [(w - u, v) for u, v in pts]
    else:
        shaft = w * 0.22
        tip = min(h * 0.45, w * 1.0)
        pts = [(w / 2, 0), (w, tip), (w / 2 + shaft, tip), (w / 2 + shaft, h), (w / 2 - shaft, h), (w / 2 - shaft, tip), (0, tip)]
        if d == 'down':
            pts = [(u, h - v) for u, v in pts]
    m = p.poly([(x + u, y + v) for u, v in pts])
    p.paint(m, colour)
    p.bevel(m, max(1, min(w, h) / 12), 0.5)
    p.paint(np.clip(m - p.shrink(m, 1), 0, 1), edge, 0.6)


# Side views of the resources page: drawn in a 200 x 80 design box, fitted into the sprite ----------------------

class Box:
    def __init__(self, p, x, y, w, h, dw=200, dh=80):
        k = min(w / dw, h / dh)
        self.p, self.k = p, k
        self.x, self.y = x + (w - dw * k) / 2, y + (h - dh * k) / 2

    def t(self, u, v):
        return self.x + u * self.k, self.y + v * self.k

    def poly(self, pts):
        return self.p.poly([self.t(u, v) for u, v in pts])

    def rect(self, u0, v0, u1, v1, r=0):
        (a, b), (c, d) = self.t(u0, v0), self.t(u1, v1)
        return self.p.rect(a, b, c, d, r * self.k)

    def ellipse(self, u0, v0, u1, v1):
        (a, b), (c, d) = self.t(u0, v0), self.t(u1, v1)
        return self.p.ellipse(a, b, c, d)

    def stroke(self, pts, wdt):
        return self.p.stroke([self.t(u, v) for u, v in pts], wdt * self.k)


STEEL = (70, 74, 80)
WOOD = (120, 72, 40)


def side_view(p, kind, x, y, w, h, ink=kit.INK, paint=None):
    b = Box(p, x, y, w, h)
    S = lambda m, c: (p.paint(m, c), p.bevel(m, max(1, b.k * 3), 0.4))  # noqa: E731
    if kind == 'tommy':
        S(b.rect(40, 30, 180, 40, 2), STEEL)
        S(b.poly([(4, 34), (40, 28), (46, 50), (10, 58)]), WOOD)
        S(b.ellipse(78, 40, 112, 74), STEEL)
        S(b.poly([(120, 40), (132, 40), (130, 66), (122, 66)]), WOOD)
        S(b.rect(150, 26, 160, 30), STEEL)
    elif kind in ('shotgun', 'rifle'):
        S(b.rect(70, 30, 196, 37, 2), STEEL)
        S(b.poly([(4, 36), (70, 28), (110, 30), (110, 42), (60, 44), (8, 56)]), WOOD)
        if kind == 'rifle':
            S(b.rect(90, 24, 130, 29, 2), STEEL)
    elif kind in ('pistol', 'revolver'):
        b = Box(p, x, y, w, h, 120, 80)
        S = lambda m, c: (p.paint(m, c), p.bevel(m, max(1, b.k * 3), 0.4))  # noqa: E731
        S(b.rect(30, 14, 112, 30, 3), STEEL)
        if kind == 'revolver':
            S(b.ellipse(36, 18, 66, 42), STEEL)
        S(b.poly([(30, 26), (60, 26), (52, 72), (30, 74)]), WOOD)
        p.paint(b.stroke([(60, 36), (68, 46), (60, 50)], 3), STEEL)
    elif kind == 'knife':
        S(b.poly([(70, 34), (196, 38), (70, 48)]), (200, 204, 210))
        S(b.rect(10, 34, 72, 48, 6), WOOD)
    elif kind == 'dynamite':
        b = Box(p, x, y, w, h, 100, 100)
        for u in (14, 38, 62):
            S(b.rect(u, 20, u + 22, 92, 6), (178, 52, 40))
        p.paint(b.rect(10, 50, 90, 58), (210, 190, 140))
        p.paint(b.stroke([(50, 20), (58, 8), (72, 6)], 3), ink)
    elif kind in ('sedan', 'truck'):
        body = paint or (60, 58, 56)
        wheel = (30, 28, 28)
        if kind == 'sedan':
            S(b.poly([(6, 52), (12, 36), (52, 32), (70, 10), (130, 10), (148, 32), (190, 38), (196, 54), (190, 62), (10, 62)]), body)
            p.paint(b.poly([(76, 15), (100, 15), (100, 32), (62, 32)]), (190, 206, 214))
            p.paint(b.poly([(106, 15), (128, 15), (140, 32), (106, 32)]), (190, 206, 214))
        else:
            S(b.rect(80, 4, 196, 58, 3), body)
            S(b.poly([(6, 52), (12, 34), (40, 30), (48, 12), (80, 12), (80, 62), (10, 62)]), body)
            p.paint(b.rect(54, 17, 76, 32), (190, 206, 214))
        for cx in (44, 158):
            p.paint(b.ellipse(cx - 18, 46, cx + 18, 80), wheel)
            p.paint(b.ellipse(cx - 8, 55, cx + 8, 71), (180, 176, 168))
        p.paint(b.rect(186, 40, 198, 50, 2), (230, 220, 170))


# Recipes ---------------------------------------------------------------------------------------------------------

def _pic(w, h):
    return kit.Pic(w, h)


def strip_tile(w, h, seed, name, state):
    """Cover the printed socket, but keep the same square face in each state."""
    side = 28 if w < 40 else 36
    x, y = (w-side)//2, (h-side)//2
    if name is not None:
        image = Image.new('RGBA', (w,h))
        image.paste(tile(side,side,seed,name,state), (x,y))
        return image
    image = Image.new('RGBA', (w, h), kit.SECTION)
    image.paste(paintings.office('square-empty', side == 28), (x, y))
    return image


def tile(w, h, seed, icon_name=None, state='n'):
    return soften(_tile(w, h, seed, icon_name, state))


def _tile(w, h, seed, icon_name, state):
    if 18 <= seed <= 20 or 13014 <= seed <= 13016 or 16055 <= seed <= 16057 or 16067 <= seed <= 16069:
        if icon_name == 'car':
            car = enamel.motor_badge(19 if w < 30 else 27)
            if car is not None:
                key = paintings.card_key(w, h, None, state == 'p')
                key.alpha_composite(car, ((w-car.width)//2, (h-car.height)//2))
                return key
        return paintings.card_key(w, h, icon_name, state == 'p')
    if 16076 <= seed <= 16079:
        return paintings.market(w, h, seed % 2)
    if (41 <= seed <= 60 or 82 <= seed <= 88 or 13000 <= seed <= 13006) and icon_name in ('chart', 'document', 'dollar'):
        return paintings.office('square-' + icon_name, w < 32, state == 'p')
    if 24017 <= seed <= 24021:
        return paintings.key(('agreement', 'truce', 'cancel', 'punch', 'charge')[seed-24017], w, h)
    if seed in (24032, 24033):
        return paintings.key('crew', w, h, pressed=seed == 24033)
    if seed == 26248:
        return paintings.members(w, h, 'members-in' if state == 'p' else 'members')
    if seed == 26250:
        return paintings.members(w, h, 'members-off')
    picture = enamel.button(icon_name, w, h, state)
    if picture is not None:
        return picture
    p = _pic(w, h)
    body = p.rect(0, 0, w, h, max(1, min(w, h) * 0.08))
    p.paint(body, kit.brushed(w, h, seed, *kit.NICKEL))
    rim = max(1, min(w, h) * 0.055)
    face = p.rect(rim, rim, w - rim, h - rim, 1)
    if state == 'p':
        p.paint(np.clip(body - face, 0, 1), kit.LACQUER_RED)
    p.paint(face, kit.paper(w, h, seed + 1, kit.IVORY if state == 'p' else kit.CARD, kit.PAPER_SHADE) if state != 'b' else kit.flat(w, h, (201, 201, 190)))
    p.bevel(body, max(1, rim * 0.6), 0.5)
    p.bevel(1 - face, max(1, rim * 0.5), 0.35, inside=face)
    if icon_name in ('hat','bare','uniform','shop','crowd'):
        image = p.image(threshold=.5)
        border = int(rim+1)
        subject = {'shop':'house','crowd':'trio'}.get(icon_name,icon_name)
        image.paste(illustrations.snapshot(w-border*2,h-border*2,seed,subject),(border,border))
        return image
    if icon_name is not None:
        m = min(w, h) - 2 * rim
        s = m * 0.98
        faded = state == 'b'
        icon(p, icon_name, (w - s) / 2, (h - s) / 2, s, (128, 120, 108) if faded else kit.INK,
             (150, 132, 120) if faded else kit.LACQUER_RED, (196, 188, 170) if faded else kit.IVORY if state == 'p' else kit.CARD)
    return p.image(threshold=0.5)


def press_mark(p, name, cx, cy, r, ink):
    """Two large single-ink cuts for the circular newspaper seals, including the faded state."""
    g = Glyph(p, cx-r*.76, cy-r*.76, r*1.52)
    paper = (224, 221, 210)
    if name == 'cuffs':
        # Stagger the bows, with two open links and a cross pin above the gap.
        for x, y in ((25, 49), (74, 61)):
            p.paint(g.ring(x, y, 21, 14), ink)
            p.paint(g.rect(x-9, y-26, x+9, y-16, 3), ink)
            p.paint(g.ellipse(x-2, y-23, x+2, y-19), paper)
        p.paint(g.stroke([(25,26),(34,19)], 5), ink)
        p.paint(g.stroke([(74,38),(69,30)], 5), ink)
        for x, y in ((39, 18), (63, 25)):
            p.paint(g.rect(x-10,y-7,x+10,y+7,7), ink)
            p.paint(g.rect(x-6,y-3,x+6,y+3,3), paper)
        p.paint(g.stroke([(45,18),(57,25)], 4), ink)
    else:
        # Long sight rib, fluted cylinder, exposed hammer, guard and a short swept stock.
        p.paint(g.rect(6,29,44,43,2), ink)
        p.paint(g.poly([(11,29),(13,23),(20,23),(22,29)]), ink)
        p.paint(g.rect(12,34,41,37), paper)
        p.paint(g.rect(16,44,45,48), ink)
        p.paint(g.stroke([(67,33),(77,23),(82,22)], 6), ink)
        p.paint(g.rect(36,24,75,54,6), ink)
        p.paint(g.rect(40,28,64,50,4), paper)
        for v in (32,39,46):
            p.paint(g.stroke([(43,v),(56,v)], 4), ink)
        p.paint(g.ring(56,58,12,8), ink)
        p.paint(g.stroke([(58,53),(55,60)], 4), ink)
        p.paint(g.poly([(66,42),(77,39),(83,48),(84,58),(93,71),(92,75),
                        (77,80),(72,75),(69,60),(62,52)]), ink)
        p.paint(g.stroke([(73,49),(77,61),(83,70)], 3), paper)


def strip_button(w, h, seed, name, state):
    """Fit each painted circle inside the unequal margins of its own hit rectangle."""
    if seed in (99, 100):
        side, x, y = (32,3,6) if w < 50 else (40,4,7)
    elif w < 32:
        side, x, y = 23, 3, (3 if h == 29 else 2)
    else:
        side, x, y = 29, (w-29)//2, (h-29)//2
    image = Image.new('RGBA', (w,h))
    subject = 'clip' if seed in (99, 100) else 'notice-' + (name or 'empty')
    face = paintings.office(subject, side in (23, 32), state == 'p')
    image.paste(face, (x,y))
    return image


def resource_button(side, name, state='n'):
    """The three mode keys, both the row built into the paper and its overlays."""
    if name == 'car':
        car = enamel.motor_badge(round(side*.68))
        if car is not None:
            face = paintings.office('mode-empty', side < 32, state == 'p')
            face.alpha_composite(car, ((side-car.width)//2, (side-car.height)//2))
            return face
    return paintings.office('mode-' + (name or 'empty'), side < 32, state == 'p')


def grey_olive(image, dark=(54, 54, 44), light=(222, 222, 200)):
    """Reprint a picture's shading in the grey-olive of the resource rail (alpha unchanged)."""
    rgb = np.asarray(image.convert('RGB'), np.float32) / 255
    lum = np.clip((rgb @ np.array([.3, .59, .11], np.float32) - .1) / .82, 0, 1)[..., None]
    out = np.array(dark, np.float32) * (1 - lum) + np.array(light, np.float32) * lum
    result = Image.fromarray(np.uint8(np.clip(out, 0, 255)), 'RGB').convert('RGBA')
    result.putalpha(image.getchannel('A'))
    return result


OLIVE = (186, 181, 135)


def olive_pill(w, h, box, seed=16000):
    """The resource filter's olive pill with a sunken track (fittings.round_keys seats the keys)."""
    x0, y0, x1, y1 = box
    p = _pic(w, h)
    body = p.rect(x0, y0, x1, y1, (x1-x0)*.45)
    p.paint(body, (100, 96, 64))
    face = p.rect(x0+1.5, y0+1.5, x1-1.5, y1-1.5, (x1-x0)*.42)
    p.paint(face, kit.brushed(w, h, seed, (204, 200, 152), OLIVE, (160, 156, 112)))
    p.bevel(face, 2, .5)
    track = p.rect(x0+4, y0+4, x1-4, y1-4, (x1-x0-8)/2)
    p.tone(track, -.08)
    p.bevel(1-track, 1.5, .45, inside=track)
    return p.image(threshold=.5)


def round_button(w, h, seed, icon_name=None, state='n'):
    p = _pic(w, h)
    r = min(w, h) / 2 - 0.5
    cx, cy = w / 2, h / 2
    if 18000 <= seed < 18021:
        r *= .87
        seal = p.circle(cx,cy,r)
        p.paint(seal, kit.paper(w, h, seed, (224,221,210), (167,159,142)))
        ink = (176,170,156) if state == 'b' else (38,36,32)
        p.paint(p.ring(cx,cy,r,r-1),ink)
        p.paint(p.ring(cx,cy,r-1,r-4),kit.LACQUER_RED if state == 'p' else ink, 1 if state == 'p' else .18)
        p.paint(p.ring(cx,cy,r-5,r-6),ink)
        if icon_name in ('cuffs', 'pistol'):
            press_mark(p, icon_name, cx, cy, r, ink)
        else:
            icon(p,icon_name,cx-r*.64,cy-r*.64,r*1.28,ink,ink,kit.PAPER)
        return p.image(threshold=.5)
    picture = enamel.button(icon_name, w, h, state, circular=True)
    if picture is not None:
        return picture
    bezel = p.circle(cx, cy, r)
    p.paint(bezel, kit.brushed(w, h, seed) if state != 'b' else kit.flat(w, h, (150, 144, 132)))
    p.bevel(bezel, max(1, r * 0.12), 0.6)
    face = p.circle(cx, cy, r * 0.78)
    if state == 'p':
        p.paint(np.clip(p.circle(cx, cy, r * 0.86) - face, 0, 1), kit.LACQUER_RED)
    p.paint(face, kit.paper(w, h, seed + 1, kit.IVORY if state != 'b' else (190, 184, 168)))
    p.bevel(1 - face, max(1, r * 0.1), 0.4, inside=face)
    if icon_name:
        s = r * 1.1
        faded = state == 'b'
        icon(p, icon_name, cx - s / 2, cy - s / 2, s, (128, 120, 108) if faded else kit.INK,
             (150, 132, 120) if faded else kit.LACQUER_RED, (190, 184, 168) if faded else kit.IVORY)
    return p.image(threshold=0.5)


def number_badge(w, h, seed, n, state='n'):
    p = _pic(w, h)
    r = min(w, h) / 2 - 0.5
    face = p.circle(w / 2, h / 2, r)
    p.paint(face, kit.leather(w, h, seed, (122,37,30), (43,20,15)))
    p.paint(p.ring(w / 2, h / 2, r, r * 0.82), kit.brushed(w, h, seed + 1))
    p.bevel(face, max(1, r * 0.12), 0.5)
    text(p, str(n), w * 0.2, h * 0.24, w * 0.6, h * 0.52, kit.IVORY, kit.INK)
    return p.image(threshold=0.5)


def stack(w, h, seed, names, right=False):
    """Normal group items live in the background; disabled and selected states cover them."""
    p = _pic(w,h)
    staff = seed in (82,83,9000,9001,13000,13001)
    if staff:
        # Match the report group's pitch, not a fraction of the full strip height.
        x, top, step, size = (40,71,43,36) if w > 80 else (w-38,57,34,28)
        body = p.rect(x-step*.55,1,x+step*.55,h-1,5)
        p.paint(body,kit.SECTION)
    else:
        x = w*(.66 if right else .47)
        step = h/12 if h > 300 else h/6.5
        size = round(step*.92)
        top = step*(.24 if right else 1.2)+size/2
        body = p.rect(x-step*.55,1,x+step*.55,h-1,5)
        p.paint(body,kit.brushed(w,h,seed,(183,171,148),kit.SECTION,(157,147,131)))
    p.paint(body - p.shrink(body, 1), kit.RULE)
    p.bevel(body,1.5,.55)
    if staff:
        # The palette learns from this sample; fittings.rails prints the same well on the group rails.
        rail_well(p, x + 1, w, h, seed)
    image = p.image(threshold=.5)
    for j, name in enumerate(names):
        y = top + step*j - size/2
        patch = tile(size,size,seed+j,name)
        image.paste(patch,(round(x-size/2),round(y)),patch)
    return image


def rail_well(p, x, w, h, seed):
    """The foot of a group column: at 800 a dished olive knob over a long green slot,
    at 640 a brown tray with an ivory ball resting at its top."""
    if w > 80:
        s = h / 517
        # Under the sixth socket's pressed frame, so the clipboard key's plate (pack_layout) can sit centred on it.
        knob = p.circle(x, 338 * s, 21)
        p.paint(knob, kit.brushed(w, h, seed + 5, (176, 160, 104), (138, 124, 76), (92, 80, 48)))
        p.bevel(1 - knob, 2, .55, inside=knob)
        slot = p.rect(x - 21.5, 364 * s, x + 21.5, 491 * s, 21)
        p.paint(slot, kit.paper(w, h, seed + 6, (198, 202, 152), (158, 166, 108)))
        p.tone(slot - p.shrink(slot, 3), -.12)
        p.bevel(1 - slot, 2, .5, inside=slot)
        p.bevel(slot, 1, .25)
        return
    s = h / 412
    tray = p.rect(x - 18, 246 * s, x + 18, 394 * s, 16)
    p.tone(tray, .18)
    p.bevel(tray, 1.5, .45)
    well = p.rect(x - 15.5, 249 * s, x + 15.5, 391 * s, 14)
    p.paint(well, kit.paper(w, h, seed + 6, (134, 98, 78), (98, 68, 54)))
    p.bevel(1 - well, 2, .55, inside=well)
    ball = p.circle(x + 1, 265 * s, 11.5)
    p.shadow(ball, 1.5, 2, 2, .5)
    p.paint(ball, (226, 220, 198))
    p.tone(ball * p.circle(x - 2, 262 * s, 6), .55)
    p.bevel(ball, 3, .35)


def rail(w, h, seed, slots=0):
    """A tall ivory rail with brass caps: the frames that hold the order verbs and tab columns."""
    if seed == 16000:
        # fittings.round_keys seats the keys; the compact strip keeps the clipboard socket clear
        return olive_pill(w, h, (3, 39, 36, h) if h > 150 else (0, 0, 42, h), seed)
    p = _pic(w, h)
    end = w
    body = p.rect(0, 0, end, h, min(w, 12) * 0.5)
    p.paint(body, kit.RULE)
    # Fibres, not a bare wash: the few printed creams would turn that into bands.
    p.paint(p.rect(1, 1, end-1, h-1, 5), kit.stock(w, h, seed, kit.SECTION, (163, 150, 128)))
    p.bevel(body, max(1.5, w * 0.06), 0.5)
    if seed == 22033:
        for x in (.33,.63):
            groove = p.rect(w*x-3,h*.07,w*x+3,h*.75,2)
            p.paint(groove,kit.INK_SOFT,.6)
            p.bevel(1-groove,1,.5,inside=groove)
            for i in range(11):
                y = h*(.10 + .06*i)
                length = 8 if i % 5 == 0 else 4
                start = w*x - 7 - length if x < .5 else w*x + 7
                p.paint(p.rect(start, y, start+length, y+1, 0), kit.INK_SOFT)
        return p.image(threshold=.5)
    if 24035 <= seed <= 24038:
        # Seat the idle art on the pitch of the pressed frames, not thirds
        # of the taller backing. Otherwise a second lip shows below each tab.
        import layout
        image = p.image(threshold=.5)
        res = '800' if w >= 40 else '640'
        tw, th = layout.SIZES[res, 24, 39][:2]
        thumb = paintings.profile(tw, th, 5, False, False)
        gap = int(res == '800')
        for i in range(3):
            image.alpha_composite(thumb, (w-tw if gap else 0, gap + i*(th+gap)))
        return image
    if seed in (30,24000):
        # Show the binding in the gaps between separate rounded tabs.
        image = Image.new('RGBA', (w, h))
        for i, (x, y, tw, th) in enumerate(rail_slots(w, h, seed)):
            thumb = side_tab(tw, th, seed+1+i, True, selected=False)
            image.alpha_composite(thumb, (x, y))
        return image
    groove = p.rect(w * 0.22, w * 0.5, w * 0.78, h - w * 0.5, w * 0.2)
    p.tone(groove, -0.08)
    p.bevel(1 - groove, max(1, w * 0.04), 0.35, inside=groove)
    for cy in (w * 0.22, h - w * 0.22):
        cap = p.rect(w * 0.1, cy - w * 0.14, w * 0.9, cy + w * 0.14, w * 0.1)
        p.paint(cap, kit.brushed(w, h, seed + 2))
        p.bevel(cap, 1, 0.6)
    return p.image(threshold=0.5)


def rail_slots(w, h, seed):
    import layout
    yield from layout.side_slots(w, h, 8 if seed == 30 else 5)


def side_socket(w, h):
    rim = max(2, w * 0.12)
    n = int(min(w - rim * 2, h - rim * 2) * 0.95)
    return rim, (w-n)//2, n


def side_tab(w, h, seed, active, selected=True):
    """A card with a round left end on the binder's edge."""
    if 24001 <= seed <= 24010:
        return paintings.profile(w, h, (seed-24001)%5, selected and active, not active)
    if 24039 <= seed <= 24062:
        # +0x370 is a list of informers, not gang indices. Keep its tabs neutral.
        return paintings.profile(w, h, 5, selected and active, not active)
    p = _pic(w, h)
    r = min(w, h) * 0.35
    body = p.rect(0, 0, w + r, h, r)
    colors = ((209, 37, 18), (131, 11, 10)) if active and selected else ((216, 203, 173), (108, 104, 88))
    p.paint(body, kit.leather(w, h, seed, *colors))
    p.bevel(body, max(1, w * 0.06), 0.5)
    rim, left, n = side_socket(w, h)
    face = p.rect(rim, rim, w, h - rim, r * 0.6)
    p.paint(face, kit.paper(w, h, seed + 1, kit.SECTION if active else (193, 182, 160)))
    p.paint(face - p.shrink(face, 1), kit.RULE)
    p.bevel(1 - face, max(1, rim * 0.5), 0.3, inside=face)
    if active and n >= 6:
        image = p.image(threshold=.5)
        top = int(rim)
        face = enamel.button('hat', n, n) or illustrations.snapshot(n,n,seed,'hat')
        image.paste(face, (left,top))
        return image
    return p.image(threshold=0.5)


def tax_paper(w, h, seed, backing):
    """Two overlaid sheets under the fixed text runs of 0x4747C0."""
    p = _pic(w, h)
    compact = w < 225
    p.paint(p.rect(0, 0, w, h, 3), kit.stock(w, h, seed, (235, 221, 191)))
    if backing:
        # Keep the total together above the inset. Its red margin continues
        # down the outer sheet, entirely to the left of the writing area.
        inset, depth = (9, 42) if compact else (12, 52)
        p.paint(p.rect(inset, 6, w-inset, depth, 2), (207, 170, 110), .32)
        p.paint(p.rect(inset-3, 6, inset-2, h-8), kit.LACQUER_RED, .62)
        p.paint(p.rect(inset, depth-2, w-inset, depth-1), kit.INK_SOFT, .58)
    else:
        # One band per week, not generic notebook lines. The upper edge
        # of the inset is already inside the first row.
        step, middle = (26, 8) if compact else (34, 10)
        divider = round(w*.43)
        for j in range(8):
            y = middle + step*j
            top, end = max(0, y-step//2), h if j == 7 else y+step//2
            if not j % 2:
                p.paint(p.rect(0, top, w, end), (149, 147, 131), .32)
            p.paint(p.rect(0, end-1, w, end), (84, 98, 100), .58)
        p.paint(p.rect(divider, 0, divider+1, h), kit.INK_SOFT, .38)
    return p.image(threshold=.5)


def paper(w, h, seed, lines=False, clip=None, tone=kit.SECTION):
    p = _pic(w, h)
    sheet = p.rect(0, 0, w, h, min(5, min(w,h)*.09))
    if seed == 22026:
        p.paint(sheet,kit.stock(w,h,seed,(233,214,150)))
        step = 26 if w > 280 else 22
        top = 54 if w > 280 else 37
        for j in range(13):
            y = top + j*step
            if j < 12 and j % 2:
                p.paint(p.rect(6,y,w-5,y+step), (159, 120, 74), .16)
            p.paint(p.rect(6,y,w-5,y+1),kit.INK_SOFT)
            if j < 12:
                text(p,str(j+1),w*.07,y+5,w*.08,step-10,kit.INK,None)
        for x in ((12, 74, 230, w-16) if w > 280 else (2, 62, 199, w-3)):
            p.paint(p.rect(x,top,x+1,top+step*12),kit.INK_SOFT)
        for a, b in ((9, w*.38), (w*.62, w-9)):
            for y in (top*.53, top*.61):
                p.paint(p.rect(a,y,b,y+1), kit.LACQUER_RED, .7)
        icon(p,'ledger',(w-top)/2,1,top-2)
        return p.image(threshold=.5)
    if seed in (7046,8003,8025):
        # Thin rolled edge around the order slip, with clear paper
        # below the last line for the different runs of live keys.
        body = p.rect(0, 1, w, h, 9)
        p.paint(body, kit.brushed(w, h, seed, kit.IVORY, kit.SECTION, (112, 101, 80)))
        p.bevel(body, 2, .42)
        slip = p.rect(4, 4, w-4, h-5, 6)
        p.paint(slip, kit.stock(w, h, seed, (249, 240, 204)))
        p.bevel(1-slip, 2, .32, inside=slip)
        for y in (.26, .4, .54, .68):
            p.paint(p.rect(8, h*y, w-8, h*y+1), (104, 112, 107), .31)
        return p.image(threshold=.5)
    if seed == 1002:
        # The squad card paints this sheet last. Leave room for both pay
        # lines and the keys, then follow the eleven rating rows (0x417390).
        top, first, pitch = (14, 33, 16) if w > 230 else (11, 28, 13)
        sheet = p.rect(top, top, w, h-2, 2)
        tone = (225, 218, 202)
    p.paint(sheet, kit.stock(w, h, seed, tone))
    if lines:
        step = max(6, min(18, h / 12))
        y = step * 1.6
        if seed == 1002:
            y, step = first, pitch
        while y < h - 3:
            p.paint(p.rect(3, y, w - 3, y + 1), (150, 160, 176), 0.5)
            y += step
        if seed != 1002:
            margin = 7 if seed == 25003 else w * 0.12
            p.paint(p.rect(margin, 0, margin + 1, h), kit.LACQUER_RED, 0.35)
    p.paint(np.clip(sheet - p.shrink(sheet, 1), 0, 1), kit.RULE, 0.8)
    if clip:
        s = min(w, h, 90) * 0.32
        cx = s * 0.2 if clip == 'left' else w - s * 1.1
        paperclip(p, cx, -s * 0.1, s * 0.9, s * 1.4, clip == 'right')
    return p.image(threshold=0.5)


def ledger(w,h,seed):
    """Rule the sheet under the fixed finance text runs (accountant.rs, 0x474F80)."""
    p = _pic(w,h)
    p.paint(p.rect(0,0,w,h),kit.stock(w,h,seed))
    if h < 30:
        p.tone(p.a.copy(),-.12)
        return p.image(threshold=.5)
    compact = w < 300
    # The compact sheet begins at the lettering, not at the top of the page.
    # Use fractional pitch to keep the bottom totals centred after 25 intervals.
    start, step = (1,14.1) if compact else (35,17.32)
    x0, x1 = (0,w) if compact else (4,w-7)
    for j in range(26):
        y, end = round(start+j*step), round(start+(j+1)*step)
        # Colour blocks: the receipts block is tan on the left and blue-grey on the right; the middle rows
        # band olive on the left against pale yellow; the totals at the foot are rose and salmon.
        if j < 9:
            blocks = ((0, .45, (176,166,136) if j % 2 == 0 else (196,186,156)),
                      (.45, .75, (150,170,168) if j % 2 == 0 else (162,180,176)),
                      (.75, 1, (178,190,184) if j % 2 == 0 else (196,202,192)))
        elif j >= 21 and j != 24:
            blocks = ((0, .52, (206,148,120)), (.52, 1, (216,158,130)))
        else:
            blocks = ((0, .52, (160,160,128) if j % 2 == 0 else (196,192,160)), (.52, 1, (208,204,178)))
        for a, b, shade in blocks:
            p.paint(p.rect(x0 + (x1-x0)*a, y, x0 + (x1-x0)*b, end), shade, .6)
        p.paint(p.rect(x0,end-1,x1,end),kit.INK_SOFT,.38)
        # Receipts and payments have their own amounts. Below the totals only
        # one amount column remains. Never run a rule through the total heading.
        rules = [x1-1]
        if not compact:
            rules.append(x0)
        if j < 9:
            rules.append(round(w*.45))
            if j in (2,4):
                rules.append(round(w*(.15 if compact else .154)))
            if j in (1,3,5,7):
                rules.append(round(w*(.755 if compact else .75)))
        elif j >= 10:
            rules.append(round(w*(.49 if j == 10 else .52)))
        for x in rules:
            p.paint(p.rect(x,y,x+1,end),kit.INK_SOFT,.45)
    return p.image(threshold=.5)


def paperclip(p, x, y, w, h, flip=False):
    """A steel paperclip leaning in the box: three straight runs joined by two U-turns."""
    path = [(0.5, 0.72), (0.5, 0.2)]
    path += [(0.65 + 0.15 * math.cos(math.radians(a)), 0.2 - 0.15 * math.sin(math.radians(a))) for a in range(180, -1, -15)]
    path += [(0.8, 0.82)]
    path += [(0.5 + 0.3 * math.cos(math.radians(a)), 0.82 + 0.3 * math.sin(math.radians(a)) * 0.5) for a in range(0, 181, 15)]
    path += [(0.2, 0.3)]
    lean = math.radians(-28 if not flip else 28)
    pts = []
    for u, v in path:
        u, v = u - 0.5, v - 0.5
        u, v = u * math.cos(lean) - v * math.sin(lean), u * math.sin(lean) + v * math.cos(lean)
        pts.append((x + (0.5 + u * 0.8) * w, y + (0.5 + v * 0.8) * h))
    m = p.stroke(pts, max(1.2, w * 0.07))
    p.shadow(m, 1, 1, 1, 0.4)
    p.paint(m, (170, 174, 180))
    p.bevel(m, 1, 0.6)


def clip_sprite(w, h, seed, flip=False):
    p = _pic(w, h)
    paperclip(p, w * 0.1, h * 0.05, w * 0.8, h * 0.9, flip)
    return p.image(threshold=0.5)


def photo(w, h, seed, clip=False, colour=kit.IVORY):
    p = _pic(w, h)
    b = max(4, min(w, h) * 0.07)
    frame = np.clip(p.rect(0, 0, w, h, 5) - p.rect(b, b, w - b, h - b, 2), 0, 1)
    p.paint(frame, kit.stock(w, h, seed, colour))
    p.bevel(frame, 1.5, 0.4)
    if clip:
        s = min(w, h) * 0.3
        paperclip(p, w - s * 1.2, -s * 0.05, s * 0.8, s * 1.4, True)
    return p.image(threshold=0.5)


def outline(w, h, seed, colour=kit.BRASS, width=2):
    p = _pic(w, h)
    p.paint(np.clip(p.rect(0, 0, w, h, 2) - p.rect(width, width, w - width, h - width, 1), 0, 1), colour)
    return p.image(threshold=0.5)


def small_dollar(height):
    """A gold dollar in a dark outline, a few pixels tall, for the priced rows of a card."""
    wide = round(height*.72)
    big = Image.new('RGBA', (wide*8, height*8))
    d, x, y, ry = ImageDraw.Draw(big), wide*4, height*4, height*8*.255
    path, stroke = dollar.bowls(x, y, wide*8*.27, -ry), dollar.bar(x, y, ry, 1.75)
    for ink, extra in (('#3a2c14', 13), ('#e2b13a', 0)):
        d.line(stroke, ink, 6+extra)
        d.line(path, ink, 11+extra, 'curve')
    return big.resize((wide, height), Image.Resampling.LANCZOS)


def counter_hat(side):
    """A dark felt hat for the men's counter: tall crown, wide brim."""
    big = Image.new('RGBA', (side*8, side*8))
    d, u = ImageDraw.Draw(big), side*8/20
    at = lambda *points: [(x*u, y*u) for x, y in points]  # noqa: E731
    d.polygon(at((4.6, 13.6), (5.2, 6.2), (7.4, 3.6), (9.8, 4.8), (12.4, 3.4), (14.8, 6.0), (15.6, 13.6)), '#6b5a42', '#241c14', round(u*.8))
    d.polygon(at((5.0, 13.4), (5.2, 10.6), (15.2, 10.6), (15.4, 13.4)), '#2a2018')
    d.line(at((7.2, 5.4), (6.8, 9.6)), '#a08c6c', round(u*1.3))
    d.ellipse([v*u for v in (.8, 12.0, 19.2, 17.0)], '#59482f', '#241c14', round(u*.8))
    d.arc([v*u for v in (2.4, 12.6, 17.6, 15.8)], 180, 330, '#a08c6c', round(u*.8))
    return big.resize((side, side), Image.Resampling.LANCZOS)


def counter_car(width):
    """A red saloon seen square from the side, for the cars' counter."""
    height = round(width*.62)
    big = Image.new('RGBA', (width*8, height*8))
    d, u = ImageDraw.Draw(big), width*8/32
    at = lambda *points: [(x*u, y*u) for x, y in points]  # noqa: E731
    red, dark = '#c8281c', '#2a1210'
    d.polygon(at((1.5, 14.5), (1.8, 9.4), (11, 8.2), (12.2, 1.6), (26.6, 1.4), (28.4, 8.6), (30.6, 10), (30.8, 14.5)), red, dark, round(u))
    for a, b in ((13.8, 18.8), (20.4, 26.0)):
        d.polygon(at((a, 7.6), (a+.5, 3.4), (b-.3, 3.4), (b, 7.6)), '#e6e2cc', dark, round(u*.6))
    d.line(at((3, 10.6), (28.8, 10.2)), '#f07a5c', round(u*.9))
    for x in (7.4, 24.6):
        d.pieslice([v*u for v in (x-5.4, 8.6, x+5.4, 19)], 180, 360, '#8c1812', dark, round(u*.6))
        d.ellipse([v*u for v in (x-3.9, 10.8, x+3.9, 18.6)], '#1c1816')
        d.ellipse([v*u for v in (x-1.6, 13.1, x+1.6, 16.3)], '#c8bfa8')
    return big.resize((width, height), Image.Resampling.LANCZOS)


# The spare staff cards of the person bank, in pixels of the 800 set: name rows, counter band,
# lower field, where the gauge lies, whether a paper roll heads the card, and the two priced rows.
SPARE_CARDS = {
    1025: dict(size=(260, 140), names=(89, 12, 208, 66, 3), band=(89, 70, 238, 92), foot=(6, 97, 242, 134), gauge=(233, 38)),
    1026: dict(size=(248, 81), slots=((88, 11, 237, 28), (88, 30, 237, 47), (88, 50, 237, 67))),
    1062: dict(size=(248, 140), names=(89, 12, 204, 47, 2), band=(204, 12, 238, 47), foot=(6, 97, 242, 134),
               prices=((89, 49, 236, 66, 1), (89, 68, 236, 85, 4))),
    1064: dict(size=(260, 158), names=(89, 30, 207, 84, 3), band=(89, 89, 238, 111), foot=(6, 116, 242, 153), gauge=(234, 57), roll=True),
}


def spare_card(p, w, h, seed):
    """Fields for the cards nobody fills in yet. Returns the small dollar signs to lay on the finished picture."""
    spec, marks = SPARE_CARDS[seed], []
    kx, ky = w/spec['size'][0], h/spec['size'][1]
    olive = (182, 175, 152)
    p.paint(p.rect(3*kx, 3*ky, w-3*kx, h-3*ky, 2), olive, .55)

    def field(box, tone):
        x0, y0, x1, y1 = (round(v*k) for v, k in zip(box, (kx, ky, kx, ky)))
        p.paint(p.rect(x0, y0, x1, y1, 2), kit.RULE)
        inset = p.rect(x0+1, y0+1, x1-1, y1-1, 1)
        p.paint(inset, tone)
        p.bevel(1-inset, 2, .24, inside=inset)
        return x0, y0, x1, y1

    if 'band' in spec:
        field(spec['band'], (172, 164, 141))
    if 'names' in spec:
        *box, rows = spec['names']
        x0, y0, x1, y1 = field(box, kit.IVORY)
        for i in range(1, rows):
            y = round(y0+(y1-y0)*i/rows)
            p.paint(p.rect(x0+1, y, x1-1, y+1), kit.RULE, .7)
    for box in spec.get('slots', ()):
        field(box, kit.IVORY)
    for *box, count in spec.get('prices', ()):
        x0, y0, x1, y1 = field(box, (226, 217, 188))
        split = round(x0+30*kx)
        p.paint(p.rect(x0+1, y0+1, split, y1-1), kit.IVORY)
        marks += [((x0+split)/2+(i-(count-1)/2)*6*kx, (y0+y1)/2, y1-y0-3) for i in range(count)]
    if 'foot' in spec:
        field(spec['foot'], kit.IVORY)
    if 'gauge' in spec:
        x, y, r = spec['gauge'][0]*kx, spec['gauge'][1]*ky, 24.5*ky
        cup = p.circle(x, y, r)
        p.shadow(cup, .6, 1.2, 2, .45)
        p.paint(cup, kit.brushed(w, h, seed+7, *kit.NICKEL))
        p.bevel(cup, 2, .6)
        hollow = p.circle(x, y, r*.80)
        p.paint(hollow, kit.IVORY)
        p.bevel(1-hollow, 2, .5, inside=hollow)
    if spec.get('roll'):
        title = p.rect(5, 3, 238*kx, 27*ky, 3)
        p.shadow(title, .5, 2, 2, .55)
        p.paint(title, kit.IVORY)
        p.tone(p.rect(5, 22*ky, 238*kx, 27*ky)*title, -.18)
        p.bevel(title, 1.5, .29)
    return marks


def card(w, h, seed, header=True, window=False):
    p = _pic(w, h)
    # The next member's rating starts inside the preceding card cell.
    bottom = h - 5 if seed == 3004 else h
    body = p.rect(0, 0, w, bottom, min(6, min(w, h) * 0.05))
    p.paint(body, kit.brushed(w, h, seed, *kit.NICKEL))
    rim = max(2, min(w, h) * 0.03)
    face = p.rect(rim, rim, w - rim, bottom - rim, 2)
    p.paint(face, kit.stock(w, h, seed + 1, kit.SECTION))
    p.paint(face - p.shrink(face, 1), kit.RULE)
    p.bevel(body, 1.5, 0.45)
    p.bevel(1 - face, 1.5, 0.3, inside=face)
    counters = []
    if seed in SPARE_CARDS:
        for x, y, tall in spare_card(p, w, h, seed):
            counters.append((small_dollar(tall), x, y))
    elif seed == 22046:
        p.paint(p.rect(w*.05,h*.26,w*.94,h*.74), (255,249,232))
    elif seed in (1029, 1085):
        # Frame the name, gauge strip and action band as a unit.
        # The small set has its own card size and text baselines.
        def field(x0, top, x1, bottom, tone):
            x, y = round(x0*w/260), round(top*h/158)
            right, end = round(x1*w/260), round(bottom*h/158)
            p.paint(p.rect(x,y,right,end,3), kit.RULE)
            inset = p.rect(x+1, y+1, right-1, end-1, 2)
            p.paint(inset, tone)
            p.bevel(1-inset, 2, .24, inside=inset)
        # Tall caps and descenders leave no room for rules between names.
        field(85, 25, 236, 86, kit.IVORY)
        field(85, 86, 246, 114, (180, 170, 147))
        field(4, 113, 249, 154, kit.IVORY)
        # Lift the header off the darker counter strip. Keep the live
        # name box clear of rules, including the long compact surnames.
        if seed == 1029:
            # The gauge is live; this is the nickel cup that it lies in.
            x, y, r = w*232/260, h*55/158, h*.165
            cup = p.circle(x, y, r)
            p.shadow(cup, .6, 1.2, 2, .45)
            p.paint(cup, kit.brushed(w, h, seed+7, *kit.NICKEL))
            p.bevel(cup, 2, .6)
            hollow = p.circle(x, y, r*.80)
            p.paint(hollow, (214, 207, 188))
            p.bevel(1-hollow, 2, .5, inside=hollow)
        # The heading is written on a narrow roll of paper that throws a shadow on the card.
        title = p.rect(5, 3, w*.90, h*.15, 3)
        p.shadow(title, .5, 2, 2, .55)
        p.paint(title, kit.IVORY)
        for low, high, tone in ((.112, .15, -.16), (.13, .15, -.18)):
            p.tone(p.rect(5, h*low, w*.90, h*high)*title, tone)
        p.bevel(title, 1.5, .29)
        if seed == 1029:
            # The separate plate is wider than the portrait and crosses the card
            # edge. Rule the card itself, flush with the live square on each bank.
            x, y, side = (2, 24, 64) if w < 240 else (3, 25, 80)
            p.paint(p.rect(x-1, y-1, x+side+1, y+side+1), kit.RULE)
        for j, name in enumerate(('fedora','pistol','car')):
            if seed == 1085 and j != 2:
                continue
            x, y = w*(100+49*j)/260, h*99/158
            if seed == 1085:
                # The staff card shares this band with five rating slots, unlike the lieutenant card.
                x += 6 if w < 240 else 4
            r = h*.083
            p.paint(p.rect(x-r,y-r,x+2.45*r,y+r,3),(132,121,99))
            p.paint(p.circle(x,y,r),kit.INK)
            p.paint(p.circle(x,y,r-1),kit.CARD)
            if name == 'car':
                counters.append((counter_car(17 if w < 240 else 22), x, y))
            elif name == 'fedora':
                counters.append((counter_hat(round(1.7*r)), x, y))
            else:
                icon(p,name,x-r,y-r,r*2,kit.INK,kit.LACQUER_RED)
    elif seed == 25000:
        # The diplomacy card: a row of five gilt-edged boxes along its foot, no header rule.
        sx, sy = w / 263, h / 128
        for k in range(5):
            x0, y0 = (14 + 49 * k) * sx, 71.5 * sy
            x1, y1, t = x0 + 43.5 * sx, y0 + 39.5 * sy, max(1.5, 2.5 * sx)
            inner = p.rect(x0 + t, y0 + t, x1 - t, y1 - t)
            frame = np.clip(p.rect(x0, y0, x1, y1) - inner, 0, 1)
            p.paint(frame, (160, 138, 84))
            p.bevel(frame, 1, .5)
            p.bevel(1 - inner, 1, .3, inside=inner)
    elif seed == 3004:
        # Underline the baselines rather than running a rule through each surname.
        for y in (.295, .54, .79):
            p.paint(p.rect(w*.385,h*y,w-6,h*y+1),kit.INK_SOFT,.32)
    elif seed == 1065:
        # The sprite cell includes clearance below the actual button row.
        # Draw only inside the bottom band, not over the outer frame.
        p = _pic(w, h)
        # Equal native-pixel interiors; card_text anchors to the same slip, not the label records.
        # On the large card the money key reaches under the sprite's edge: leave its rim in sight.
        row, left = (14, 1) if w < 50 else (18, 4)
        p.paint(p.rect(left,1,w-1,2*row+4), kit.RULE)
        p.paint(p.rect(left+1,2,w-2,2+row), (220, 192, 162))
        p.paint(p.rect(left+1,3+row,w-2,3+2*row), kit.CARD)
    elif header and h > 40:
        p.paint(p.rect(rim + 4, rim + h * 0.16, w - rim - 4, rim + h * 0.16 + 1.2), kit.LACQUER_RED, 0.7)
    if window:
        s = min(h - 2 * rim - 8, w * 0.35)
        p.paint(p.rect(rim + 4, rim + 4, rim + 4 + s, rim + 4 + s, 2), (200, 190, 166))
    image = p.image(threshold=0.5)
    for mark, x, y in counters:
        image.alpha_composite(mark, (round(x-mark.width/2), round(y-mark.height/2)))
    return image


def clip_back(w, h, seed):
    """The two live buttons sit at the ends of a raised brass arch."""
    p = _pic(w, h)
    pad = h * .12
    body = p.rect(pad, 1, w-pad, h+8, h*.5)
    inner = p.rect(2*pad, 4, w-2*pad, h+8, h*.42)
    p.paint(body, kit.BRASS_DARK)
    p.paint(inner, kit.brushed(w, h, seed))
    p.bevel(body, 3, .6)
    p.bevel(inner, 3, .5)
    return p.image(threshold=.5)


def panel(w, h, seed):
    p = _pic(w, h)
    body = p.rect(0, 0, w, h, min(6, min(w, h) * 0.06))
    p.paint(body, kit.brushed(w, h, seed))
    inner = p.rect(4, 4, w - 4, h - 4, 3)
    p.paint(inner, kit.leather(w, h, seed + 1))
    p.bevel(body, 2, 0.5)
    p.bevel(1 - inner, 2, 0.45, inside=inner)
    return p.image(threshold=0.5)


def plate(w, h, seed, colour=kit.IVORY, mark=None):
    p = _pic(w, h)
    kit.plate(p, 0, 0, w, h, seed, colour)
    if mark:
        text(p, mark, w * 0.18, h * 0.18, w * 0.64, h * 0.64, kit.INK, None)
    return p.image(threshold=0.5)


def scene(w, h, seed, icon_name):
    if icon_name in ('jail','rope','grave','house','pistol','trio'):
        return illustrations.snapshot(w,h,seed,icon_name)
    return vault.paint(w,h,seed,icon_name)


def curl(w, h, seed, corner='top'):
    """A turned-down page corner; 'bottom' folds up from the lower left."""
    p = _pic(w, h)
    fold = p.poly([(0, 0), (w, 0), (0, h)] if corner == 'top' else [(0, 0), (w, h), (0, h)])
    p.shadow(fold, 1.5, 1.5, 2, 0.4)
    p.paint(fold, kit.paper(w, h, seed, kit.PAPER_SHADE))
    p.bevel(fold, 1.5, 0.4)
    return p.image(threshold=0.5)


def selection(w, h, seed):
    return outline(w, h, seed, kit.LACQUER_RED, max(2, min(w, h) * 0.03))


def star(w, h, seed, half=False, empty=False):
    # Half frames are narrower cuts of the same shape, not half of a smaller star.
    width = (19 if h == 17 else 15) if half else w
    p = _pic(width, h)
    cx, cy = width/2, h*.54
    def shape(r):
        points = []
        for j in range(10):
            a = j*math.pi/5
            length = r if j % 2 == 0 else r*.46
            points.append((cx+length*math.sin(a), cy-length*math.cos(a)))
        return p.poly(points)
    radius = min(width*.52, h*.42)
    p.paint(shape(radius), (55, 33, 21))
    face = shape(radius-1.85)
    if empty:
        p.paint(face, kit.CARD)
    else:
        p.paint(face, kit.brushed(width,h,seed-int(half),(255,249,173),(255,195,30),(184,83,13)))
        p.paint(face*p.poly([(0,0),(width,0),(cx,cy),(0,h)]), (255,244,132), .65)
    if half:
        p.a *= p.rect(0,0,math.ceil(cx),h)
    return p.image(threshold=.5).crop((0,0,w,h))


def bar(w, h, seed, k=None, n=1):
    p = _pic(w, h)
    body = p.rect(0, 0, w, h, h * 0.4)
    p.paint(body, kit.brushed(w, h, seed))
    p.bevel(body, max(1, h * 0.12), 0.5)
    m = max(2, h * 0.2)
    slot = p.rect(m, m, w - m, h - m, h * 0.25)
    p.paint(slot, kit.paper(w, h, seed + 1, kit.IVORY))
    if k:
        p.paint(slot * p.rect(0, 0, m + (w - 2 * m) * k / n, h), kit.LACQUER_RED)
    p.bevel(1 - slot, max(1, h * 0.08), 0.35, inside=slot)
    return p.image(threshold=0.5)


def arrow(w, h, seed, d, state='n'):
    p = _pic(w, h)
    colour = {'n': kit.LACQUER_RED, 'p': (234, 174, 70), 'b': (170, 150, 140)}[state]
    if d in enamel.ART:
        from PIL import Image, ImageOps
        mark = enamel.ART[d].resize((w,h), Image.Resampling.LANCZOS)
        dark = kit.INK_SOFT if state == 'b' else (93, 19, 12)
        coloured = ImageOps.colorize(mark.convert('L'), dark, colour)
        coloured.putalpha(mark.getchannel('A').point(lambda a: 255 if a >= 128 else 0))
        return coloured
    arrow_shape(p, d, 1, 1, w - 2, h - 2, colour, kit.INK)
    return p.image(threshold=0.5)


def clipboard(w, h, seed):
    p = _pic(w,h)
    board = p.rect(0,h*.105,w,h,10)
    p.paint(board,kit.wood(w,h,seed,(191,117,52),(110,58,23)))
    p.bevel(board,3,.5)
    for i, c in enumerate((kit.PAPER_SHADE, (247, 237, 212))):
        sheet = p.rect(w*(.09+i*.09),h*(.14+i*.01),w-6,h-5)
        p.shadow(sheet,1,2,2,.45)
        p.paint(sheet,kit.stock(w,h,seed+i,c))
    # Plain writing surface: the live list and search box have
    # different row pitches. Let the shadow of the jaw fall across both.
    jaw = p.rect(.45*w,.10*h,.66*w,.18*h,2)
    p.shadow(jaw,2,4,4,.6)
    p.paint(jaw,kit.brushed(w,h,seed,(128,142,151),(23,25,34),(55,59,62)))
    p.paint(p.rect(.45*w,.164*h,.66*w,.174*h),kit.NICKEL[0],.85)
    p.bevel(jaw,2,.4)
    for x in (.477*w, .632*w):
        p.paint(p.circle(x,.135*h,3.4), kit.INK)
        p.paint(p.circle(x,.135*h,2.5), kit.NICKEL[0])
        p.paint(p.line([(x-1.8,.135*h+1),(x+1.8,.135*h-1)],1), kit.INK_SOFT)
    return p.image(threshold=.5)


def clasp(w,h,seed):
    p = _pic(w,h)
    ring = p.ring(w*.5,h*.45,h*.42,h*.17)
    feet = p.poly([(w*.35,h*.46),(w*.65,h*.46),(w*.72,h),(w*.28,h)])
    mask = np.maximum(ring,feet) * (1-p.circle(w*.5,h*.45,h*.17))
    p.paint(mask,kit.brushed(w,h,seed,kit.IVORY,(152,153,149),(47,46,47)))
    p.bevel(mask,2,.7)
    return p.image(threshold=.5)


def filters(w,h,seed,names):
    # The primary rail leaves its right half for the secondary group.
    slots = catalog.sockets(w, h, seed, len(names))
    p = _pic(w,h)
    strip = p.rect(0,0,w,h,4)
    if seed in (26247, 5195):
        strip *= p.rect(0,slots[0][1]-4,w,h)
    p.paint(strip,kit.brushed(w,h,seed,(189,155,98),(137,105,60),(83,61,39)))
    p.bevel(strip,1.5,.5)
    image = p.image(threshold=.5)
    for i,(x,y,n) in enumerate(slots):
        patch = tile(n,n,seed+i+1,names[i])
        image.paste(patch,(x,y),patch)
    return image


def graph_panel(p, w, h):
    """Recess the plot inside the mount. The shorter title overlaps its top edge."""
    mount = p.rect(w*.012, h*.026, w*.988, h*.805, 4)
    p.paint(mount, (212, 208, 172), .97)
    p.bevel(1-mount, 2, .4, inside=mount)
    for step in (0, 4):         # the mount's upper corners are cut in two small steps
        for x in (w*.012+step, w*.988-6-step):
            p.tone(p.rect(x, h*.026+4-step, x+6, h*.026+5-step), -.22)
    for left, top, bottom, raised in ((.062, .06, .752, False), (.105, .008, .089, True)):
        x, y = round(w*left), round(h*top)
        face = p.rect(x, y, w-x, round(h*bottom), 2)
        p.paint(face, kit.IVORY if raised else kit.stock(w, h, 1928, (247, 239, 217), (222, 211, 184)))
        p.paint(face-p.shrink(face, 1), kit.RULE)
        if raised:
            p.bevel(face, 4, .44)
            for side in (x+6, w-x-7):
                p.paint(p.rect(side, y, side+1, h*bottom), kit.BRASS)
        else:
            p.bevel(1-face, 2, .25, inside=face)
            # The spread folds down the middle, softly: the chart is drawn over it.
            xs = (np.arange(w*p.ss, dtype=np.float32)/p.ss)[None, :]*np.ones((h*p.ss, 1), np.float32)
            p.tone(np.exp(-((xs-w/2)/(w*.02))**2)*face, -.034)
            p.tone(np.exp(-((xs-w/2-w*.03)/(w*.016))**2)*face, .05)


def spread(w, h, seed, legend=False, sample=False):
    """Two facing pages for the full-spread pages; the graphs spread carries a legend of the four gang inks."""
    p = _pic(w, h)
    sheet = p.rect(0, 0, w, h, 4)
    p.paint(sheet, kit.stock(w, h, seed))
    xs = (np.arange(w * p.ss, dtype=np.float32) / p.ss)[None, :]
    p.tone(np.exp(-((xs - w / 2) / (w * 0.03)) ** 2) * np.ones((h * p.ss, 1), np.float32) * sheet, -0.08)
    p.paint(np.clip(sheet - p.shrink(sheet, 2), 0, 1), kit.PAPER_SHADE)
    if legend:
        # Keep the former stock as a palette sample only. The large spread
        # would otherwise recolour unrelated portraits and buttons.
        frames = [(.135,.81,.865,.914)]
        if sample:
            frames[:0] = [(.055,.06,.945,.77),(.11,.01,.89,.09)]
        else:
            graph_panel(p, w, h)
        for x0,y0,x1,y1 in frames:
            frame = p.rect(w*x0,h*y0,w*x1,h*y1,3)
            p.paint(frame,kit.IVORY,.85)
            p.bevel(frame,3,.42)
        if sample:
            kit.deco_corners(p,10,12,w-10,h*.785,18,kit.INK_SOFT,1)
        # Live series swatches flank the dark names on pale stock.
        for k in range(4):
            chip = p.rect(w*(.018+.241*k),h*.928,w*(.25+.241*k),h*.988,4)
            p.paint(chip,kit.CARD)
            p.bevel(chip,2,.5)
    return p.image(threshold=0.5)


def back_arrow(w, h, seed, state='n'):
    """A curved "go back" arrow rising from the foot of a dark round vignette and turning left: sepia at rest,
    red when lit (state b) and red in a red frame when pressed (p)."""
    p = _pic(w, h)
    y, x = np.mgrid[:p.ss*h, :p.ss*w].astype(np.float32) / p.ss
    r = np.clip(np.hypot((x - w*.55)/(w*.62), (y - h*.45)/(h*.75)), 0, 1)[..., None]
    lit, edge = ((214, 196, 150), (40, 30, 18)) if state == 'n' else ((206, 206, 202), (22, 22, 24))
    p.paint(p.full(), (np.array(lit, np.float32)*(1 - r) + np.array(edge, np.float32)*r) / 255)
    p.tone(kit.box_blur(np.random.default_rng(seed).random(p.a.shape).astype(np.float32), 1)*.10 - .05, 1.0)
    cx, cy, a, b = w*.42, h*1.02, w*.24, h*.64
    path = [(cx + a*math.cos(t), cy - b*math.sin(t)) for t in np.linspace(0, math.pi/2, 24)]
    shaft = p.stroke(path, h*.31)
    head = p.poly([(w*.15, cy - b), (cx + 1, cy - b - h*.33), (cx + 1, cy - b + h*.33)])
    arrow = np.clip(shaft + head, 0, 1)
    p.shadow(arrow, -w*.04, -h*.05, 2.5, .55)
    if state == 'n':
        p.paint(arrow, (176, 150, 104))
        p.bevel(arrow, 2.2, .55)
    else:
        p.paint(arrow, (236, 22, 18))
        p.bevel(arrow, 1.6, .35)
    if state == 'p':
        frame = np.clip(p.full() - p.rect(2, 2, w - 2, h - 2), 0, 1)
        p.paint(frame, (214, 30, 24))
    return p.image(threshold=0.5)


def furled_flag(w, h, seed, mirror, faded=False):
    """A striped flag gathered on its pole beside the ballot: canton on the pole side, deep folds and a drooping
    hem; faded is the same cloth in sepia (the inactive side)."""
    p = _pic(w, h)
    red, white, blue = ((126, 102, 70), (226, 214, 180), (74, 60, 42)) if faded else \
                       ((196, 34, 40), (240, 234, 222), (34, 52, 118))
    pole = p.stroke([(w*.90, h*.0), (w*.91, h*1.0)], max(1.6, w*.04))
    p.paint(pole, (150, 124, 70) if faded else (196, 158, 70))
    p.bevel(pole, 1.0, .5)
    U = [(.42, .03), (.92, .02), (.97, .22), (1.0, .42), (.95, .63), (.92, .86), (.80, .97), (.66, .90),
         (.52, .99), (.34, .89), (.16, .83), (.03, .62), (0.0, .40), (.10, .30), (.26, .15)]
    cloth = p.poly([(w*u, h*v) for u, v in U])
    y, x = np.mgrid[:p.ss*h, :p.ss*w].astype(np.float32)
    u, v = x/(p.ss*w), y/(p.ss*h)
    # stripes sag between the folds; the folds run down and out from the gathered top
    s = (v - .16*(.9 - u) + .012*np.sin(u*23 + seed % 7)) * 14.5
    stripe = (np.floor(s) % 2 == 0)
    col = np.where(stripe[..., None], np.array(red, np.float32)/255, np.array(white, np.float32)/255)
    canton = (u > .60) & (v < .36 - .06*(.92 - u)) & (v > .015)
    col = np.where(canton[..., None], np.array(blue, np.float32)/255, col)
    stars = canton & (((x/p.ss) % 5 < 1.3) & ((y/p.ss + 2.5*((x/p.ss)//5 % 2)) % 5 < 1.3))
    col = np.where(stars[..., None], np.array(white, np.float32)/255, col)
    fold = u - .16*(1 - v)
    light = .80 + .34*np.sin(fold*21 + 1.3) + .08*np.sin(fold*47) - .16*np.abs(u - .55)
    col = col * np.clip(light, .45, 1.2)[..., None]
    p.paint(cloth, np.clip(col, 0, 1))
    p.bevel(cloth, 1.4, .45)
    p.paint(p.stroke([(w*.89, h*.0), (w*.93, h*.05)], max(1.2, w*.03)), (150, 124, 70) if faded else (214, 180, 96))
    img = p.image(threshold=0.5)
    return img.transpose(Image.Transpose.FLIP_LEFT_RIGHT) if mirror else img


def flag(w, h, seed, colour, hanging, mirror):
    """Silk wings tucked behind the portrait mount, with a folded outer edge."""
    p = _pic(w,h)
    hem = w*(.21 if hanging else .29)
    cloth = p.poly([(2,h*.05),(w,h*.04),(w,h*.92),(hem,h*.86)])
    p.paint(cloth,kit.paper(w,h,seed,colour,tuple(c//2 for c in colour)))
    y,x = np.mgrid[:p.ss*h,:p.ss*w]
    fold = x/(p.ss*w) - .18*y/(p.ss*h)
    light = .94+.27*np.sin(fold*6)-.22*fold+.12*np.cos(fold*15)
    p.rgb *= light[...,None]
    p.paint(p.poly([(hem,h*.86),(w,h*.92),(w,h),(w*.62,h*.87)]),tuple(c//2 for c in colour))
    p.bevel(cloth,1.2,.35)
    img = p.image(threshold=0.5)
    return img.transpose(0) if mirror else img


# A small stroke font for numbers and signs (no letters): polylines on a 10 x 16 grid -------------------------------

GLYPHS = {
    '0': [[(5, 1), (8, 3), (9, 8), (8, 13), (5, 15), (2, 13), (1, 8), (2, 3), (5, 1)]],
    '1': [[(3, 4), (6, 1), (6, 15)], [(3, 15), (9, 15)]],
    '2': [[(1, 4), (3, 1), (7, 1), (9, 4), (8, 7), (1, 15), (9, 15)]],
    '3': [[(1, 2), (8, 1), (5, 7), (9, 10), (8, 14), (5, 15), (1, 14)]],
    '4': [[(7, 15), (7, 1), (1, 11), (9, 11)]],
    '5': [[(9, 1), (2, 1), (1, 7), (6, 6), (9, 9), (8, 14), (5, 15), (1, 14)]],
    '6': [[(8, 1), (4, 2), (1, 8), (2, 14), (5, 15), (8, 13), (8, 9), (5, 7), (1, 9)]],
    '7': [[(1, 1), (9, 1), (4, 15)]],
    '8': [[(5, 7), (2, 5), (2, 2), (5, 1), (8, 2), (8, 5), (5, 7), (1, 10), (2, 14), (5, 15), (8, 14), (9, 10), (5, 7)]],
    '9': [[(9, 7), (5, 9), (2, 7), (2, 3), (5, 1), (8, 3), (9, 8), (8, 13), (3, 15)]],
    '$': [dollar.bowls(5, 8, 3.4, -5.8, 3), [(5, 0), (5, 16)]],
    '+': [[(5, 4), (5, 12)], [(1, 8), (9, 8)]],
    '-': [[(1, 8), (9, 8)]],
    '%': [[(1, 15), (9, 1)], [(2, 2), (4, 2), (4, 5), (2, 5), (2, 2)], [(6, 11), (8, 11), (8, 14), (6, 14), (6, 11)]],
}


@cache
def digit_font():
    """Private build input (see THIRD_PARTY.md), never a run-time dependency."""
    path = os.environ.get('OPENGOC_DIGIT_FONT')
    default = Path.home() / '.cache' / 'opengoc' / 'CourierPrime-Regular.ttf'
    if not path and not default.is_file():
        return None  # the small, no-font kit still has the stroke alphabet
    return ImageFont.truetype(path or str(default), 128)


def typeset(p, s, x, y, w, h, fill, edge, font):
    # Use one baseline and cap height, not the ink bounds of each numeral.
    _, top, _, bottom = font.getbbox(digits)
    strip = Image.new('L', (round(font.getlength(s)), bottom-top))
    ImageDraw.Draw(strip).text((0, -top), s, font=font, fill=255)
    # The cells have unequal widths, even within a row. Don't let the narrow
    # one change the height of a 1 or 9 in a multi-digit count.
    height = min(round(h), 14)
    if not p.a.any() and edge:
        height = min(height, 9)
    elif h > 16:
        height = min(height, round(h*.6))
    width = min(round(w+1), round(height*.94*len(s)))
    mask = Image.new('L', (p.w, p.h))
    mask.paste(strip.resize((width, height), Image.Resampling.LANCZOS),
               (round(x+(w-width)/2), round(y+(h-height)/2)))

    def coverage(image):
        return np.asarray(image).repeat(p.ss, axis=0).repeat(p.ss, axis=1)

    # Badges and plates already have a ground. Pre-blend the loose digits
    # against their paper or dark surround before reducing to a binary key.
    ink = coverage(mask)
    if edge:
        p.paint(coverage(mask.filter(ImageFilter.MaxFilter(3))) >= 96, edge)
    elif not p.a.any():
        p.paint(ink >= 24, kit.SECTION)
    p.paint(ink.astype(np.float32)/255, fill)


def text(p, s, x, y, w, h, fill, edge):
    if any(ch.isdigit() for ch in s) and (font := digit_font()) is not None:
        typeset(p, s, x, y, w, h, fill, edge, font)
        return
    n = len(s)
    gw = min(w / n, h * 10 / 16)
    k = gw / 10
    ox = x + (w - gw * n) / 2
    oy = y + (h - 16 * k) / 2
    lw = max(1.8, k * 2.55)
    for colour, width in ((edge, lw + 1.7), (fill, lw)):
        if colour is None:
            continue
        for i, ch in enumerate(s):
            for path in GLYPHS.get(ch, []):
                mask = p.stroke([(ox + i * gw + u * k, oy + v * k) for u, v in path], width)
                # Print each dot solidly, including the tiny cash and priority numerals.
                dots = mask.reshape(p.h, p.ss, p.w, p.ss).mean(axis=(1, 3)) >= .45
                p.paint(dots.repeat(p.ss, axis=0).repeat(p.ss, axis=1), colour)


def digit(w, h, seed, ch, style='gold'):
    p = _pic(w, h)
    fill, edge = {'gold': (kit.BRASS_LIGHT, kit.BRASS_DARK), 'white': (kit.IVORY, (60, 50, 40)),
                  'ink': (kit.INK, None), 'green': ((60, 96, 60), (24, 40, 24))}[style]
    if style == 'green':
        # Ballot shares sit between the previous plate and the next hat.
        text(p, ch, .5, 3, w-1, h-8, kit.INK, None)
    else:
        text(p, ch, 0.5, 0.5, w - 1, h - 1, fill, edge)
    return p.image(threshold=0.5)
