# SPDX-License-Identifier: GPL-3.0-or-later
"""Recipes for the organiser's page sprites, built from the kit (kit.py): tiles, round buttons, rails, side tabs,
cards, paper, photo frames, clips, digits, gauges, bars, arrows, vignettes, side views of weapons and cars, flags.

Every recipe takes the sprite's width and height and returns an RGBA picture of exactly that size, with alpha
0 or 255. `catalog.py` says which recipe draws which sprite.
"""
import math

import numpy as np

import illustrations
import kit
import vault
from kit import Glyph

STATE_RIM = {'n': kit.BRASS, 'p': kit.LACQUER_RED, 'b': (150, 142, 128)}
GANG = [(176, 40, 44), (40, 128, 60), (52, 92, 168), (210, 150, 40)]


# Pictograms beyond the toolbar set (100-unit grid, one ink and one accent) ----------------------------------------

def icon(pic, name, x, y, size, ink=kit.INK, accent=kit.LACQUER_RED, paper=kit.CARD):
    if not name:
        return
    g = Glyph(pic, x, y, size)
    p = pic
    P = lambda m, c: p.paint(m, c)  # noqa: E731
    if name in ('trend','compare'):
        P(g.line([(7,8),(7,89),(95,89)],3),ink)
        P(g.line([(9,67),(29,22),(46,49),(68,30),(93,74)],5),accent)
        if name == 'compare':
            P(g.line([(9,19),(39,66),(62,50),(75,63),(92,12)],4),GANG[2])
            P(g.line([(9,70),(29,62),(48,78),(76,39),(92,50)],4),GANG[1])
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
        P(g.stroke([(64, 34), (56, 28), (44, 28), (36, 34), (36, 44), (44, 49), (56, 51), (64, 56), (64, 66), (56, 72), (44, 72), (36, 66)], 6), ink)
        P(g.stroke([(50, 20), (50, 80)], 4.5), ink)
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
    elif name in ('pistol', 'tommy', 'knife'):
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
        P(g.poly([(50, 4), (88, 18), (82, 66), (50, 96), (18, 66), (12, 18)]), ink)
        P(g.poly([(50, 14), (78, 25), (73, 62), (50, 86), (27, 62), (22, 25)]), accent)
        icon(pic, 'star', x + size * 0.3, y + size * 0.28, size * 0.4, ink, kit.BRASS_LIGHT, paper)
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
        P(g.ring(40, 40, 33, 22), ink)
        P(g.ellipse(17, 17, 63, 63), (187, 219, 231))
        P(g.stroke([(25, 40), (55, 40)], 6), ink)
        if name == 'zoom_in':
            P(g.stroke([(40, 25), (40, 55)], 6), ink)
        P(g.stroke([(62, 62), (88, 88)], 12), accent)
    elif name == 'home_pin':
        icon(pic, 'house', x, y, size, ink, (24, 97, 130), paper)
        P(g.poly([(60, 45), (96, 58), (83, 64), (96, 82), (86, 91), (72, 72), (65, 85)]), accent)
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


def tile(w, h, seed, icon_name=None, state='n'):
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
    if icon_name:
        m = min(w, h) - 2 * rim
        s = m * 0.98
        faded = state == 'b'
        icon(p, icon_name, (w - s) / 2, (h - s) / 2, s, (128, 120, 108) if faded else kit.INK,
             (150, 132, 120) if faded else kit.LACQUER_RED, (196, 188, 170) if faded else kit.IVORY if state == 'p' else kit.CARD)
    return p.image(threshold=0.5)


def round_button(w, h, seed, icon_name=None, state='n'):
    p = _pic(w, h)
    r = min(w, h) / 2 - 0.5
    cx, cy = w / 2, h / 2
    if 18000 <= seed < 18021:
        r *= .87
        seal = p.circle(cx,cy,r)
        p.paint(seal,(208,205,197))
        ink = (156,151,141) if state == 'b' else (38,36,32)
        p.paint(p.ring(cx,cy,r,r-2),kit.LACQUER_RED if state == 'p' else ink)
        p.paint(p.ring(cx,cy,r-4,r-5),ink)
        icon(p,icon_name,cx-r*.69,cy-r*.69,r*1.38,ink,ink,kit.PAPER)
        return p.image(threshold=.5)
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
    p.paint(face, kit.leather(w, h, seed, (110, 34, 28), (60, 16, 12)))
    p.paint(p.ring(w / 2, h / 2, r, r * 0.82), kit.brushed(w, h, seed + 1))
    p.bevel(face, max(1, r * 0.12), 0.5)
    text(p, str(n), w * 0.2, h * 0.24, w * 0.6, h * 0.52, kit.IVORY, kit.INK)
    return p.image(threshold=0.5)


