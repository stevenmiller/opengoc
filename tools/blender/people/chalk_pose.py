# SPDX-License-Identifier: GPL-3.0-or-later
"""The figure the chalk line is drawn round, flat on the street with its limbs apart. Run like render.py, into the
same folder. A step of its own, so the eight pictures never make the thousands of people render again."""
import sys
from math import radians
from pathlib import Path

import bpy

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from people import layout, render as people
from vehicles import render as studio

# A chalk figure is drawn a little larger than the body, or its head and hands close up at street size.
SCALE = 1.15
LEGS = 12  # each leg out from the middle, degrees
# One arm thrown out, one bent beside the body: shoulder and elbow, degrees out from the side.
BACK = {-1: (94, 40), 1: (56, -26)}
FRONT = people.SPRAWL  # as the body before it lies


def lay(figure, front):
    figure.root.scale = (SCALE,) * 3
    figure.hip.location.z = .16
    figure.hip.rotation_euler.y = radians(90 if front else -90)
    figure.head.location.z += .07  # a neck
    figure.prop.hide_render = True
    for s, (leg, knee, foot, arm, elbow) in figure.limbs.items():
        leg.rotation_euler.x = radians(s * LEGS)
        # The toes lie along the ground instead of pointing up.
        foot.rotation_euler.y = radians(70)
        shoulder, bend = (FRONT if front else BACK)[s]
        arm.rotation_euler.x, elbow.rotation_euler.x = radians(s * shoulder), radians(s * bend)


def main(output):
    output.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.world = bpy.data.worlds.new('Sky')
    studio.rig(scene)
    # Anybody: a bare head and a short jacket hide no limb.
    look = people.outfit('suit', 0) | {'style': 'bare', 'hem': -.06}
    paints = people.wardrobe(look)
    for d in range(layout.DIRECTIONS):
        # Falling back leaves the head away from where the person faced, falling forward towards it.
        figure = people.Figure('suit', look, paints, f'chalk{d}')
        lay(figure, front=d % 2 == 1)
        figure.root.rotation_euler.z = layout.yaw(d)
        scene.render.filepath = str(output / f'chalk-{d}.png')
        bpy.ops.render.render(write_still=True)
        studio.remove_stamps(Path(scene.render.filepath))
        for obj in list(figure.root.children_recursive) + [figure.root]:
            bpy.data.objects.remove(obj, do_unlink=True)


if __name__ == '__main__':
    main(Path(sys.argv[sys.argv.index('--') + 1]).resolve())
