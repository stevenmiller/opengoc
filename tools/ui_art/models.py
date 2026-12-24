# SPDX-License-Identifier: GPL-3.0-or-later
"""Blender side of the interface studio. Called by enamel.py, never by the pack loader."""
import math
from pathlib import Path
import sys

import bpy
from mathutils import Vector
import numpy as np

# Reuse the coachwork materials, camera and key/fill rig.
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'blender'))
from vehicles import render as car


def setup():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.world = bpy.data.worlds.new('Studio')
    car.rig(scene)
    # The car rig leaves the vertical face of a die in shadow. Put a broad
    # card in front to catch the polished edges and open up the mid-tones.
    scene.view_settings.exposure = .25
    bpy.ops.object.light_add(type='AREA', location=(-1, -4, 2))
    fill = bpy.context.object
    fill.data.energy, fill.data.size = 195, 5
    fill.rotation_euler = (-fill.location).to_track_quat('-Z', 'Y').to_euler()
    scene.cycles.samples = 24
    scene.render.resolution_x = scene.render.resolution_y = 240
    scene.render.dither_intensity = 0
    scene.camera.location = (0, -12, .8)
    scene.camera.rotation_euler = Vector((0, 12, -.8)).to_track_quat('-Z', 'Y').to_euler()
    scene.camera.data.ortho_scale = 3.06
    bpy.ops.object.light_add(type='AREA', location=(1, 2, 1.5))
    lamp = bpy.context.object
    lamp.data.energy, lamp.data.size = 130, 2.1
    lamp.rotation_euler = (-lamp.location).to_track_quat('-Z', 'Y').to_euler()
    car.chassis = bpy.data.objects.new('Socket', None)
    bpy.context.collection.objects.link(car.chassis)
    return scene


def light(name, colour, power):
    mat = car.paint(name, colour, 0, .32)
    shader = mat.node_tree.nodes.get('Principled BSDF')
    shader.inputs['Emission Color'].default_value = (*colour, 1)
    shader.inputs['Emission Strength'].default_value = power
    # Treat the tiny highlights as visible surfaces, not sampled lights. Otherwise
    # Cycles' ordering of overlapping emitters can change a handful of pixels.
    mat.cycles.emission_sampling = 'NONE'
    return mat


def ball(pos, scale, mat):
    bpy.ops.mesh.primitive_uv_sphere_add(segments=40, ring_count=24, location=pos)
    obj = car.finish(bpy.context.object, mat)
    obj.scale = scale
    for face in obj.data.polygons:
        face.use_smooth = True
    return obj


def rod(start, end, radius, mat):
    a, b = Vector(start), Vector(end)
    obj = ball((a+b)/2, (radius, radius, (b-a).length*.56), mat)
    obj.rotation_euler = (b-a).to_track_quat('Z', 'Y').to_euler()


def tube(points, radius, mat):
    curve = bpy.data.curves.new('Stroke', 'CURVE')
    curve.dimensions = '3D'
    curve.bevel_depth, curve.bevel_resolution = radius, 5
    curve.use_fill_caps = True
    line = curve.splines.new('BEZIER')
    line.bezier_points.add(len(points)-1)
    for p, xyz in zip(line.bezier_points, points):
        p.co = xyz
        p.handle_left_type = p.handle_right_type = 'AUTO'
    obj = bpy.data.objects.new('Stroke', curve)
    bpy.context.collection.objects.link(obj)
    car.finish(obj, mat)


def ring(x, y, z, radius, width, mat):
    bpy.ops.mesh.primitive_torus_add(major_radius=radius, minor_radius=width, major_segments=64,
                                    minor_segments=12, location=(x, y, z), rotation=(math.pi/2, 0, 0))
    car.finish(bpy.context.object, mat)


def shoot(name):
    scene.render.filepath = str(folder / (name + '.png'))
    bpy.ops.render.render(write_still=True)
    for obj in list(car.chassis.children):
        bpy.data.objects.remove(obj, do_unlink=True)
    car.chassis.rotation_euler = (0, 0, 0)


