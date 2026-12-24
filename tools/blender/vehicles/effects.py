# SPDX-License-Identifier: GPL-3.0-or-later
"""Flashes, flames, thrown things and the marks under people: every street object type that has several animations.

The pack's ordinary table gives each type one picture per direction. These types get a table of their own instead,
street-effects.tsv, one row per animation: type, animation, directions, frames, first picture. The pictures follow
direction by direction, frame by frame. street.rs replaces the type's animations by these rows (drawing only).
"""
from math import cos, exp, pi, sin
from random import Random

from . import impacts, layout, sundry_layout

FIRE = {'pale': (255, 232, 118), 'amber': (244, 164, 50), 'flame': (252, 92, 18), 'ember': (218, 30, 12)}
# The gang colours of the marks; red alone must be the slot the game recolours for further gangs (street.rs: RED_MARK).
MARKS = {'red': (250, 6, 6), 'green': (6, 204, 6), 'blue': (18, 18, 190), 'orange': (255, 126, 6),
         'navy': (10, 20, 92), 'white': (250, 250, 250)}
RED = 179
# Street palette slots that only the flat stand-in tiles draw with, free once the city is rendered.
SLOTS = {1: FIRE['ember'], 36: MARKS['green'], 37: MARKS['orange'], 38: MARKS['blue'], 39: MARKS['navy']}
FRAME = layout.WIDTH, layout.HEIGHT
EMPTY = (1, 1, 0, 0, 1, 1), b'\0'


def crop(dots, frame):
    """A sprite record of {(x, y): ink}."""
    if not dots:
        return EMPTY
    left, top = min(x for x, _ in dots), min(y for _, y in dots)
    w, h = max(x for x, _ in dots) - left + 1, max(y for _, y in dots) - top + 1
    pixels = bytearray(w*h)
    for (x, y), ink in dots.items():
        pixels[(y - top)*w + x - left] = ink
    return (w, h, left, top, *frame), bytes(pixels)


# ---- fire

def burn(heat, box, rng, inks, ragged=.16):
    """Pixels hot enough to show, from white-hot to ember; the noise frays the edge and mottles the inside."""
    dots = {}
    for y in range(box[1], box[3]):
        for x in range(box[0], box[2]):
            h = heat(x + .5, y + .5)
            h += rng.uniform(-ragged, ragged)*(h > .08)
            if h > .16:
                dots[x, y] = inks['pale' if h > .86 else 'amber' if h > .54 else 'flame' if h > .32 else 'ember']
    return dots


def fireball(moment, inks):
    """The blast of a fire bomb: three lobes that swell, then break up."""
    rng = Random(f'effects/fireball/{moment}')
    wide, high = ((3.7, 3.1), (5.9, 4.9), (8.9, 6.9), (9.8, 8.2), (12.4, 9.5), (12.9, 10), (9.4, 7.2), (4.2, 3.1))[moment]
    hot = (.86, .98, 1, 1, .98, .9, .66, .5)[moment]
    lobes = [(0, .08, .92), (-.55, -.1, .86), (.55, -.04, .86), (.05, -.5, .8), (.02, .55, .7)]

    def heat(x, y):
        u, v = (x - 64)/wide, (y - 58.6)/high
        return hot*max(k*exp(-2.1*((u - a)**2 + (v - b)**2)) for a, b, k in lobes)
    dots = burn(heat, (34, 34, 94, 84), rng, inks, .19)
    if moment >= 6:  # only sparks are left
        dots = {at: ink for at, ink in dots.items() if rng.random() < (.8 if moment == 6 else .7)}
    return crop(dots, FRAME)


def patch(moment, dying, inks):
    """A flame on the ground, flickering in place, or going out."""
    if dying and moment == 7:
        return EMPTY
    rng = Random(f'effects/patch/{dying}/{moment}')
    left = 1 - .068*moment if dying else 1
    tall, wide = 14*left + rng.uniform(-.6, .6), 4.6*left**.6
    lean, hot = rng.uniform(-.9, .9), (1.1, 1, .82, .74, .66, .52, .42)[moment] if dying else 1.1

    def heat(x, y):
        up = (64 - y)/tall
        if not 0 <= up < 1:
            return 0
        # Rounded below, drawn out to a tip above.
        body = wide*min(1, (up/.2 + .35)**.5)*(1 - max(0, up - .18)/.82)**.8 + .5
        return hot*(1 - (abs(x - 63.3 - lean*up)/body)**2)*(1.06 - .85*abs(up - .26))
    dots = burn(heat, (54, 46, 74, 64), rng, inks, .2)
    if dying and moment >= 5:
        dots = {at: ink for at, ink in dots.items() if rng.random() < .72}
    return crop(dots, FRAME)


# Type: the seats that shoot (metres ahead), where the glass is (metres out, up). Two seats a side in a car, one in a truck.
WINDOWS = {34: ((.03,), .73, 1.5), 35: ((.1, -.55), .70, 1.36), 36: ((.13, -.68), .71, 1.38)}
REACH, MUZZLE = .86, .21  # metres


