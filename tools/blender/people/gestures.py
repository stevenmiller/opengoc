# SPDX-License-Identifier: GPL-3.0-or-later
"""Street gestures for the jointed figure. Angles in degrees, forward along local X."""
from math import cos, pi, radians, sin

from people import layout


def gesture(fig, name, frame, direction):
    t = frame / 11
    pulse = sin(pi*t)
    cycle = 2*pi*frame/12
    run = name in ('pursuit', 'blazing')
    base = layout.RUN[frame % 3] if run else 'stand'
    fig.pose(base, frame // 3, direction)
    fig.head.rotation_euler.z = 0
    right, left = -1, 1

    def arm(side, shoulder, bend, spread=8):
        upper, lower = fig.limbs[side][3:]
        upper.rotation_euler.x = radians(side*spread)
        upper.rotation_euler.y = radians(shoulder)
        lower.rotation_euler.y = radians(bend)

    def lean(forward, turn=0):
        fig.spine.rotation_euler.y = radians(forward)
        fig.spine.rotation_euler.z = radians(turn)

    def leg(side, thigh, knee):
        upper, lower, shoe = fig.limbs[side][:3]
        upper.rotation_euler.y = radians(thigh)
        lower.rotation_euler.y = radians(knee)
        shoe.rotation_euler.y = radians(-thigh-knee)

    if name in ('collapse', 'lower', 'prone', 'squat', 'unpack'):
        # Interpolate at the joints. Keep the same foot anchor as the key drawings.
        keys = {
            'collapse': [('burnfall', k) for k in (0, 1, 2, 3)],
            'lower': [('kneel', k) for k in (0, 1, 2)],
            'prone': [('kneel', 2), ('lie', 0), ('lie', 1), ('lie', 2)],
            'squat': [('sit', k) for k in (3, 2, 0)],
            'unpack': [('sit', k) for k in (3, 2, 0, 1, 2, 3)],
        }[name]
        phase = t*(len(keys)-1)
        i = min(int(phase), len(keys)-2)
        joints = [fig.hip, fig.spine, fig.head, *fig.limbs[left], *fig.limbs[right]]
        fig.act(*keys[i])
        start = [j.rotation_euler.to_quaternion() for j in joints]
        hip = fig.hip.location.copy()
        fig.act(*keys[i+1])
        fig.hip.location = hip.lerp(fig.hip.location, phase-i)
        for j, rotation in zip(joints, start):
            j.rotation_euler = rotation.slerp(j.rotation_euler.to_quaternion(), phase-i).to_euler()
        if name == 'unpack':
            fig.prop.hide_render = frame < 5
            fig.prop.scale.z = 1.7
            arm(right, -12-52*t, -20-16*pulse)
        return
    if name == 'blazing':
        lean(12, 9*sin(cycle))
        fig.head.rotation_euler.y = radians(-29)
        for s in (left, right):
            arm(s, -146+s*27*cos(cycle), -27+10*sin(cycle), 22)
    elif name == 'pursuit':
        fig.prop.hide_render = False
        arm(right, -62+6*cos(2*cycle), -13)
    elif name == 'smoke':
        # Lift to the lips, pause, lower. A light paper tip follows the hand.
        lift = 1-(1-pulse)**2
        arm(left, 10-39*lift, -52-111*lift, 5)
        fig.limbs[left][3].rotation_euler.z = radians(-37*lift)
        for i, puff in enumerate(fig.puffs):
            age = frame - 4 - i
            puff.hide_render = age < 0 or age > 5
            puff.location = (.30+.055*age, .065*sin(age), .76+.071*age)
        fig.head.rotation_euler.y = radians(15*lift-6)
        fig.paper.hide_render = False
        lean(4, -10*lift)
    elif name in ('scan', 'left', 'right'):
        turn = 51*sin(cycle+.25) if name == 'scan' else (1 if name == 'left' else -1)*(9+64*t)
        lean(3, turn*.4)
        fig.head.rotation_euler.z = radians(turn*.65)
        arm(left, 12, -35)
    elif name in ('draw', 'fire', 'finish'):
        fig.prop.hide_render = name == 'draw' and frame < 3
        if name == 'draw':
            lean(8-4*t, -22+32*t)
            arm(right, 34-112*t, -55-29*pulse+43*t, 16-11*t)
        elif name == 'finish':
            lean(13+14*pulse, 12)
            arm(right, -18-13*pulse, -9)
            leg(left, -17, 14)
        else:
            recoil = max(0, sin(2*cycle))
            lean(7-6*recoil, 15)
            arm(right, -72-13*recoil, -12-6*recoil, 2)
            leg(right, -12, 8)
        arm(left, -17, -68)
    elif name in ('reach', 'guard', 'point'):
        lean(7+7*pulse, 14*t)
        arm(right, -24-60*t, -16+12*t, 5)
        if name == 'reach':
            arm(left, -25-35*t, -32)
        elif name == 'guard':
            arm(left, -29, -100+11*pulse)
            arm(right, -36, -92-14*pulse)
    elif name in ('swing', 'throw'):
        high = name == 'throw'
        lean(-9+33*t, -37+77*t)
        arm(right, -193+166*t, -48+43*pulse, 28 if high else 56)
        arm(left, -56+77*t, -21)
        leg(left, -18, 14)
    elif name == 'kick':
        lean(-4-16*pulse, 18*t)
        leg(right, -12-86*pulse, 11+57*sin(2*pi*t)**2)
        arm(left, -28, -49, 33)
        arm(right, 19, -9, 40)
    elif name in ('jab', 'hook'):
        side = right if name == 'jab' else left
        lean(9+11*pulse, -side*(51*pulse-19))
        arm(side, -24-48*pulse, -97+89*pulse, 7 if side == right else 42)
        arm(-side, -23, -98)
        leg(-side, -13, 11)
    elif name == 'drag':
        fig.hip.location.z = .34+.03*sin(cycle)
        fig.hip.rotation_euler.y = radians(-39)
        for s in (left, right):
            leg(s, -40+6*s*sin(cycle), 16)
            arm(s, -189+8*s*cos(cycle), -12, 30)
    else:
        raise ValueError(name)
