# SPDX-License-Identifier: GPL-3.0-or-later
"""Small street things of the original bank that the vehicle studio does not make: thrown bottles and bombs, refuse
left on the pavement and a burnt-out corner. Run like render.py, into the same folder; a step of its own, so the cars
and trees never render again for them."""
import sys
from math import cos, pi, radians, sin
from pathlib import Path
from random import Random

import bpy

sys.path.insert(0, str(Path(__file__).resolve().parent))
import furniture
import layout
import render as rig
import sundry_layout as names


def glow(name, rgb, strength):
    mat = rig.paint(name, rgb)
    shader = mat.node_tree.nodes.get('Principled BSDF')
    shader.inputs['Emission Color'].default_value = (*rgb, 1)
    shader.inputs['Emission Strength'].default_value = strength
    return mat


def gate(size, foot, scene):
    """A street camera for one frame size; `foot` is where the ground point falls in it."""
    w, h = size
    scene.render.resolution_x, scene.render.resolution_y = 3*w, 3*h
    scene.camera.data.ortho_scale = max(w, h) / layout.SCALE
    rise = layout.GROUND - layout.HEIGHT/2
    scene.camera.data.shift_x = (w/2 - foot[0]) / max(w, h)
    scene.camera.data.shift_y = (foot[1] - h/2 - rise) / max(w, h)


def fire_bomb():
    # A green bottle with a burning rag in its neck, larger than life like the original's.
    glass = glow('Bottle', (.05, .62, .02), .8)
    rig.prop_cylinder((0, 0, -.07), .105, .22, glass, 16)
    rig.prop_cylinder((0, 0, .08), .05, .13, glass, 12)
    rag = rig.paint('Rag', (.62, .55, .44))
    rig.block((.03, 0, -.19), (.1, .1, .05), rag, .01)
    flame, core = glow('Flame', (.55, .1, .001), .7), glow('Core', (.62, .36, .01), .7)
    for x, y, z, r, mat in ((0, 0, .17, .085, core), (.05, .03, .22, .075, flame), (-.05, -.02, .24, .07, flame),
                            (.01, .02, .30, .05, flame)):
        rig.prop_sphere((x, y, z), (r, r, r*1.25), mat, 10, 6)


def bomb(flare):
    # Three sticks under one band. The fuse spits: at those moments its light hides the colour of the whole bundle.
    spark = glow('Spark', (1, .74, .1), .9)
    paper = spark if flare else rig.paint('Red paper', (.2, .012, .008), 0, .8)
    band = glow('Glare', (1, .86, .55), .9) if flare else rig.paint('Tape', (.03, .018, .012), 0, .9)
    for a in range(3):
        x, y = .062*cos(2*pi*a/3), .062*sin(2*pi*a/3)
        rig.prop_cylinder((x, y, 0), .062, .40, paper, 12)
    rig.prop_cylinder((0, 0, .155), .135, .09, band, 16)
    rig.piping([(0, 0, .2), (.03, .02, .26), (.0, .05, .29)], .014, rig.canvas)
    rig.prop_sphere((0, .02, .27), (.03, .03, .03), spark, 10, 6)


def litter(rng, spots):
    paper, rag = rig.paint('Newsprint', (.62, .6, .5), 0, .95), rig.paint('Rag pink', (.42, .22, .22), 0, .95)
    for x, y in spots:
        for n in range(4):
            sheet = rig.block((x + rng.uniform(-.16, .16), y + rng.uniform(-.16, .16), .02 + .02*n),
                              (rng.uniform(.25, .42), rng.uniform(.2, .34), .03), paper, .01)
            sheet.rotation_euler = (rng.uniform(-.2, .2), rng.uniform(-.2, .2), rng.uniform(0, 3))
        for n in range(2):
            rig.prop_sphere((x + rng.uniform(-.2, .25), y + rng.uniform(-.25, .2), .1), (.15, .12, .09), rag, 10, 6)


def turned(obj, z, tilt=0):
    obj.rotation_euler = (tilt, 0, z)
    return obj


def sacks():
    # Paper parcels and cartons thrown together, with a burlap sack in front.
    rng = Random('sundries/sacks')
    card, dark = rig.paint('Carton', (.43, .29, .14), 0, .9), rig.paint('Carton shade', (.27, .175, .08), 0, .9)
    for x, y, z, w, d, h, a, tilt in ((-.35, -.1, .26, .62, .5, .52, .2, 0), (.25, -.3, .35, .5, .55, .7, -.3, 0),
                                      (-.05, -.35, .78, .58, .46, .5, .5, .08), (.02, -.3, 1.18, .4, .36, .32, .1, .2),
                                      (-.72, .16, .19, .42, .4, .38, .7, 0), (.6, .02, .24, .4, .46, .48, .3, 0)):
        turned(rig.block((x, y, z), (w, d, h), card, .02), a, tilt)
        turned(rig.block((x, y, z + h/2), (w*.98, .06, .02), dark, 0), a, tilt)
    sack = rig.paint('Burlap', (.17, .135, .04), 0, .95)
    rig.prop_sphere((.3, .3, .32), (.29, .25, .34), sack)
    rig.prop_sphere((.3, .3, .68), (.11, .1, .1), sack)
    litter(rng, ((.78, .42), (.52, .62)))


