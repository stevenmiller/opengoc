# SPDX-License-Identifier: GPL-3.0-or-later
"""Complete the office series: score plaques, menus, desk and money clip."""
import sys
from math import cos, sin, tau
from pathlib import Path

import bpy

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from office import props as t
from office.props import B, C, G, M, P, T, area, kit, ring
from office.render import envelope, play, rig, watch, writing


def reel(p, x, y, angle):
    spool = G(p, x, y, 0, angle)
    alloy = M('aaaba9', .23, .7)
    C(spool, 0, 0, 0, 93, 4, alloy, 1)
    C(spool, 0, 0, 4, 85, 19, t.black, 1)
    C(spool, 0, 0, 23, 93, 4, alloy, 1)
    for r in (15, 82, 88):
        ring(spool, 0, 0, 27, r, 1.6, alloy)
    for i in range(6):
        a = tau*i/6
        x, y = 54*cos(a), 54*sin(a)
        C(spool, x, y, 27, 19, .5, t.black)
        ring(spool, x, y, 27, 19, 1.2, alloy)
    C(spool, 0, 0, 27, 10, 5, t.bronze, 1)
    C(spool, 0, 0, 32, 6, 1, t.black)


def plaques(p):
    # The score rows use screen positions. Keep the engraving field almost black.
    for row in range(4):
        for col in range(2):
            x, y = 165+304*col, 68+96*row
            B(p, x, y, 6, 298, 86, 12, t.bronze, 3)
            B(p, x, y, 12, 294, 82, 3, t.gold, 1)
            B(p, x, y, 14, 290, 78, 3, '231917', 1)
            for dy in (-31, 31):
                C(p, x+135, y+dy, 16, 3, 1.8, t.gold, .7)
    B(p, 320, 11, 5, 210, 22, 5, '251b1a', 1)
    watch(p, 354, 472, -.15)


def other_page(name):
    s, p = rig(name)
    if name == 'hall2':
        kit.camera((0, 0, 12), (0, 0, 0), 50)
        s.camera.data.type = 'ORTHO'
        s.camera.data.ortho_scale = 6.4
        plaques(p)
    elif name == 'network':
        t.telephone(p, 87, 245, -.27)
        t.telephone(p, 553, 245, .27)
        for y in (118, 345):
            P(p, [(84, y+18, 3), (137, y, 3), (501, y, 3), (554, y+18, 3)], 3, t.black)
            for x in (84, 554):
                C(p, x, y+18, 3, 8, 5, t.gold, .8)
        writing(p, 506, 443, -.28)
        watch(p, 112, 404, .16)
    elif name == 'short':
        t.lamp(p, 57, 32)
        t.ledger(p, 604, 195, .12)
        envelope(p, 80, 380, .22)
        watch(p, 107, 278, -.52)
        play(p, 510, 392, -.48)
    elif name == 'lessons':
        writing(p, 38, 159, .28)
        t.lamp(p, 586, 20)
        for j in range(6):
            x = 137+70*j
            B(p, x, 295, 2, 57, 62, 4, '354f42', 1)
            B(p, x-12, 298, 6, 18, 38, 8, 'a88b62', 1)
            B(p, x+13, 288, 9, 18, 22, 14, t.cream, 1)
        P(p, [(106, 351, 4), (239, 351, 4), (239, 245, 4), (434, 245, 4)], 2, t.gold)
        P(p, [(419, 235, 4), (434, 245, 4), (419, 255, 4)], 2, t.gold)
        play(p, 52, 404, -.2)
        t.drink(p, 546, 372)
    elif name == 'credits':
        for y in (90, 380):
            B(p, 320, y, 1, 700, 58, 2, '100f12')
            for x in range(0, 640, 14):
                for dy in (-22, 22):
                    B(p, x, y+dy, 2, 7, 6, 1, '9a7a49')
        reel(p, 75, 99, .32)
        reel(p, 566, 367, .14)
        envelope(G(p, z=4), 80, 388, -.23)
    else:
        raise ValueError(name)
    return s


