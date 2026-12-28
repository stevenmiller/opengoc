# SPDX-License-Identifier: GPL-3.0-or-later
"""Blood for the falls and the bodies, as separate pictures the game lays over and under them. Run like render.py, into
the same folder. The wounds are patches fixed to the falling figure; the figure itself only hides them, so what is left
is the blood that shows. The pool is a flat puddle under the chest of the fallen body, in four sizes."""
import sys
from math import cos, pi, radians, sin
from pathlib import Path
from random import Random

import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from people import clothes, layout, render as people
from vehicles import render as studio

# Fresh blood on the clothes, dried darker where it is thin; the pool is one dark sheet with a lighter lip.
PAINTS = {'wet': (.62, .013, .010), 'dark': (.29, .008, .011), 'pool': (.150, .0032, .0068), 'rim': (.075, .0026, .004)}
# Patches of each wound: part, side (1 front, -1 back), across, height on it, half width, half height.
WOUNDS = {
    'graze': [('body', 1, .03, .30, .050, .050), ('body', -1, .02, .33, .046, .050)],
    'chest': [('body', 1, .00, .33, .098, .075), ('body', 1, .075, .24, .055, .060), ('body', 1, -.080, .41, .050, .045),
              ('body', -1, .01, .34, .098, .072), ('body', -1, -.085, .26, .052, .048), ('body', -1, .090, .42, .048, .045)],
    'head': [('head', 1, .05, .10, .070, .075), ('head', 1, -.02, -.02, .045, .060), ('head', -1, .03, .09, .075, .070),
             ('head', -1, -.05, -.02, .040, .055), ('body', 1, .06, .52, .050, .045), ('body', -1, .05, .53, .050, .040)],
}
SPRAY = [(.27, .10, .13), (.33, .02, .06), (-.27, .07, .12)]  # drops thrown clear of the head
# How far each wound has spread by each picture of the fall: a head bleeds little until he is down.
SPREAD = {'graze': (.95, 1, 1, 1), 'chest': (.75, .87, 1, 1.12), 'head': (.42, .56, .82, 1.02)}
POOL = (.30, .38, .455, .53)  # radius in metres at each size
# Where the pool shows beside the body: to the right and towards the camera, in metres. Seen from head or foot it runs
# out at one side.
RUNS = {0: (.25, .03), 4: (.24, .02), 7: (.07, -.23)}
ROUND = 0,  # directions whose puddle is nearly round: half of it shows beside the body, and a flat side would too
MODELS = 'suit', 'dress'


def paints():
    made = {}
    for name, rgb in PAINTS.items():
        made[name] = studio.paint(f'blood {name}', rgb, roughness=.9)
        shader = made[name].node_tree.nodes['Principled BSDF']
        shader.inputs['Specular IOR Level'].default_value = .05
        shader.inputs['Emission Color'].default_value = (*rgb, 1)
        shader.inputs['Emission Strength'].default_value = .35
    return made


def wound(figure, kind, m):
    """Fix the patches of one wound to a figure; returns them."""
    slim = .82 if figure.woman else 1
    made = []
    for n, (part, face, y, z, w, h) in enumerate(WOUNDS[kind]):
        if part == 'body':
            parent, at, thick = figure.spine, (face*(figure.chest(y, z)*slim + .004), y*slim, z), .030
        else:
            parent, at, thick = figure.head, (.150 if face > 0 else -.172, y, z), .040
        patch = people.oval(parent, m['dark' if n % 3 == 1 else 'wet'], (0, 0, 0), thick, w, h)
        patch.location = at
        made.append(patch)
    return made


def spray(figure, m):
    return [people.oval(figure.head, m['wet'], at, .026, .026, .026) for at in SPRAY]


def pool(figure, size, direction, m):
    """An uneven puddle on the ground below the chest, a little towards the camera where the body leaves it in view."""
    bpy.context.view_layer.update()
    chest = figure.spine.matrix_world @ Vector((0, 0, .34))
    along = figure.spine.matrix_world @ Vector((0, 0, .6)) - chest
    along.z = 0
    along.normalize()
    across = Vector((-along.y, along.x, 0))
    right, near = RUNS.get(direction, (.07, -.17))
    centre = Vector((chest.x + right, chest.y + near, 0))
    dice = Random(f'pool {direction}')
    uneven = .3 if direction in ROUND else 1
    lobes = [(uneven*dice.uniform(.03, .09), k, dice.uniform(0, 2*pi)) for k in (2, 3, 5)]
    root = people.joint(None, 'pool', (0, 0, 0))
    for name, reach, z in (('rim', 1, .004), ('pool', .90, .008)):
        points = []
        for i in range(40):
            a = i*2*pi/40
            r = POOL[size] * reach * (1 + sum(s*sin(k*a + p) for s, k, p in lobes))
            points.append(tuple(centre + along*(1.12*r*cos(a)) + across*(.92*r*sin(a)) + Vector((0, 0, z))))
        people.mesh(root, m[name], points, [tuple(range(40))])
    return root


def remove(root):
    for obj in [*root.children_recursive, root]:
        bpy.data.objects.remove(obj, do_unlink=True)


def main(output):
    output.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.world = bpy.data.worlds.new('Sky')
    studio.rig(scene)
    m = paints()

    def shoot(name):
        scene.render.filepath = str(output / name)
        bpy.ops.render.render(write_still=True)
        studio.remove_stamps(Path(scene.render.filepath))

    only = [a for a in sys.argv[sys.argv.index('--')+2:] if not a.startswith('--')]  # suit, dress or pool
    for model in MODELS:
        if only and model not in only:
            continue
        look = clothes.outfit(model, 0)
        cloth = people.wardrobe(look)
        for kind in WOUNDS:
            figure = people.Figure(model, look, cloth, f'{model} {kind}')
            for part in figure.root.children_recursive:
                part.is_holdout = True
            patches = wound(figure, kind, m)
            drops = spray(figure, m) if kind == 'head' else []
            for f in range(layout.FRAMES):
                for patch in patches:
                    patch.scale = (1, SPREAD[kind][f], SPREAD[kind][f])
                for drop in drops:  # in the air only while he tips over
                    drop.hide_render = f not in (1, 2)
                for d in range(layout.DIRECTIONS):
                    figure.pose('fall', f, d)
                    figure.root.rotation_euler.z = layout.yaw(d)
                    shoot(layout.filename(model, kind, d, f))
            remove(figure.root)
    if only and 'pool' not in only:
        return
    look = clothes.outfit('suit', 0)
    figure = people.Figure('suit', look, people.wardrobe(look), 'body')
    for part in figure.root.children_recursive:
        part.hide_render = True
    for d in range(layout.DIRECTIONS):
        figure.pose('fall', layout.FRAMES - 1, d)
        figure.prop.hide_render = True
        figure.root.rotation_euler.z = layout.yaw(d)
        for size in range(len(POOL)):
            puddle = pool(figure, size, d, m)
            shoot(f'pool-{d}-{size}.png')
            remove(puddle)


if __name__ == '__main__':
    main(Path(sys.argv[sys.argv.index('--') + 1]).resolve())
