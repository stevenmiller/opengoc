# SPDX-License-Identifier: GPL-3.0-or-later
"""Picture order within each pose matches procedural-v1 layer zero, one round of four slots after another."""
from math import asin, radians, sqrt

MODELS = ('suit', 'officer', 'coat', 'dress')
# Each pose block holds VARIANTS rounds of the four slots, plain round first, so slot
# k * 4 + n is variant k of MODELS[n]. The game picks a round per look, never a new slot.
VARIANTS = 4
OUTFITS = tuple(m if k == 0 else f'{m}{k}' for k in range(VARIANTS) for m in MODELS)
POSES = ('walk', 'stand', 'shoot', 'fall')
DIRECTIONS, FRAMES = 8, 4


def yaw(direction):
    # goals::facing8 and street_draw::anchor: 0 comes down the screen,
    # 2 goes left, 4 goes up. The figure faces +X before turning.
    return radians(-90 - direction * 360 / DIRECTIONS)


LEG = 0.41  # thigh and shin length in metres


def walk_swing(direction, scale):
    # In the sampled street walks the anchor advances two map units per
    # pose frame along each active axis. A planted shoe goes from ahead
    # to behind in two frames. Undo the projection to get the step length.
    step = 2 * sqrt(2) if direction % 2 else 4
    return asin(step / (2 * LEG * scale))


def filename(model, pose, direction, frame):
    return f'{model}-{pose}-{direction}-{frame}.png'