def hand():
    nail = car.paint('Nail', (.81, .443, .262), 0, .43)
    skin = car.paint('Skin', (.66, .293, .145), 0, .46)
    car.block((0, .08, -1.19), (1.38, 1, .48), blue, .12)
    car.block((0, .08, -.91), (1.31, .99, .28), ivory, .08)
    car.disc((.4, -.435, -.92), .085, .05, gold)
    ball((0, .02, -.08), (.94, .56, .96), skin)
    for i, (x, z) in enumerate([(-.76,.54), (-.265,.68), (.26,.64), (.75,.5)]):
        finger = car.block((x, -.27, z), (.54,.81,1.05), skin, .237)
        finger.rotation_euler[1] = .065*i-.1
        ball((x,-.615,z-.28), (.216,.101,.213), skin)
        ball((x,-.709,z-.296), (.13,.024,.125), nail)
    ball((.69,-.34,-.19), (.47,.44,.64), skin).rotation_euler[1] = .55
    ball((.285,-.75,.07), (.63,.277,.282), skin).rotation_euler[1] = .25
    ball((-.081,-.975,.17), (.145,.051,.155), nail).rotation_euler[1] = .3
    car.chassis.rotation_euler = (.05, -.19, .23)
    shoot('fist')


def coin():
    car.disc((0,0,0), 1.31, .32, brass)
    car.disc((0,-.17,0), 1.13, .044, black)
    ring(0,-.195,0,1.215,.082,gold)
    ring(0,-.21,0,1.06,.022,brass)
    for i in range(42):
        a = math.tau*i/42
        ball((1.205*math.cos(a),-.263,1.205*math.sin(a)), (.035,.03,.035), gold)
    tube([(.52,-.35,.49),(.32,-.35,.67),(-.25,-.35,.67),(-.54,-.35,.39),(-.45,-.35,.17),
          (.43,-.35,-.14),(.54,-.35,-.42),(.28,-.35,-.68),(-.29,-.35,-.66),(-.55,-.35,-.47)], .145, gold)
    car.block((0,-.46,0), (.16,.15,1.98), gold, .055)
    car.chassis.rotation_euler = (.035,.04,-.16)
    shoot('dollar')


def tongue(x, y, z, height, width, offset, mat):
    points, faces, n = [], [], 24
    for j in range(23):
        f = j/22
        radius = width*(.008+math.sin(math.pi*f**.61)**.66*(1-f)**.62)
        centre = x+offset*f**1.5-.19*math.sin(6*f)*f
        for k in range(n):
            a = math.tau*k/n
            points.append((centre+radius*math.cos(a), y+radius*.52*math.sin(a), z+f*height))
            if j:
                i, following = j*n+k, j*n+(k+1)%n
                faces.append((i-n, following-n, following, i))
    mesh = bpy.data.meshes.new('Flicker')
    mesh.from_pydata(points, [], faces)
    mesh.update()
    obj = bpy.data.objects.new('Flicker', mesh)
    bpy.context.collection.objects.link(obj)
    car.finish(obj, mat)
    for face in mesh.polygons:
        face.use_smooth = True


def effects():
    orange = light('Amber', (1,.055,.001), .55)
    yellow = light('Lemon', (1,.48,.004), 1.8)
    white = light('Hot', (1,.91,.43), 3)
    tongue(0,0,-1.3,2.73,1.04,.07,orange)
    tongue(-.57,-.04,-1.14,1.96,.62,-.48,orange)
    tongue(.55,-.07,-1.13,1.63,.64,.43,orange)
    tongue(.02,-.38,-1.27,1.85,.8,.26,yellow)
    tongue(-.34,-.41,-1.22,1.24,.36,-.3,yellow)
    tongue(0,-.67,-1.22,1.05,.42,-.02,white)
    shoot('fire')
    ball((-.18,0,-.31), (.98,.98,.98), black)
    car.block((.25,0,.62), (.57,.48,.29), brass, .07).rotation_euler[1] = .46
    tube([(.31,0,.68),(.34,0,.99),(.71,0,1.15),(.92,0,.93)], .075, red)
    for i in range(8):
        a = math.tau*i/8+.16
        rod((.92,0,.93),(.92+.4*math.cos(a),-.03,.93+.4*math.sin(a)),.05,yellow)
    ball((.92,-.04,.93), (.135,.135,.135), white)
    shoot('bomb')