def stack(w, h, seed, names, right=False):
    """Normal group items live in the background; disabled and selected states cover them."""
    p = _pic(w,h)
    x = w*(.66 if right else .47)
    step = h/12 if h > 300 else h/6.5
    size = round(step*.92)
    body = p.rect(x-step*.55,1,x+step*.55,h-1,5)
    p.paint(body,kit.brushed(w,h,seed,(193,191,175),kit.PAPER,(159,163,156)))
    p.bevel(body,1.5,.55)
    image = p.image(threshold=.5)
    for j, name in enumerate(names):
        y = step*((.24 if right else 1.2)+j)
        patch = tile(size,size,seed+j,name)
        image.paste(patch,(round(x-size/2),round(y)),patch)
    return image


def rail(w, h, seed, slots=0):
    """A tall ivory rail with brass caps: the frames that hold the order verbs and tab columns."""
    p = _pic(w, h)
    body = p.rect(0, 0, w, h, min(w, 12) * 0.5)
    p.paint(body, kit.paper(w, h, seed, (222, 222, 209), (182, 186, 181)))
    p.bevel(body, max(1.5, w * 0.06), 0.5)
    if seed == 22033:
        for x in (.33,.63):
            groove = p.rect(w*x-3,h*.07,w*x+3,h*.75,2)
            p.paint(groove,kit.INK_SOFT,.6)
            p.bevel(1-groove,1,.5,inside=groove)
        return p.image(threshold=.5)
    if seed in (30,24000,24035,24036,24037,24038):
        count = 8 if seed == 30 else 5 if seed == 24000 else 3
        image = p.image(threshold=.5)
        step = round(h/(count+.2))
        for i in range(count):
            thumb = side_tab(w-4,step-1,seed+i+1,True,selected=False)
            image.paste(thumb,(4,3+i*step),thumb)
        return image
    if seed == 16000:
        compact = h > 150
        if compact:
            # The small strip includes the clipboard socket above the three resource selectors.
            p.paint(p.circle(21,30,16), kit.PAPER_SHADE)
            icon(p,'document',9,18,24)
        for j, name in enumerate(('bust_hat', 'car', 'pistol')):
            x, y, s = (21,63+32*j,28) if compact else (22,28+41*j,37)
            p.paint(p.circle(x,y,s/2), (151,144,110))
            p.paint(p.circle(x,y,s*.42), kit.PAPER)
            icon(p,name,x-s*.4,y-s*.4,s*.8)
        return p.image(threshold=.5)
    groove = p.rect(w * 0.22, w * 0.5, w * 0.78, h - w * 0.5, w * 0.2)
    p.tone(groove, -0.08)
    p.bevel(1 - groove, max(1, w * 0.04), 0.35, inside=groove)
    for cy in (w * 0.22, h - w * 0.22):
        cap = p.rect(w * 0.1, cy - w * 0.14, w * 0.9, cy + w * 0.14, w * 0.1)
        p.paint(cap, kit.brushed(w, h, seed + 2))
        p.bevel(cap, 1, 0.6)
    return p.image(threshold=0.5)


