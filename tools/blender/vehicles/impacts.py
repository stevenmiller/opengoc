# SPDX-License-Identifier: GPL-3.0-or-later
"""The sparks where a bullet strikes: our own particles, thrown out from one point and drawn as single pixels.

Three kinds, picked by the game at random: a burst of chips and dust, a few white glints, and a wide spray with
blue in it. Each has three moments. Street object type 32 (effects.py packs it with the others).
"""
from math import cos, pi, sin
from random import Random

KINDS, MOMENTS = 3, 3
# As the figures: bottom-centre anchored, the burst at a standing person's chest.
FRAME, STRIKE = (128, 96), (64, 50)
INKS = {'white': (250, 250, 250), 'gold': (222, 204, 112), 'brass': (166, 168, 88),
        'ice': (136, 218, 228), 'blue': (28, 78, 160)}
# Greys of the street palette that no kit draws with. They take the spark colours the city has no ink for.
SLOTS = {'brass': 210, 'ice': 192, 'blue': 48}
# Never picked: the transparent slot and the ones the game recolours for gang markers (street.rs: FAN_MARK_INDEX, RED_MARK).
KEPT = {0, 7, 62, 92, 94, 179}

# Per kind: seed, half width and height of the last moment in pixels, how far out each moment is, and the particles as
# (ink, count, nearest and farthest share of that reach, first and last moment they show).
BURSTS = (
    (4, 11, 7, (.45, .7, 1), (
        ('white', 3, .25, .6, 0, 2), ('white', 5, .2, .6, 1, 1), ('gold', 2, .5, .9, 0, 2), ('gold', 4, .1, .5, 1, 1),
        ('brass', 2, .7, 1, 0, 2), ('brass', 3, .6, 1.05, 1, 2))),
    (2, 8, 5, (.22, .45, 1), (
        ('white', 2, .7, 1, 0, 2), ('white', 3, .6, 1, 1, 2), ('white', 1, .2, .5, 2, 2))),
    (3, 18, 6, (.27, .52, 1), (
        ('white', 3, .02, .2, 0, 2), ('white', 2, .02, .16, 1, 2), ('ice', 3, .6, 1, 0, 2), ('ice', 2, .5, .9, 1, 2),
        ('brass', 1, .3, .5, 0, 2), ('brass', 2, .15, .4, 1, 2), ('blue', 3, .55, .95, 1, 2))),
)


def nearest(colours, rgb, slots=range(1, 256)):
    return min((i for i in slots if i not in KEPT),
               key=lambda i: sum((a - b) ** 2 for a, b in zip(colours[i], rgb)))


def particles(kind):
    seed, wide, high, _, groups = BURSTS[kind]
    rng = Random(f'impact/{kind}/{seed}')  # string seeds do not depend on the Python run
    for ink, count, near, far, first, last in groups:
        turn = rng.uniform(0, 1)
        for n in range(count):
            # All round, more of it above than below, evenly but not regularly.
            angle = 2 * pi * ((n + rng.uniform(-.3, .3)) / count + turn)
            reach = rng.uniform(near, far)
            up = sin(angle)
            yield ink, reach * wide * cos(angle), reach * high * (up if up > 0 else up * .6), first, last


def picture(kind, moment, inks):
    """One sprite record: header and pixels."""
    out = BURSTS[kind][3][moment]
    dots = {}
    for ink, x, y, first, last in particles(kind):
        if first <= moment <= last:
            # Thrown up and out, then dropping a little.
            at = STRIKE[0] + round(x * out), STRIKE[1] - round(y * out - .5 * moment)
            dots.setdefault(at, inks[ink])
            if ink == 'brass' and kind == 0:
                # Chips are long enough to fill two pixels, the second one behind.
                dots.setdefault((at[0] - (x > 0) + (x < 0), at[1] + (y > 1.5)), inks[ink])
    left, top = min(x for x, _ in dots), min(y for _, y in dots)
    w, h = max(x for x, _ in dots) - left + 1, max(y for _, y in dots) - top + 1
    pixels = bytearray(w * h)
    for (x, y), ink in dots.items():
        pixels[(y - top) * w + x - left] = ink
    return (w, h, left, top, *FRAME), bytes(pixels)


def animations(colours, own_palette):
    """Three animations, one direction, three moments each."""
    if own_palette:  # not shared with the panel
        for name, slot in SLOTS.items():
            colours[slot] = INKS[name]
    inks = {name: nearest(colours, rgb) for name, rgb in INKS.items()}
    return [[[picture(kind, moment, inks) for moment in range(MOMENTS)]] for kind in range(KINDS)]