def hide():
    """A fine pebble grain below the broader, lightly worn patches of dye."""
    mat = M('345444', .62)
    tree = mat.node_tree
    shader = tree.nodes['Principled BSDF']
    coords = tree.nodes.new('ShaderNodeTexCoord').outputs['Object']
    wear = tree.nodes.new('ShaderNodeTexNoise')
    wear.inputs['Scale'].default_value = 1.9
    wear.inputs['Detail'].default_value = 6
    tree.links.new(coords, wear.inputs['Vector'])
    dyes = tree.nodes.new('ShaderNodeValToRGB')
    dark, light = dyes.color_ramp.elements
    dark.position, dark.color = .25, (.028, .076, .052, 1)
    light.position, light.color = .75, (.043, .102, .069, 1)
    tree.links.new(wear.outputs['Fac'], dyes.inputs['Fac'])
    tree.links.new(dyes.outputs['Color'], shader.inputs['Base Color'])
    grain = tree.nodes.new('ShaderNodeTexVoronoi')
    grain.feature = 'DISTANCE_TO_EDGE'
    grain.inputs['Scale'].default_value = 34
    tree.links.new(coords, grain.inputs['Vector'])
    bump = tree.nodes.new('ShaderNodeBump')
    bump.inputs['Distance'].default_value = .009
    bump.inputs['Strength'].default_value = .5
    tree.links.new(grain.outputs['Distance'], bump.inputs['Height'])
    tree.links.new(bump.outputs['Normal'], shader.inputs['Normal'])
    return mat


def desk_rig(w, h):
    """Straight down, one unit per logical pixel. No hard blind shadows."""
    s = kit.rig()
    s.render.resolution_x, s.render.resolution_y = w, h
    s.world.color = (.31, .32, .35)
    s.view_settings.exposure = -.45
    kit.camera((0, 0, 16), (0, 0, 0), 50)
    s.camera.data.type = 'ORTHO'
    s.camera.data.ortho_scale = w / 100
    area((-3, 3, 10), (0, 0, 0), 1310, (1, .91, .78), 12)
    area((5, -1, 11), (0, 0, 0), 920, (.82, .91, 1), 10)

    return s


def desk():
    w, h = 1792, 768
    s = desk_rig(w, h)
    # Turn the stiles so the grain runs along all four edges.
    timber = t.wood()
    B(None, 0, 0, -10, w+8, h+8, 8, '21130a')
    for sign in (-1, 1):
        B(None, 0, sign*(h/2-9), -2, w+8, 22, 8, timber, 1.8)
        B(None, sign*(w/2-9), 0, -2, h-40, 22, 8, timber, 1.8, tau/4)
    B(None, 0, 0, -3, w-41, h-41, 6, hide(), 2)
    # A worn line of leaf inside a narrow impressed rule.
    for inset, radius, colour in ((29, .85, '1a281e'), (32, .63, 'b69a5d')):
        x, y = w/2-inset, h/2-inset
        P(None, [(-x, -y, 0), (x, -y, 0), (x, y, 0), (-x, y, 0)],
          radius, M(colour, .52, .36), True)

    # Keep just the binding's contact shadow; the game places its own book here.
    cover = B(None, 0, 0, 8, 799, 599, 15, '281313', 3)
    cover.visible_camera = False
    return s


def laid_paper(cover):
    """Long fibres in the exposed paper above the clip."""
    mat = cover.copy()
    tree = mat.node_tree
    # Vary across the sheet much faster than along it. Use the camera's
    # vertical axis (+Y) so the grain stays upright over the rounded fold.
    position = tree.nodes.new('ShaderNodeNewGeometry').outputs['Position']
    scale = tree.nodes.new('ShaderNodeVectorMath')
    scale.operation = 'MULTIPLY'
    scale.inputs[1].default_value = (46, 3, 0)
    tree.links.new(position, scale.inputs[0])
    noise = tree.nodes.new('ShaderNodeTexNoise')
    noise.inputs['Scale'].default_value = 1
    noise.inputs['Detail'].default_value = 2
    tree.links.new(scale.outputs[0], noise.inputs['Vector'])
    grain = tree.nodes.new('ShaderNodeValToRGB')
    dark, pale = grain.color_ramp.elements
    dark.position, dark.color = .30, (.12, .20, .15, 1)
    pale.position, pale.color = .67, (.56, .68, .49, 1)
    tree.links.new(noise.outputs['Fac'], grain.inputs['Fac'])
    shader = tree.nodes.get('Principled BSDF')
    tree.links.new(grain.outputs['Color'], shader.inputs['Base Color'])
    return mat