def bins():
    # Three dented galvanized cans, one with its lid askew.
    rng = Random('sundries/bins')
    lids = ((-.6, -.14, 0, 0), (.18, -.5, .14, .34), (.26, .46, 0, 0))
    for x, y, lift, tilt in lids:
        rig.prop_cylinder((x, y, .52), .36, 1.04, rig.zinc)
        for i in range(12):
            a = i*pi/6
            rig.prop_cylinder((x + .36*cos(a), y + .36*sin(a), .52), .03, .88, rig.zinc, 8)
        for z in (.08, .99):
            rig.prop_cylinder((x, y, z), .39, .07, rig.cast_iron)
        for obj in (rig.prop_cylinder((x + lift, y, 1.07 + lift/2), .40, .06, rig.zinc),
                    rig.prop_sphere((x + lift, y, 1.09 + lift/2), (.38, .38, .11), rig.zinc)):
            obj.rotation_euler.y = tilt
    spill = rig.paint('Peelings', (.5, .44, .2), 0, .9)
    rig.prop_sphere((.0, -.42, 1.07), (.22, .16, .11), spill, 10, 6)
    litter(rng, ((.82, .3), (.62, .8)))


def boxes():
    # Seven slatted boxes in a heap.
    rng = Random('sundries/boxes')
    wood, gap = rig.paint('Box wood', (.23, .135, .03), 0, .85), rig.paint('Box gap', (.07, .027, .01), 0, .95)
    for x, y, z, a in ((-.4, -.2, .22, .1), (.12, -.38, .22, -.2), (.5, -.02, .22, .3), (-.02, .24, .22, .15),
                       (-.18, -.2, .66, .35), (.26, -.12, .66, -.1), (.02, -.2, 1.08, .5)):
        turned(rig.block((x, y, z), (.46, .46, .42), gap, .01), a)
        for h in (-.15, 0, .15):
            turned(rig.block((x, y, z + h), (.5, .5, .115), wood, .015), a)
    litter(rng, ((.5, .52),))


def burnt_corner():
    # The two street fronts of a gutted one-storey corner: charred boards and fallen timber behind a soot line.
    rng = Random('sundries/corner')
    soot, char = rig.paint('Soot', (.012, .01, .009), 0, 1), rig.paint('Char', (.035, .018, .009), 0, 1)
    planks = [rig.paint(f'Plank {n}', c, 0, .95) for n, c in
              enumerate(((.075, .03, .01), (.045, .02, .009), (.12, .048, .015), (.03, .028, .026)))]
    side, high = names.SIDE, names.STOREY
    for wall in (0, 1):
        def at(u, out, z):
            # u runs along the front from the street corner; the corner itself is nearest the viewer.
            return (u, -out, z) if wall == 0 else (-out, u, z)
        x, y, z = at(side/2, -.12, high/2)
        rig.block((x, y, z), (side, .22, high) if wall == 0 else (.22, side, high), soot, 0)
        for n in range(520):
            u, z = rng.uniform(.25, side - .25), high*rng.random()**1.4
            length, wide = rng.uniform(.14, .8), rng.uniform(.05, .2)
            u = min(max(u, length/2), side - length/2)
            lean = rng.choice((0, pi/2, rng.uniform(-1.2, 1.2), rng.uniform(-1.2, 1.2)))
            z = min(max(z, .1 + abs(sin(lean))*length/2), high - .1 - abs(sin(lean))*length/2)
            x, y, z = at(u, rng.uniform(.0, .1), z)
            obj = rig.block((x, y, z), (length, .1, wide) if wall == 0 else (.1, length, wide),
                            rng.choice((char, char, *planks)), .008)
            if wall == 0:
                obj.rotation_euler.y = lean
            else:
                obj.rotation_euler.x = lean


def main(output):
    output.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.world = bpy.data.worlds.new('Sky')
    rig.scene = scene
    rig.rig(scene)
    rig.motor_paints()

    def shoot(build, frames):
        """`frames`: file name and the pose to give the group."""
        rig.chassis = bpy.data.objects.new('Sundry', None)
        bpy.context.collection.objects.link(rig.chassis)
        build()
        for name, pose in frames:
            pose(rig.chassis)
            path = output / name
            scene.render.filepath = str(path)
            bpy.ops.render.render(write_still=True)
            rig.remove_stamps(path)
        for obj in list(rig.chassis.children) + [rig.chassis]:
            bpy.data.objects.remove(obj, do_unlink=True)

    # Tumbling end over end in the direction of flight, one turn in twelve frames.
    gate(names.THROWN, names.THROWN_AT, scene)

    def tumble(d, f):
        def pose(group):
            # The heavy end starts on top and goes over backwards.
            group.rotation_euler = (0, radians(172 - 30*f), radians(-90 - 45*d))
        return pose
    # Plain colour for things that burn: the film curve of the street camera would bleach them.
    film = scene.view_settings.view_transform, scene.view_settings.look, scene.view_settings.exposure
    scene.view_settings.view_transform, scene.view_settings.look, scene.view_settings.exposure = 'Khronos PBR Neutral', 'None', 0
    turns = [(d, f) for d in range(names.FACINGS) for f in range(names.TUMBLE)]
    shoot(fire_bomb, [(names.thrown('fire', d, f), tumble(d, f)) for d, f in turns])
    for flare in (False, True):
        shoot(lambda flare=flare: bomb(flare),
              [(names.thrown('bomb', d, f), tumble(d, f)) for d, f in turns if names.flares(d, f) == flare])

    scene.view_settings.view_transform = film[0]
    scene.view_settings.look, scene.view_settings.exposure = film[1:]
    gate(furniture.RENDER, names.REFUSE_AT, scene)
    for name, build in (('sacks', sacks), ('bins', bins), ('boxes', boxes)):
        shoot(build, [(names.refuse(name, d), lambda group, d=d: setattr(group.rotation_euler, 'z', radians(-45 - 90*d)))
                      for d in range(4)])
    gate(names.CORNER, names.CORNER_AT, scene)
    shoot(burnt_corner, [(names.CORNER_FILE, lambda group: setattr(group.rotation_euler, 'z', radians(45)))])


if __name__ == '__main__':
    main(Path(sys.argv[sys.argv.index('--') + 1]).resolve())