def side_tab(w, h, seed, active, selected=True):
    """A lieutenant's tab on the binder's left edge: a card with a round left end; active ones show a hatted bust."""
    p = _pic(w, h)
    r = min(w, h) * 0.35
    body = p.rect(0, 0, w + r, h, r)
    colors = ((194, 35, 18), (98, 16, 14)) if active and selected else ((150, 140, 120), (110, 100, 84))
    p.paint(body, kit.leather(w, h, seed, *colors))
    p.bevel(body, max(1, w * 0.06), 0.5)
    rim = max(2, w * 0.12)
    face = p.rect(rim, rim, w, h - rim, r * 0.6)
    p.paint(face, kit.paper(w, h, seed + 1, kit.IVORY if active else (206, 198, 178)))
    p.bevel(1 - face, max(1, rim * 0.5), 0.3, inside=face)
    s = min(w - rim * 2, h - rim * 2) * 0.95
    if active and s >= 6:
        n = int(s)
        image = p.image(threshold=.5)
        top = (h-n)//2 if seed >= 24000 else int(rim)
        image.paste(illustrations.snapshot(n,n,seed,'hat'), ((w-n)//2,top))
        if seed >= 24000:
            image.paste(GANG[(seed-1)%4],(w-5,top,w,top+n))
        return image
    return p.image(threshold=0.5)


def paper(w, h, seed, lines=False, clip=None, curl=False, tone=kit.PAPER):
    p = _pic(w, h)
    sheet = p.rect(0, 0, w, h)
    if seed == 22026:
        p.paint(sheet,kit.paper(w,h,seed,(233,214,150)))
        step = 26 if w > 280 else 22
        top = 52 if w > 280 else 35
        for j in range(13):
            y = top + j*step
            p.paint(p.rect(6,y,w-5,y+1),kit.INK_SOFT)
            if j < 12:
                text(p,str(j+1),w*.07,y+5,w*.08,step-10,kit.INK,None)
        for x in (6,w*.2,w*.715,w-6):
            p.paint(p.rect(x,top,x+1,top+step*12),kit.INK_SOFT)
        icon(p,'ledger',w*.42,1,top-2)
        return p.image(threshold=.5)
    if seed in (7046,8003,8025):
        # Rounded ruled job slip. The button row sits below the writing area.
        p.paint(p.rect(0,1,w,h,10), kit.brushed(w,h,seed,kit.CARD,kit.INK_SOFT,kit.INK))
        slip = p.rect(4,4,w-4,h-5,8)
        p.paint(slip,kit.paper(w,h,seed,(252,235,184)))
        p.bevel(slip,3,.3)
        for y in (.27,.41,.55,.69):
            p.paint(p.rect(8,h*y,w-8,h*y+1),(129,125,122),.55)
        return p.image(threshold=.5)
    if seed == 1002:
        tone = (217,216,208)
    p.paint(sheet, kit.paper(w, h, seed, tone))
    if lines:
        step = max(6, min(18, h / 12))
        y = step * 1.6
        while y < h - 3:
            p.paint(p.rect(3, y, w - 3, y + 1), (150, 160, 176), 0.5)
            y += step
        if seed == 1002:
            p.paint(p.circle(w*.08,h*.36,w*.031),kit.INK_SOFT,.5)
            p.paint(p.circle(w*.081,h*.365,w*.027),kit.IVORY)
        else:
            p.paint(p.rect(w * 0.12, 0, w * 0.12 + 1, h), kit.LACQUER_RED, 0.35)
    p.paint(np.clip(sheet - p.shrink(sheet, 1), 0, 1), kit.PAPER_SHADE, 0.9)
    if curl:
        c = min(w, h) * 0.12
        p.paint(p.poly([(w - c, h), (w, h - c), (w, h)]), kit.LEATHER_DARK)
        fold = p.poly([(w - c, h), (w, h - c), (w - c, h - c)])
        p.paint(fold, kit.paper(w, h, seed + 3, kit.PAPER_SHADE))
    if clip:
        s = min(w, h, 90) * 0.32
        cx = s * 0.2 if clip == 'left' else w - s * 1.1
        paperclip(p, cx, -s * 0.1, s * 0.9, s * 1.4, clip == 'right')
    return p.image(threshold=0.5)


def ledger(w,h,seed):
    """Banded double-entry sheet. The small set crops the paper down to the table itself."""
    p = _pic(w,h)
    p.paint(p.rect(0,0,w,h),kit.paper(w,h,seed))
    if h < 30:
        p.tone(p.a.copy(),-.12)
        return p.image(threshold=.5)
    compact = w < 300
    start, step = (0,14) if compact else (29,17)
    x0, x1 = (0,w) if compact else (9,w-7)
    for j in range(27):
        y = start+j*step
        shade = (188,155,124) if j >= 21 else (157,153,133) if j%2 == 0 else (205,196,163)
        p.paint(p.rect(x0,y,x1,y+step), shade, .55)
        p.paint(p.rect(x0,y,x1,y+.8),kit.INK_SOFT,.4)
    for x in (x0,w*.486,x1-1):
        p.paint(p.rect(x,start,x+1,start+27*step),kit.INK_SOFT,.4)
    return p.image(threshold=.5)


def newsprint(w, h, seed):
    """A column of type suggested by grey rules (no letters)."""
    p = _pic(w, h)
    sheet = p.rect(0, 0, w, h)
    p.paint(sheet, kit.paper(w, h, seed, (222, 223, 227), (193, 197, 201)))
    if h <= 25:
        for y in (1,h-2):
            p.paint(p.rect(0,y,w,y+.85),kit.INK_SOFT)
        return p.image(threshold=.5)
    if w < 60:
        p.tone(sheet,-.08)
        p.bevel(sheet,4,.25)
        return p.image(threshold=.5)
    cols = max(1, round(w / 89))
    cw = w / cols
    boxes = []
    rng = seed
    for c in range(cols):
        y = 6
        while y < h - 6:
            rng = (rng * 1103515245 + 12345) & 0x7FFFFFFF
            end = (c+1)*cw-4 - (rng%5)*3
            x = c*cw+4
            while x < end-2:
                rng = (rng * 1103515245 + 12345) & 0x7fffffff
                width = 2+rng%8
                boxes.append((x,y,min(x+width,end),y+1+(rng>>8)%2))
                x += width+1
            y += 4 if w > 480 else 3
    p.paint(p.rects(boxes), (74, 71, 67), 0.73)
    return p.image(threshold=0.5)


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
    frame = np.clip(p.rect(0, 0, w, h) - p.rect(b, b, w - b, h - b), 0, 1)
    p.paint(frame, kit.paper(w, h, seed, colour))
    p.bevel(frame, 1.5, 0.4)
    if clip:
        s = min(w, h) * 0.3
        paperclip(p, w - s * 1.2, -s * 0.05, s * 0.8, s * 1.4, True)
    return p.image(threshold=0.5)


def outline(w, h, seed, colour=kit.BRASS, width=2):
    p = _pic(w, h)
    p.paint(np.clip(p.rect(0, 0, w, h, 2) - p.rect(width, width, w - width, h - width, 1), 0, 1), colour)
    return p.image(threshold=0.5)


def card(w, h, seed, header=True, window=False):
    p = _pic(w, h)
    body = p.rect(0, 0, w, h, min(6, min(w, h) * 0.05))
    p.paint(body, kit.brushed(w, h, seed, *kit.NICKEL))
    rim = max(2, min(w, h) * 0.03)
    face = p.rect(rim, rim, w - rim, h - rim, 2)
    p.paint(face, kit.paper(w, h, seed + 1, kit.IVORY))
    p.bevel(body, 1.5, 0.45)
    p.bevel(1 - face, 1.5, 0.3, inside=face)
    if seed == 22046:
        p.paint(p.rect(w*.05,h*.26,w*.94,h*.74), (255,249,232))
    elif seed in (1029, 1085):
        # The three lines start below the action strip. Keep the counter digits clear on their right.
        for j in range(4):
            y = (24+18*j)*h/158
            p.paint(p.rect(w*.33,y,w*.94,y+1), kit.INK_SOFT, .65)
        for j, name in enumerate(('fedora','pistol','car')):
            if seed == 1085 and j != 2:
                continue
            x, y = w*(100+49*j)/260, h*99/158
            r = h*.083
            p.paint(p.rect(x-r,y-r,x+2.45*r,y+r,3),(114,107,89))
            p.paint(p.circle(x,y,r),kit.INK)
            p.paint(p.circle(x,y,r-1),kit.CARD)
            icon(p,name,x-r,y-r,r*2,kit.INK,kit.LACQUER_RED)
    elif seed == 3004:
        for y in (.18,.4,.62,.84):
            p.paint(p.rect(w*.36,h*y,w-6,h*y+1),kit.INK_SOFT,.55)
    elif seed == 1065:
        p.paint(p.rect(2,h*.43,w-2,h*.43+1),kit.INK_SOFT,.6)
    elif header and h > 40:
        p.paint(p.rect(rim + 4, rim + h * 0.16, w - rim - 4, rim + h * 0.16 + 1.2), kit.LACQUER_RED, 0.7)
    if window:
        s = min(h - 2 * rim - 8, w * 0.35)
        p.paint(p.rect(rim + 4, rim + 4, rim + 4 + s, rim + 4 + s, 2), (200, 190, 166))
    return p.image(threshold=0.5)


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


def curl(w, h, seed):
    p = _pic(w, h)
    fold = p.poly([(0, 0), (w, 0), (0, h)])
    p.shadow(fold, 1.5, 1.5, 2, 0.4)
    p.paint(fold, kit.paper(w, h, seed, kit.PAPER_SHADE))
    p.bevel(fold, 1.5, 0.4)
    return p.image(threshold=0.5)


def selection(w, h, seed):
    return outline(w, h, seed, kit.LACQUER_RED, max(2, min(w, h) * 0.03))


def star(w, h, seed, half=False):
    p = _pic(w, h)
    s = min(w, h)
    icon(p, 'star', (w - s) / 2, (h - s) / 2, s, kit.INK, kit.BRASS)
    if half:
        p.a *= p.rect(0, 0, w / 2, h)
    p.bevel(p.a.copy(), 1, 0.5)
    return p.image(threshold=0.5)


def pie(w, h, seed, k, n, small=False):
    """A round gauge: an ivory face with a red wedge for k of n, clockwise from the top."""
    p = _pic(w, h)
    r = min(w, h) / 2 - 0.5
    cx, cy = w / 2, h / 2
    bezel = p.circle(cx, cy, r)
    p.paint(bezel, kit.brushed(w, h, seed) if not small else kit.leather(w, h, seed))
    p.bevel(bezel, max(1, r * 0.1), 0.6)
    face = p.circle(cx, cy, r * 0.8)
    p.paint(face, kit.paper(w, h, seed + 1, kit.IVORY))
    if k:
        a = 2 * math.pi * k / n
        pts = [(cx, cy)] + [(cx + r * 0.8 * math.sin(a * t / 40), cy - r * 0.8 * math.cos(a * t / 40)) for t in range(41)]
        p.paint(p.poly(pts) * face, kit.LACQUER_RED)
    p.bevel(1 - face, max(1, r * 0.08), 0.35, inside=face)
    return p.image(threshold=0.5)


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
    colour = {'n': kit.LACQUER_RED, 'p': (200, 70, 50), 'b': (170, 150, 140)}[state]
    arrow_shape(p, d, 1, 1, w - 2, h - 2, colour, kit.INK)
    return p.image(threshold=0.5)


def money_roll(w, h, seed):
    p = _pic(w, h)
    roll = p.rect(w * 0.08, h * 0.02, w * 0.92, h * 0.98, w * 0.08)
    p.paint(roll, kit.paper(w, h, seed, (186, 198, 170), (140, 156, 128)))
    p.bevel(roll, max(1, w * 0.03), 0.5)
    p.paint(np.clip(roll - p.shrink(roll, max(2, w * 0.05)), 0, 1), (96, 118, 92), 0.8)
    band = p.rect(0, h * 0.4, w, h * 0.6, h * 0.05)
    p.paint(band, kit.brushed(w, h, seed + 1))
    p.bevel(band, max(1, h * 0.03), 0.6)
    for cx in (h * 0.1, w - h * 0.1):
        knob = p.circle(cx, h * 0.5, h * 0.1)
        p.paint(knob, kit.brushed(w, h, seed + 2))
        p.bevel(knob, 1.5, 0.6)
    return p.image(threshold=0.5)


def clipboard(w, h, seed):
    p = _pic(w,h)
    board = p.rect(0,h*.105,w,h,10)
    p.paint(board,kit.wood(w,h,seed,(162,86,39),(74,32,15)))
    p.bevel(board,3,.5)
    for i, c in enumerate((kit.PAPER_SHADE, kit.IVORY)):
        sheet = p.rect(w*(.09+i*.09),h*(.14+i*.01),w-6,h-5)
        p.shadow(sheet,1,2,2,.45)
        p.paint(sheet,kit.paper(w,h,seed+i,c))
    jaw = p.rect(.45*w,.10*h,.66*w,.18*h,2)
    p.shadow(jaw,2,4,4,.6)
    p.paint(jaw,kit.brushed(w,h,seed,(128,142,151),(23,25,34),(55,59,62)))
    p.paint(p.rect(.45*w,.164*h,.66*w,.174*h),kit.NICKEL[0],.85)
    p.bevel(jaw,2,.4)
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
    switch = seed == 26247
    step = (43 if w==50 else 36) if switch else h/8.25
    n = round(step*.91)
    x = (w-n)//2 if switch or w<45 else 3
    top = (78 if w==44 else 6) if switch else 3
    p = _pic(w,h)
    strip = p.rect(0,0,w,h,4)
    if switch:
        strip *= p.rect(0,top-4,w,h)
    p.paint(strip,kit.wood(w,h,seed,(151,110,68),(66,42,29),True))
    p.bevel(strip,1.5,.5)
    image = p.image(threshold=.5)
    for i,name in enumerate(names):
        patch = tile(n,n,seed+i+1,name)
        image.paste(patch,(x,top+round(i*step)),patch)
    return image


def spread(w, h, seed, legend=False):
    """Two facing pages for the full-spread pages; the graphs spread carries a legend of the four gang inks."""
    p = _pic(w, h)
    sheet = p.rect(0, 0, w, h, 4)
    p.paint(sheet, kit.paper(w, h, seed))
    xs = (np.arange(w * p.ss, dtype=np.float32) / p.ss)[None, :]
    p.tone(np.exp(-((xs - w / 2) / (w * 0.03)) ** 2) * np.ones((h * p.ss, 1), np.float32) * sheet, -0.08)
    p.paint(np.clip(sheet - p.shrink(sheet, 2), 0, 1), kit.PAPER_SHADE)
    if legend:
        for x0,y0,x1,y1 in [(.055,.06,.945,.77),(.11,.01,.89,.09),(.135,.81,.865,.914)]:
            frame = p.rect(w*x0,h*y0,w*x1,h*y1,3)
            p.paint(frame,kit.IVORY,.85)
            p.bevel(frame,3,.42)
        kit.deco_corners(p,10,12,w-10,h*.785,18,kit.INK_SOFT,1)
        # The legend has live dark labels; use light tints of the four inks, not solid dark swatches.
        for k,c in enumerate([(249,122,116),(111,188,133),(122,171,237),(247,189,74)]):
            chip = p.rect(w*(.018+.241*k),h*.928,w*(.25+.241*k),h*.988,4)
            p.paint(chip,c)
            p.bevel(chip,2,.5)
    return p.image(threshold=0.5)


def marker(w, h, seed, colour):
    p = _pic(w, h)
    p.paint(p.stroke([(1, 1), (1, h * 0.6), (w - 1, h * 0.6), (w - 1, 1)], max(2, h * 0.12)), (220, 216, 206))
    tri = p.poly([(w * 0.3, h * 0.95), (w * 0.7, h * 0.95), (w * 0.5, h * 0.35)])
    p.paint(tri, colour)
    p.bevel(tri, 1, 0.5)
    return p.image(threshold=0.5)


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
    '$': [[(8, 3), (5, 2), (2, 4), (3, 7), (7, 9), (8, 12), (5, 14), (2, 13)], [(5, 0), (5, 16)]],
    '+': [[(5, 4), (5, 12)], [(1, 8), (9, 8)]],
    '-': [[(1, 8), (9, 8)]],
    '%': [[(1, 15), (9, 1)], [(2, 2), (4, 2), (4, 5), (2, 5), (2, 2)], [(6, 11), (8, 11), (8, 14), (6, 14), (6, 11)]],
}


def text(p, s, x, y, w, h, fill, edge):
    n = len(s)
    gw = min(w / n, h * 10 / 16)
    k = gw / 10
    ox = x + (w - gw * n) / 2
    oy = y + (h - 16 * k) / 2
    lw = max(1.2, k * 2.2)
    for layer, (colour, width) in enumerate(((edge, lw * 1.9), (fill, lw))):
        if colour is None:
            continue
        for i, ch in enumerate(s):
            for path in GLYPHS.get(ch, []):
                p.paint(p.stroke([(ox + i * gw + u * k, oy + v * k) for u, v in path], width), colour)


def digit(w, h, seed, ch, style='gold'):
    p = _pic(w, h)
    fill, edge = {'gold': (kit.BRASS_LIGHT, kit.BRASS_DARK), 'white': (kit.IVORY, (60, 50, 40)),
                  'ink': (kit.INK, None), 'green': ((60, 96, 60), (24, 40, 24))}[style]
    text(p, ch, 0.5, 0.5, w - 1, h - 1, fill, edge)
    return p.image(threshold=0.5)
