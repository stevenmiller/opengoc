# SPDX-License-Identifier: GPL-3.0-or-later
"""The street chassis under the map camera. Invoked by buildings/overhead.py."""
from math import pi

import bpy

from buildings import mapkit
from . import render as car


def train(engine, car=car):
    # Short steel elevated coach and a locomotive with two domes and a cab.
    b, disc = car.block, car.disc
    b((0, 0, .46), (7.2, 2.02, .36), car.dark)
    for s in (-1, 1):
        b((s*3.5, 0, .59), (.22, 2.16, .26), car.chrome)
        for x in (-2.4, -1.6, 1.6, 2.4):
            disc((x, s*.92, .31), .31, .21, car.rubber)
    if engine:
        disc((.94, 0, 1.31), .81, 4.7, car.dark, 'x')
        b((-2.35, 0, 1.48), (2.23, 2.29, 1.88), car.timber)
        b((-2.35, 0, 2.54), (2.37, 2.48, .28), car.zinc, .12)
        for x in (-.68, .78, 2.64):
            disc((x, 0, 2.22), .45, .42, car.brass, 'z')
        disc((2.64, 0, 2.55), .49, .29, car.dark, 'z')
        disc((2.64, 0, 2.71), .32, .06, car.rubber, 'z')
        for s in (-1, 1):
            b((.85, s*.94, .8), (5, .12, .16), car.brass)
            for x in (-2.84, -1.95):
                b((x, s*1.15, 1.88), (.68, .04, .64), car.glass)
            b((.41, s*1.01, .46), (4.1, .065, .12), car.chrome)
        disc((3.36, 0, 1.31), .55, .15, car.zinc, 'x')
        disc((3.49, 0, 1.31), .22, .15, car.lamp, 'x')
    else:
        b((0, 0, 1.32), (6.92, 2.15, 1.52), car.timber, .16)
        b((0, 0, 2.14), (6.95, 2.31, .31), car.zinc, .14)
        b((0, 0, 2.38), (5.74, 1.46, .29), car.ivory, .12)
        for s in (-1, 1):
            b((0, s*1.08, 1.08), (6.68, .055, .12), car.brass)
            for j in range(-4, 5):
                b((j*.735, s*1.08, 1.59), (.57, .04, .65), car.glass)
        for j in (-2, 0, 2):
            b((j, 0, 2.59), (.42, .92, .15), car.dark)


# The map tells the traffic apart by kind, not by address: pale yellow saloons, red and cream sports cars,
# amber trucks, the blue-black police car, a brown tram and an olive train.
YELLOW, AMBER = (.93, .83, .34), (.93, .50, .15)
MAP_PAINTS = {
    'sedan': YELLOW, 'taxi': YELLOW, 'coupe': (.82, .03, .05), 'van': AMBER, 'delivery': AMBER, 'crates': AMBER,
    'pickup': AMBER, 'parcel': AMBER, 'police': (.035, .03, .07), 'tram': (.15, .09, .05),
}
FITTINGS = {   # everything the shared bodies wear, kept close to the paint so that 7 pixels stay one car
    'sedan': {'glass': (.50, .46, .20), 'canvas': (.93, .83, .34), 'dark': (.80, .70, .26), 'timber': (.6, .5, .2),
              'cast_iron': (.80, .70, .26), 'zinc': (.80, .70, .26)},
    'coupe': {'canvas': (.92, .80, .62), 'glass': (.75, .58, .45), 'timber': (.92, .80, .62), 'dark': (.25, .02, .02)},
    'van': {'ivory': (.90, .55, .20), 'zinc': (.70, .42, .12), 'glass': (.25, .12, .03), 'canvas': (.95, .58, .24),
            'timber': (.72, .40, .12), 'dark': (.22, .11, .04)},
    'delivery': {'canvas': (.50, .46, .22), 'glass': (.22, .14, .05), 'timber': (.72, .40, .12), 'dark': (.22, .11, .04)},
    'police': {'glass': (.05, .06, .16), 'dark': (.015, .015, .03), 'canvas': (.03, .03, .08), 'ivory': (.10, .10, .26)},
    'tram': {'cast_iron': (.05, .04, .03), 'brass': (.12, .08, .05), 'zinc': (.115, .08, .05), 'ivory': (.18, .11, .065), 'dark': (.03, .025, .02), 'timber': (.14, .08, .04)},
    'engine': {'dark': (.10, .10, .03), 'timber': (.17, .15, .04), 'zinc': (.22, .20, .055), 'brass': (.30, .26, .08),
               'lamp': (.80, .02, .02), 'rubber': (.02, .02, .01)},
    'coach': {'timber': (.13, .11, .085), 'zinc': (.14, .125, .10), 'ivory': (.105, .095, .08), 'dark': (.06, .055, .05)},
}
FITTINGS['taxi'] = FITTINGS['sedan']
FITTINGS['crates'] = FITTINGS['pickup'] = FITTINGS['parcel'] = FITTINGS['van']


def dress(name):
    """Repaint the shared fittings for one kind of body."""
    car.motor_paints()
    for part, rgb in FITTINGS[name].items():
        setattr(car, part, car.paint(f'{name} {part}', rgb, .05, .6))


def render(scene, directory):
    scene.camera.location = (0, 0, 20)
    scene.camera.rotation_euler = (0, 0, 0)
    scene.camera.data.ortho_scale = 10
    scene.render.resolution_x = scene.render.resolution_y = 240
    scene.view_settings.exposure = .5
    mapkit.plain_view(scene)
    # The road bank starts half a turn away from the street view (road_frame).
    # Additional body choices live in a separate optional bank, never in 0..119.
    for base, name, count in [(0, 'sedan', 16), (16, 'coupe', 16), (32, 'van', 16),
                              (48, 'delivery', 16), (64, 'crates', 16), (80, 'pickup', 16),
                              (96, 'police', 16), (112, 'tram', 2), (114, 'engine', 4),
                              (118, 'coach', 2), (120, 'taxi', 16), (136, 'parcel', 16)]:
        car.chassis = bpy.data.objects.new(name, None)
        bpy.context.collection.objects.link(car.chassis)
        dress(name)
        if name in ('engine', 'coach'):
            train(name == 'engine')
        else:
            body = car.paint(name, MAP_PAINTS[name], .05, .5)
            if name == 'tram':
                car.tram(body)
            elif name == 'parcel' and name not in car.PAINTS:
                # Kits predating the parcel body have the same panel chassis.
                # Show only the ribbed light roof from this angle.
                car.build('van', body)
                car.block((-1.69, 0, 2.35), (2.39, 1.71, .18), car.ivory, .089)
                for j in range(-2, 3):
                    car.block((-1.69, j*.31, 2.45), (2.12, .04, .033), car.zinc)
            else:
                car.build(name, body)
        for i in range(count):
            car.chassis.rotation_euler.z = -pi/2 - i*(pi/8 if count == 16 else pi/2)
            path = directory / f'traffic-{base+i:03}.png'
            scene.render.filepath = str(path)
            bpy.ops.render.render(write_still=True)
            car.remove_stamps(path)
        for obj in list(car.chassis.children) + [car.chassis]:
            bpy.data.objects.remove(obj, do_unlink=True)