def desk():
    lens = car.paint('Lens', (.65,.55,.32), .32, .16)
    for name in ('zoom', 'zoom_in'):
        car.disc((-.31,0,.32), .87, .22, brass)
        car.disc((-.31,-.125,.32), .77, .12, lens)
        ring(-.31,-.165,.32,.84,.094,gold)
        car.block((-.31,-.269,.32), (1.08,.14,.21), black, .05)
        if name == 'zoom_in':
            car.block((-.31,-.269,.32), (.21,.14,1.08), black, .05)
        rod((.22,0,-.22),(1.29,0,-1.28),.165,gold)
        rod((.51,0,-.51),(1.4,0,-1.4),.24,red)
        shoot(name)
    car.block((0,0,-1.08), (1.46,.66,.21), black, .064)
    car.block((0,0,-.95), (1.16,.55,.12), gold, .036)
    rod((0,0,-.96), (0,0,1.04), .104, brass)
    ball((0,0,1.12), (.13,.13,.2), gold)
    tube([(-1,0,.67),(-.72,0,.83),(0,0,.78),(.72,0,.83),(1,0,.67)], .076, gold)
    for x in (-.93, .93):
        for i in (-1, 1):
            car.piping([(x,0,.71),(x+.411*i,0,-.24)], .024, brass)
        ball((x,0,-.25), (.51,.45,.165), gold)
        ball((x,0,-.205), (.468,.433,.121), brass)
    shoot('scales')


def revolver():
    """Profile for the order buttons. Exaggerate the drum flutes and swept walnut grip."""
    steel = car.paint('Nickel', (.49,.56,.63), .48, .29)
    walnut = car.paint('Walnut', (.35,.105,.036), .08, .37)
    car.disc((-.83,0,.53), .21, 1.2, black, 'x')
    car.block((-.9,0,.73), (1.12,.26,.11), steel)
    car.block((-1.23,0,.83), (.21,.14,.16), black)
    car.block((-.8,0,.28), (1,.26,.17), blue, .05)
    car.block((.18,0,.35), (1.34,.38,.97), black, .16)
    car.disc((.03,0,.38), .42, .85, steel, 'x')
    for a in (-.72, 0, .72):
        ball((-.08,-.41*math.cos(a),.38+.41*math.sin(a)), (.27,.055,.076), black)
    tube([(.44,0,.49),(.79,0,.89),(1,0,.97)], .10, black)
    ring(.11,0,-.29,.34,.08, black)
    rod((.2,0,-.04),(.09,0,-.38), .08, brass)
    tube([(.68,0,.23),(.81,0,-.24),(1.17,0,-.99)], .34, black)
    tube([(.68,-.2,.18),(.85,-.2,-.33),(1.19,-.2,-.99)], .25, walnut)
    car.disc((.91,-.45,-.5), .07, .035, gold)
    car.chassis.rotation_euler = (.07,.09,.08)
    shoot('pistol')


