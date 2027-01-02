# SPDX-License-Identifier: GPL-3.0-or-later
"""Picture order within each pose matches procedural-v1 layer zero, one round of four slots after another."""
from math import acos, asin, atan2, cos, radians, sin, sqrt

MODELS = ('suit', 'officer', 'coat', 'dress')
# Each pose block holds VARIANTS rounds of the four slots, plain round first, so slot
# k * 4 + n is variant k of MODELS[n]. The game picks a round per person, never a new slot.
VARIANTS = 12
OUTFITS = tuple(m if k == 0 else f'{m}{k}' for k in range(VARIANTS) for m in MODELS)
POSES = ('walk', 'stand', 'shoot', 'fall')
DIRECTIONS, FRAMES = 8, 4
# The legacy block holds phases 0, 3, 6, 9. Two optional blocks
# interleave the other eight without moving any existing sprite.
WALK = ('walk', 'walk1', 'walk2')
# The same for running: the legacy 'run' block holds phases 0, 3, 6, 9 of one
# twelve-frame stride, the two optional blocks the other eight.
RUN = ('run', 'run1', 'run2')


# Five more blocks after the chalk outline, four pictures each, for the actions that are neither walking, standing,
# shooting nor falling: a burning person running and falling (flames drawn over the body by convert.py), going
# down on one knee, lying on the ground and getting up, and squatting on the heels (crouching, or taking a long gun
# out of its case) and rising again.
ACTS = ('burn', 'burnfall', 'kneel', 'lie', 'sit')


# Three consecutive four-picture blocks per gesture. The old five key poses
# stay in place so packs made before the additional gestures remain readable.
GESTURES = ('smoke', 'scan', 'draw', 'reach', 'guard', 'swing', 'throw', 'kick',
            'finish', 'jab', 'hook', 'point', 'right', 'left', 'drag', 'pursuit',
            'unpack', 'fire', 'blazing', 'collapse', 'lower', 'prone', 'squat')
EXTRA = tuple(name + str(i) for name in GESTURES for i in range(3))


# Four more after all of those (blood.py): the wounds of three kinds of fall, laid over its four pictures, and the pool
# under the dead in four sizes. They follow the figure, not the clothes, so one man's and one woman's set does for all.
BLOOD = ('graze', 'chest', 'head', 'pool')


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


def walk_phase(pose, frame, direction, scale):
    # One stride, not three, over the twelve animation frames. Travel
    # linearly through the planted half, lifting the returning knee.
    phase = frame*len(WALK) + WALK.index(pose)
    half = FRAMES*len(WALK)//2
    stride = 1-2*min(phase, 2*half-phase)/half
    lift = -sin(radians(180*phase/half))
    # Half the stance distance lies ahead of the hip, half behind it.
    swing = asin(.5*len(WALK)*sin(walk_swing(direction, scale))*stride)
    return stride, lift, swing


# Running (one stride of two steps over twelve frames, like the walk). A running
# person moves twice the walking distance per frame, more than a leg can cover
# while planted, so the foot is down for three frames of each six-frame step and
# sweeps back as far as the legs reach; the body is airborne for the other three.
RUN_STEP = 6
RUN_PLANT = (.32, -.40)  # ankle ahead of / behind the hip at touch-down and toe-off, metres
RUN_ANKLE = (.09, .09, .09, .15)  # ankle height over the planted frames, heel lifting at toe-off
RUN_HIP = (.84, .83, .83, .86, .91, .89)  # pelvis height over a step: low in stance, high in flight
# Swing frames 4..11 of one leg: thigh (negative = forward) and knee bend, degrees.
RUN_SWING = ((35, 55), (18, 95), (-8, 120), (-35, 110), (-52, 80), (-55, 45), (-42, 22), (-33, 14))


def leg_reach(x, z):
    """Thigh and knee angles that put the ankle at (x forward, z down from the hip)."""
    r = sqrt(x * x + z * z)
    knee = 2 * acos(min(1, r / (2 * LEG)))
    return atan2(-x, z) - knee / 2, knee


def run_leg(phase):
    """Thigh, knee and foot angles of one leg at stride phase 0..11 (0 = touch-down)."""
    phase %= 2 * RUN_STEP
    if phase <= 3:
        a, b = RUN_PLANT
        x = a + (b - a) * phase / 3
        z = RUN_HIP[phase] - RUN_ANKLE[phase]
        thigh, knee = leg_reach(x, z)
        # flat on the ground, the toes pointing down as the heel lifts
        return thigh, knee, -(thigh + knee) + radians(30 if phase == 3 else 0)
    thigh, knee = (radians(v) for v in RUN_SWING[phase - 4])
    return thigh, knee, -.75 * (thigh + knee) + radians(20)


def run_phase(pose, frame):
    """The pose of picture `frame` (0..3) of block `pose`: hip height and each side's leg (side 1 lands on phase 0)."""
    phase = frame * len(RUN) + RUN.index(pose)
    legs = {1: run_leg(phase), -1: run_leg(phase + RUN_STEP)}
    return RUN_HIP[phase % RUN_STEP], legs


def ankle(thigh, knee):
    """Ankle position (forward, down) relative to the hip for the given angles."""
    return (-LEG * (sin(thigh) + sin(thigh + knee)), LEG * (cos(thigh) + cos(thigh + knee)))


def filename(model, pose, direction, frame):
    return f'{model}-{pose}-{direction}-{frame}.png'