def muzzle(kind, anim, direction, inks):
    """Gunfire out of a car window: a blunt bright root at the glass, tapering outwards."""
    seats, out, up = WINDOWS[kind]
    side, seat = divmod(anim, len(seats))
    rng = Random(f'effects/muzzle/{kind}/{anim}/{direction}')
    turn, s = layout.yaw(direction), 1 if side == 0 else -1
    hot = {}
    for _ in range(2600):
        t, a, r = rng.random(), rng.uniform(0, 2*pi), rng.random()**.5
        girth = MUZZLE*(1 - t)**.62 + .02
        x, y, z = seats[seat] + girth*r*cos(a), s*(out + REACH*t), up + girth*r*sin(a)*.9 - .1*t
        u = layout.SCALE*(x*cos(turn) - y*sin(turn))
        v = layout.SCALE*((x*sin(turn) + y*cos(turn))*sin(layout.PITCH) + z*cos(layout.PITCH))
        at = int(layout.WIDTH/2 + u), int(layout.GROUND - v)
        hot[at] = max(hot.get(at, 0), (1.3 - .75*t)*(1 - .62*r*r) + rng.uniform(-.12, .06))
    dots = {at: inks['pale' if h > .98 else 'amber' if h > .72 else 'flame' if h > .48 else 'ember'] for at, h in hot.items()
            if h > .36 or rng.random() < .7}
    return crop(dots, FRAME)


# ---- marks

def line(dots, a, b, ink):
    n = max(abs(b[0] - a[0]), abs(b[1] - a[1]), 1)
    for i in range(n + 1):
        # Halves always go the same way, so two such lines side by side leave no hole.
        dots[int(a[0] + (b[0] - a[0])*i/n + .5), int(a[1] + (b[1] - a[1])*i/n + .5)] = ink