def fittings():
    """Lathed stock-room miniatures, a watch and a satin enamel blank for live labels."""
    jade = car.paint('Glaze', (.035,.16,.14), .34, .21)
    silver = car.paint('Case', (.44,.49,.55), .6, .24)
    enamel = car.paint('Satin', (.68,.59,.43), .16, .48)
    for z, radius, height, mat in [(-.31,.74,1.98,jade), (.92,.28,.78,jade), (1.27,.33,.19,brass),
                                    (-.4,.75,.89,ivory), (-.86,.755,.065,gold), (.06,.755,.065,gold)]:
        car.disc((0,0,z), radius, height, mat, 'z')
    ball((0,0,.57), (.74,.74,.41), jade)
    car.disc((0,-.76,-.39), .25, .14, brass)
    car.chassis.rotation_euler = (.12, .07, -.16)
    shoot('bottle')
    for y,z in ((.14,-.53), (0,.13), (-.15,.78)):
        car.block((0,y,z), (2.1,1,.53), silver, .13)
        car.block((0,y,z), (.58,1.025,.57), gold, .08)
    car.chassis.rotation_euler = (.28, -.06, -.28)
    shoot('ingots')
    ball((0,0,-.17), (.85,.85,1.03), blue)
    for z,r,h in [(-1.18,.56,.17),(-1.3,.65,.09),(.79,.42,.46),(1.1,.52,.19)]:
        car.disc((0,0,z), r, h, brass, 'z')
    for x in (-.69,.69):
        ring(x,0,.27,.42,.083,gold)
    car.disc((0,0,.12), .825, .067, gold, 'z')
    shoot('vase')
    ring(0,0,1.12,.26,.08,brass)
    car.disc((0,0,-.16), 1.16, .38, gold)
    car.disc((0,-.2,-.16), 1.03, .09, ivory)
    for j in range(12):
        a = j*math.pi/6
        ball((.88*math.sin(a),-.27,.88*math.cos(a)-.16), (.056,.04,.056), blue)
    car.piping([(-.51,-.33,.22),(0,-.33,-.16),(.3,-.33,.64)], .06, black)
    ball((0,-.34,-.16), (.11,.1,.11), red)
    shoot('watch')
    car.block((0,0,0), (2.8,.38,1.08), enamel, .14)
    shoot('blank')


def dies(stamps):
    """Cast the other motifs as separate enamel reliefs. A rolled section at every colour boundary."""
    scene.cycles.samples = 10
    scene.render.resolution_x = scene.render.resolution_y = 144
    for name, stamp in stamps.items():
        # Work in units of the high-resolution punch. Three successive insets round the rim.
        h, w = stamp.shape
        inside = stamp != 0
        z = inside.astype(float) * 2.5
        for level in (1.8, 1.1, .6, .35):
            for axis in (0, 1):
                for step in (-1, 1):
                    inside &= np.roll(inside, step, axis) & (stamp == np.roll(stamp, step, axis))
            z += level * inside
        y, x = np.mgrid[:h, :w]
        vertices = np.stack((x-w/2, -z, h/2-y), axis=-1).reshape(-1,3)*2.95/w
        indices = np.flatnonzero(stamp)
        quads = np.stack((indices, indices+w, indices+w+1, indices+1), axis=-1)
        mesh = bpy.data.meshes.new('Die')
        mesh.from_pydata(vertices.tolist(), [], quads.tolist())
        mesh.update()
        obj = bpy.data.objects.new('Die', mesh)
        bpy.context.collection.objects.link(obj)
        car.finish(obj, blue)
        for mat in (gold, ivory, red):
            mesh.materials.append(mat)
        mesh.polygons.foreach_set('material_index', (stamp.ravel()[indices]-1).astype(np.int32))
        mesh.polygons.foreach_set('use_smooth', np.ones(len(indices), dtype=bool))
        shoot(name)
        bpy.data.meshes.remove(mesh)


if __name__ == '__main__':
    folder = Path(sys.argv[-1])
    scene = setup()
    gold = car.paint('Coin', (.95,.57,.15), .55, .29)
    brass = car.paint('Scale', (.69,.31,.05), .7, .25)
    black = car.paint('Iron', (.022,.031,.047), .37, .24)
    ivory = car.paint('Porcelain', (.92,.86,.66))
    blue = car.paint('Gunmetal enamel', (.092,.094,.11), .2, .33)
    red = car.paint('Handle', (.67,.029,.01), .14, .29)
    hand()
    coin()
    effects()
    desk()
    revolver()
    fittings()
    with np.load(folder / 'stamps.npz') as stamps:
        dies(stamps)