def banknote(stack, radius):
    """An engraved frame running behind the counterfoil and around the fold."""
    face = G(stack, 0, 0, radius+.35, tau/2)
    ink, light = M('163831'), M('ebe3bb')
    for border, weight in ((0, 1.1), (3, .5)):
        u = 60-border
        top, bottom = -67+border, 55-border
        P(face, [(x, y, 0) for x, y in ((-u+4,top), (u-4,top), (u,top+4),
                                        (u,bottom-4), (u-4,bottom), (-u+4,bottom),
                                        (-u,bottom-4), (-u,top+4))], weight, ink, True)
    # The long axis of the note is vertical. Print from the short edge
    # towards the fold, unlike the live price and the receipt beneath it.
    for side in (-1, 1):
        for j in range(22):
            P(face, [(side*55, -35+4*j, .1), (side*60, -32+4*j, .1)], .55, ink)
        plate = G(face, side*50, -53, .6, tau/4)
        B(plate, 0, 0, 0, 24, 15, .4, ink, .18)
        for x in (-8, 8):
            ring(plate, x, 0, .25, 4.8, .4, light)
        B(plate, 0, 0, .55, 21, 11, .4, light, .18)
        T(plate, 0, 0, 1, '100', 12, ink)
        T(face, side*33, -52, .5, 'BANK', 6, ink, tau/4)
        for x in (27, 39):
            P(face, [(side*x, -62, .35), (side*x, -43, .35)], .4, ink)
    # A small round seal and serial break up the space across the open end.
    for j in range(13):
        a = tau*j/13
        ring(face, 7*cos(a)-11, -51+7*sin(a), .5, 2.4, .47, ink)
    C(face, -11, -51, .8, 6, .4, ink)
    ring(face, -11, -51, 1.4, 5, .48, light)
    T(face, -11, -51, 1.6, 'B', 8, light, tau/4)
    T(face, 13, -52, 1, 'K 0348', 6, ink, tau/4)
    # A second rosette peeks out below the balance, over the curved fold.
    for j in range(22):
        a = tau*j/22
        ring(face, 23*cos(a), 49+10*sin(a), .8, 4, .6, ink)
    C(face, 0, 48, 1, 14, 1, ink)
    ring(face, 0, 48, 1.8, 12, .55, light)


def counterfoil():
    """Turn a perforated receipt over the top edge of the folded banknotes."""
    paper = M('e6d9af', gloss=.86, light=.2, grit=105)
    shadow = M('655034')
    # From the short return behind the pad round to the face. Both ends
    # stand proud of the bills, casting a shadow under the loose corners.
    profile = [(-25, 61), (-35, 61), (-38, 62), (-40, 64), (-40, 66),
               (-39, 68), (-36, 69), (-31, 69), (-26, 68), (0, 66),
               (38, 67), (46, 68), (53, 70)]
    verts = [(x, y, z) for y, z in profile for x in (-54, 54)]
    faces = [(i, i+1, i+3, i+2) for i in range(0, len(verts)-2, 2)]
    leaf = t.mesh(None, verts, faces, paper)
    leaf.modifiers.new('Stock', 'SOLIDIFY').thickness = .006
    for face in leaf.data.polygons:
        face.use_smooth = True
    for x in range(-44, 45, 8):
        C(None, x, -32, 69.7, 1.55, .3, shadow)
        P(None, [(x, -32, 70), (x, -36, 71), (x, -40, 68), (x, -41, 63)],
          .76, shadow)