def arrow(dots, tip, way, size, ink):
    """A head pointing `way`, on the slant of the street: twice as wide as deep."""
    dx, dy = way
    for k in range(size + 1):
        for j in range(-2*k, 2*k + 1) if dy else range(-(k//2), k//2 + 1):
            dots[(tip[0] + j, tip[1] - dy*k) if dy else (tip[0] - dx*k, tip[1] + j)] = ink


WAYS = (-1, 0), (1, 0), (0, -1), (0, 1)


def ring(centre, reach, sizes, ink):
    """Four heads round one spot, tips outwards."""
    dots = {}
    for way in WAYS:
        size = sizes[0] if way[0] else sizes[1]
        if size >= 0:
            arrow(dots, (centre[0] + way[0]*reach[0], centre[1] + way[1]*reach[1]), way, size, ink)
    return dots


def person_mark(ink, count=None):
    """Under one person: four small heads. While he is chosen they open into a closed diamond and back, six pictures."""
    centre, reach = (64, 64), (10, 5)
    if count is None:
        return crop(ring(centre, reach, (2, 1), ink), FRAME)
    dots = {}
    # How far each side of the diamond is drawn from its corners, of the ten pixels between two of them.
    length = (0, 1, 2, 3, 4, 5)[count]
    corner = {way: (centre[0] + way[0]*reach[0], centre[1] + way[1]*reach[1]) for way in WAYS}
    for a in WAYS[:2]:
        for b in WAYS[2:]:
            for start, end in ((a, b), (b, a)):
                (x0, y0), (x1, y1) = corner[start], corner[end]
                line(dots, (x0, y0), (x0 + round((x1 - x0)*length/10), y0 + round((y1 - y0)*length/10)), ink)
    return crop(dots, FRAME)


def tag_mark(ink, count):
    """The mark of a tagged person: two bars on the slant of the street that thicken and close into a frame."""
    dots = {}
    for side in (-1, 1):
        # One bar runs up to the right behind the person, the other in front of him.
        x0, y0 = (52, 64) if side < 0 else (64, 70)
        for t in range(1 + (count > 0) + (count > 3)):
            line(dots, (x0, y0 - side*t), (x0 + 12, y0 - 6 - side*t), ink)
    reach = (0, 0, 2, 4, 6, 6)[count]
    if reach:
        for (x, y), way in (((52, 64), 1), ((76, 64), -1)):
            line(dots, (x, y), (x + way*reach, y + way*reach//2), ink)
        for (x, y), way in (((64, 70), -1), ((64, 58), 1)):
            line(dots, (x, y), (x + way*reach, y + way*reach//2), ink)
    if count == 5:
        line(dots, (56, 64), (64, 68), ink)
        line(dots, (64, 60), (72, 64), ink)
    return crop(dots, FRAME)


def car_mark(ink, count=None):
    """Round a car: the same heads far apart, growing while its passenger is chosen."""
    size = ((5, 2), (1, 0), (2, 1), (3, 1), (4, 2), (5, 2), (6, 3))[0 if count is None else count + 1]
    return crop(ring((55, 42), (52, 25), size, ink), (111, 78))


def hand(colours, inks):
    """A raised open palm, drawn large and reduced: 'this one is on an order'."""
    from PIL import Image, ImageDraw
    k = 8
    im = Image.new('RGBA', (18*k, 19*k))
    draw = ImageDraw.Draw(im)
    skin, shade, rim = (236, 200, 164), (190, 140, 104), (92, 60, 44)

    def stroke(a, b, width, fill):
        (x0, y0), (x1, y1) = ((v*k for v in p) for p in (a, b))
        w = width*k
        draw.line((x0, y0, x1, y1), fill=fill, width=round(w))
        for x, y in ((x0, y0), (x1, y1)):
            draw.ellipse((x - w/2, y - w/2, x + w/2, y + w/2), fill=fill)
    fingers = (((5.4, 9), (4.2, 4.2)), ((7.8, 8.6), (7.4, 2.6)), ((10.2, 8.6), (10.6, 2.6)), ((12.4, 9.4), (13.8, 4.6)),
               ((5.4, 13.6), (2.0, 10.0)))
    for grow, fill in ((.9, rim), (0, skin)):
        for a, b in fingers:
            stroke(a, b, 2 + grow, fill)
        g = grow/2
        draw.rounded_rectangle(((4.4 - g)*k, (8 - g)*k, (13.4 + g)*k, (17 + g)*k), 2.6*k, fill=fill)
    for x in (6.6, 9, 11.4):
        draw.line((x*k, 4.6*k, x*k, 8.6*k), fill=shade, width=5)
    draw.arc((5*k, 10*k, 12*k, 17*k), 190, 300, fill=shade, width=5)
    draw.line((6*k, 11.2*k, 12.4*k, 10.4*k), fill=shade, width=4)
    small = im.resize((18, 19), Image.Resampling.BOX)
    dots = {}
    for y in range(small.height):
        for x in range(small.width):
            r, g, b, a = small.getpixel((x, y))
            if a >= 128:
                dots[55 + x, 54 + y] = impacts.nearest(colours, (r, g, b), inks)
    return crop(dots, FRAME)


def marks(colours, claimed, skin):
    ink = {name: impacts.nearest(colours, rgb) for name, rgb in MARKS.items()}
    ink['red'] = RED
    if claimed:
        ink.update(green=36, orange=37, blue=38, navy=39)
    first4 = [ink[n] for n in ('red', 'green', 'blue', 'orange')]
    yield from ([[person_mark(i)]] for i in (*first4, ink['navy'], ink['white']))
    yield from ([[person_mark(i, n) for n in range(6)]] for i in first4)
    yield [[tag_mark(ink['white'], n) for n in range(6)]]
    yield [[hand(colours, skin)]]
    yield from ([[car_mark(i)]] for i in first4)
    yield from ([[car_mark(i, n) for n in range(6)]] for i in first4)


# ---- the bank

def animations(source, colours, inks, own_palette, rendered_city):
    """Type -> animations -> directions -> frames of sprite records."""
    from ..extras import sprite
    if rendered_city:
        for slot, rgb in SLOTS.items():
            colours[slot] = rgb
    if own_palette:
        colours[RED] = MARKS['red']
    fire = {name: impacts.nearest(colours, rgb) for name, rgb in FIRE.items()}
    types = {32: impacts.animations(colours, own_palette), 33: list(marks(colours, rendered_city, inks)),
             12: [[[patch(m, dying, fire) for m in range(8)]] for dying in (False, True)]}
    for kind, (seats, _, _) in WINDOWS.items():
        types[kind] = [[[EMPTY, muzzle(kind, a, d, fire), EMPTY] for d in range(16)] for a in range(2*len(seats))]
    if (source / sundry_layout.CORNER_FILE).is_file():
        s = sundry_layout
        # Few enough of these to use any ink of the finished street, whichever kit brought it.
        inks = [i for i in range(1, 256) if i not in impacts.KEPT and i not in impacts.SLOTS.values()]
        flying = {k: [[sprite(source / s.thrown(k, d, f), colours, inks, s.THROWN, s.THROWN) for f in range(s.TUMBLE)]
                      for d in range(s.FACINGS)] for k in ('fire', 'bomb')}
        types[10] = [flying['fire'], [[fireball(m, fire) for m in range(8)]]]
        types[11] = [flying['bomb']]
        from .furniture import FRAME as TALL, RENDER
        for kind, name in s.REFUSE.items():
            types[kind] = [[[sprite(source / s.refuse(name, d), colours, inks, RENDER, TALL)] for d in range(4)]]
        types[25] = [[[sprite(source / s.CORNER_FILE, colours, inks, s.CORNER, s.CORNER)]]]
    return types


def replace(records, source, colours, inks, directions, own_palette, rendered_city):
    """Append every picture and return the table. The types' old single pictures become their first one."""
    rows = []
    for kind, anims in sorted(animations(source, colours, inks, own_palette, rendered_city).items()):
        records[kind*directions:(kind + 1)*directions] = [anims[0][0][0]]*directions
        for a, dirs in enumerate(anims):
            rows.append(f'{kind}\t{a}\t{len(dirs)}\t{len(dirs[0])}\t{len(records)}\n')
            records.extend(picture for frames in dirs for picture in frames)
    return ''.join(rows)
