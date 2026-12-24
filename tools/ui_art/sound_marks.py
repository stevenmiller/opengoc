# SPDX-License-Identifier: GPL-3.0-or-later
"""The sound controls of the options page, drawn afresh.

Effects are a red and orange burst lettered BANG, music a pair of beamed notes. Each is a slider grip on its
own, a key on khaki stock, and struck through with a red no-entry sign when that sound is off. The slider rail
also carries both keys (struck through on the large rail) and a red play mark in its sockets.
"""
import math
import os
from functools import cache
from pathlib import Path
from random import Random

import numpy as np
from PIL import Image, ImageFont

import kit

KHAKI_STOCK = ((190, 184, 134), (146, 140, 92))
RED, ORANGE, YELLOW, INK = (210, 36, 24), (244, 146, 34), (252, 230, 48), (16, 14, 12)


@cache
def _font_path():
    # The private headline font of the EXTRA! page (see THIRD_PARTY.md); without it the burst has no letters.
    default = Path.home() / '.cache' / 'opengoc' / 'AlfaSlabOne-Regular.ttf'
    return os.getenv('NEWS_FONT') or (str(default) if default.is_file() else None)


def _star(cx, cy, r, inner, points, rnd):
    pts = []
    for i in range(2 * points):
        a = -math.pi / 2 + math.pi * i / points + rnd.uniform(-.07, .07)
        rr = r * (1 if i % 2 == 0 else inner) * rnd.uniform(.88, 1.04)
        pts.append((cx + rr * math.cos(a), cy + rr * math.sin(a)))
    return pts


def burst(p, cx, cy, r, seed):
    rnd = Random(seed)
    outer = p.poly(_star(cx, cy, r, .56, 12, rnd))
    p.paint(outer, RED)
    p.paint(p.poly(_star(cx, cy, r * .80, .58, 12, rnd)), ORANGE)
    p.tone(p.circle(cx, cy, r * .34), .25)
    p.bevel(outer, max(.8, r * .06), .35)
    path = _font_path()
    if path is None:
        return
    probe = ImageFont.truetype(path, 100)
    size = 100 * r * 1.62 * p.ss / probe.getlength('BANG')
    font = ImageFont.truetype(path, max(4, round(size)))
    word = p._mask(lambda dr, s: dr.text((cx * s, cy * s), 'BANG', font=font, anchor='mm', fill=255))
    edge = np.clip(kit.box_blur(word, max(1, r * .07) * p.ss) * 4, 0, 1)
    p.paint(edge, (190, 24, 16))
    p.paint(word, YELLOW)


def note(p, cx, cy, r, tall=1.0):
    """Two beamed notes inside a box of about 2r (taller stems with tall > 1)."""
    stem = max(1, r * .12)
    rise = r * 1.25 * tall
    base = cy + (rise - r * 1.25) / 2
    heads = [(cx - r * .42, base + r * .62), (cx + r * .52, base + r * .48)]
    top = [(x + r * .27, y - rise) for x, y in heads]
    mark = np.zeros_like(p.a)
    for (hx, hy), (tx, ty) in zip(heads, top):
        mark = np.maximum(mark, p.ellipse(hx - r * .33, hy - r * .24, hx + r * .33, hy + r * .24))
        mark = np.maximum(mark, p.rect(tx - stem, ty, tx, hy))
    (ax, ay), (bx, by) = top
    mark = np.maximum(mark, p.poly([(ax - stem, ay), (bx, by), (bx, by + r * .3), (ax - stem, ay + r * .3)]))
    p.shadow(mark, max(.5, r * .06), max(.5, r * .06), max(.5, r * .08), .35)
    p.paint(mark, INK)
    p.tone(mark * p.circle(heads[0][0] - r * .1, heads[0][1] - r * .08, r * .1), .45)


def no_sign(p, cx, cy, r):
    ring = p.ring(cx, cy, r, r * .84)
    d = r * .66
    bar = p.stroke([(cx + d, cy - d), (cx - d, cy + d)], r * .17)
    p.paint(np.clip(ring + bar * p.circle(cx, cy, r), 0, 1), (232, 18, 14))


def mark(p, name, cx, cy, r, seed, crossed=False):
    if name == 'bang':
        burst(p, cx, cy, r, seed)
    else:
        note(p, cx, cy, r * .82)
    if crossed:
        no_sign(p, cx, cy, r * .98)


def socket(p, x0, y0, x1, y1, seed, light=True):
    box = p.rect(x0, y0, x1, y1)
    p.paint(box, kit.stock(p.w, p.h, seed, *KHAKI_STOCK))
    if light:
        p.paint(box - p.shrink(box, 1), (226, 220, 172))
    p.bevel(box, 1.2, .45)


def grip(w, h, name, seed):
    """A slider grip: the bare burst or note, cut out."""
    p = kit.Pic(w, h)
    if name == 'note':
        # the note grip is tall and narrow: fill its height
        r = min(w / 1.9, h / 2.25)
        note(p, w / 2, h / 2, r, tall=(h - r * .9) / (r * 1.25 + r * .2) * .8)
    else:
        mark(p, name, w / 2, h / 2, min(w, h) / 2 - .5, seed)
    return p.image(threshold=.5)


def key(w, h, name, crossed, seed):
    """A khaki key carrying the burst or the note, struck through when that sound is off."""
    p = kit.Pic(w, h)
    socket(p, 0, 0, w, h, seed)
    mark(p, name, w / 2, h / 2, min(w, h) * .42, seed, crossed)
    image = p.image()
    image.putalpha(255)
    return image


def play(p, x0, y0, x1, y1, seed):
    w, h = x1 - x0, y1 - y0
    tri = p.poly([(x0 + w * .3, y0 + h * .14), (x0 + w * .82, y0 + h * .5), (x0 + w * .3, y0 + h * .86)])
    p.paint(tri, kit.stock(p.w, p.h, seed, (206, 34, 30), (150, 20, 22)))
    p.bevel(tri, 1, .3)


def rail_marks(image, seed):
    """Prints the off keys and the play mark into the slider rail's sockets (fractions of the 800 rail)."""
    w, h = image.size
    p = kit.Pic(w, h)
    fx, fy = w / 106, h / 414
    # The large rail shows both sounds struck through, the small one shows them plain.
    for name, (x0, x1) in (('bang', (4, 51)), ('note', (55, 102))):
        socket(p, x0 * fx, 317 * fy, x1 * fx, 363 * fy, seed)
        mark(p, name, (x0 + x1) / 2 * fx, 340 * fy, 20 * fx, seed, crossed=w >= 100)
    socket(p, 7 * fx, 370 * fy, 49 * fx, 408 * fy, seed + 1)
    play(p, 7 * fx, 370 * fy, 49 * fx, 408 * fy, seed)
    marks = p.image()
    out = image.copy()
    out.alpha_composite(marks)
    return out