def wad():
    """Turn the stack, not the live fields: folded edge down, loose ends up."""
    stack = G(None, 2, 0, 36, tau/2)
    stack.rotation_euler.x = -.10
    stack.rotation_euler.y = .13
    outer = 16
    fold = -59
    # Alternate the edges so the individual leaves read at book size.
    stock = (M('657b69', grit=85), M('b8c5ab', grit=85))
    cover = M('a7c0ab', gloss=.85, light=.22, grit=95)
    for radius in range(2, outer+1):
        # A cross section from the rear hem over the fold to the front hem.
        i = radius - 2
        hem = 73 + (i * 3) % 5
        profile = [(hem, -radius)]
        for step in range(25):
            angle = tau * step / 48
            profile.append((fold-radius*sin(angle), -radius*cos(angle)))
        # A soft crease where the folded stack flattens out.
        profile.extend(((fold+5, radius-1.4), (fold+10, radius-.8),
                        (fold+27, radius), (hem-3, radius)))
        if radius == outer:
            # Change the paper grain under the bar.
            profile.insert(-1, (5, radius))
        # Roll the margins away from the light. The inner sheets show
        # through at the side of the fold.
        span = (-65, -63, -59, -49, -22, 0, 22, 49, 59, 63, 65)
        verts = []
        for y, z in profile:
            for x in span:
                bevel = max(abs(x)-56, 0)**2 * .035
                bow = (x/63)**2 * 1.3
                # Let the cover turn past both cut edges of the inner leaves.
                scale = 1.04 if radius == outer else 1
                verts.append((x * scale, y, z - bevel - bow))
        width = len(span)
        faces = [(k, k+width, k+width+1, k+1)
                 for k in range(len(verts)-width) if k % width != width-1]
        paper = cover if radius == outer else stock[i % 2]
        sheet = t.mesh(stack, verts, faces, paper, ((i % 3)-1)*.45, 0, 0)
        if radius == outer:
            # Darker fibres at the two long cut edges, not a printed border.
            sheet.data.materials.append(stock[0])
            sheet.data.materials.append(laid_paper(cover))
            for face in sheet.data.polygons:
                if face.index % (width-1) in (0, width-2):
                    face.material_index = 1
                elif face.center.y < -.05:
                    face.material_index = 2
        sheet.modifiers.new('Paper', 'SOLIDIFY').thickness = .007
        for face in sheet.data.polygons:
            face.use_smooth = True
    banknote(stack, outer)


def tender():
    """A spring clip on an upright folded wad, seen square to the brass bar."""
    s = kit.rig()
    t.prepare()
    s.render.resolution_x, s.render.resolution_y = 648, 660
    s.render.film_transparent = True
    kit.camera((0, 0, 6), (0, 0, 0), 50)
    s.camera.data.type = 'ORTHO'
    s.camera.data.ortho_scale = 1.65
    area((-1.55, .65, 2.8), (0, 0, 0), 108, (1, .89, .70), 1.8)
    area((1.45, .45, 2.5), (0, 0, 0), 68, (.67, .82, 1), 1.4)
    area((.1, -1.1, 1.6), (0, -.42, .52), 48, (1, .98, .88), 1.5)
    wad()
    counterfoil()
    # One continuous, brushed brass spring with rolled edges. Keep the
    # highlights away from the live price in the centre.
    brass = M('80612f', .34, .72, grit=66)
    lip = M('be9e57', .31, .78)
    patina = M('443219', .36, .74, grit=92)
    B(None, 0, 5, 76, 145, 36, 9, brass, 3)
    B(None, 0, 5, 80, 142, 29, 2, patina, .9)
    for y in (-12, -9, 19, 22):
        P(None, [(-71, y, 81), (71, y, 81)], 1.1, lip)
    for side in (-1, 1):
        # The increase record is wider than the decrease record.
        x = -67 if side == -1 else 68
        P(None, [(x, 5, 6), (x+side*5, 5, 16), (x+side*5, 5, 64),
                 (x, 5, 75), (x-side*12, 5, 77)], 5.5, t.bronze)
        C(None, x, 4.5, 78, 12.5, 5, patina, 1)
        ring(None, x, 4.5, 83, 11.5, .9, lip)
        ring(None, x, 4.5, 83, 9.6, .7, brass)
        t.lathe(None, x, 4.5, 83, [(9, 0), (8, 2.5), (6, 4), (3, 5), (0, 5.4)], lip)
    return s


if __name__ == '__main__':
    folder, *names = sys.argv[sys.argv.index('--')+1:]
    folder = Path(folder).resolve()
    folder.mkdir(parents=True, exist_ok=True)
    for name in names or ('hall2', 'network', 'credits', 'short', 'lessons', 'desk', 'tender'):
        scene = desk() if name == 'desk' else tender() if name == 'tender' else other_page(name)
        path = folder / ('extension-' + name + '.png')
        scene.render.filepath = str(path)
        bpy.ops.render.render(write_still=True)
        kit.motor.remove_stamps(path)
