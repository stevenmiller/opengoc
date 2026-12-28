# SPDX-License-Identifier: GPL-3.0-or-later
"""Wear tied to model space, shared across bricks rather than reset on each brick."""


WALL = {'clay', 'rust', 'tile', 'buff', 'wheat', 'ochre', 'sand', 'cream', 'stone', 'mortar', 'oak',
        'quay_stone', 'wet_stone', 'coping', 'timber', 'timber_pale', 'timber_dark'}
GROUND = {'paver', 'chalk', 'granite', 'asphalt', 'repair', 'flag', 'flag_worn', 'kerbstone'}
ROOF = {'slate', 'lead', 'zinc', 'rubble', 'bluestone', 'bluestone_dark'}


def weather(material, distant=False):
    name = material.name.removeprefix('sign_')
    painted = name.startswith('siding_')
    wall = painted or name.startswith('brick_') or name in WALL
    if not wall and name not in GROUND | ROOF | {'river', 'wash'}:
        return
    nodes = material.node_tree.nodes
    link = material.node_tree.links.new
    shader = nodes['Principled BSDF']
    base = shader.inputs['Base Color']
    rgb = base.default_value[:3]

    def node(kind, x, y, label):
        n = nodes.new('ShaderNode' + kind)
        n.location = (shader.location.x+x, shader.location.y+y)
        n.label = label
        return n

    coords = node('TexCoord', -1320, 0, 'Local to this floor').outputs['Object']

    def noise(scale, y, label, stretch=1):
        source = coords
        if stretch != 1:
            transform = node('VectorMath', -1120, y, 'Runoff')
            transform.operation = 'MULTIPLY'
            transform.inputs[1].default_value = (1, 1, stretch)
            link(coords, transform.inputs[0])
            source = transform.outputs[0]
        tex = node('TexNoise', -900, y, label)
        tex.inputs['Scale'].default_value = scale
        tex.inputs['Detail'].default_value = 3.0
        tex.inputs['Roughness'].default_value = 0.65
        link(source, tex.inputs['Vector'])
        return tex.outputs['Fac']

    if name in ('river', 'wash'):
        # Short broken wavelets, compressed by the street camera. A broad
        # specular reflection would turn the whole river grey at this angle.
        shader.inputs['Specular IOR Level'].default_value = 0
        drift = node('Mapping', -1120, 0, 'Wave direction')
        drift.inputs['Rotation'].default_value[2] = -0.48
        link(coords, drift.inputs['Vector'])
        stretch = node('VectorMath', -1020, 0, 'Wave length')
        stretch.operation = 'MULTIPLY'
        stretch.inputs[1].default_value = (0.60, 1.9, 1)
        link(drift.outputs[0], stretch.inputs[0])
        coords = stretch.outputs[0]
        ripple = noise(9 if name == 'wash' else 5.5, 0, 'Ripples')
        ramp = node('ValToRGB', -340, 0, 'Troughs and reflected sky')
        low, high = ramp.color_ramp.elements
        low.position, high.position = 0.38, 0.67
        low.color = (0.003, 0.009, 0.018, 1)
        high.color = (*rgb, 1)
        link(ripple, ramp.inputs['Fac'])
        link(ramp.outputs[0], base)
        return

    # At 38 screen pixels per Blender unit keep both broad, legible stains
    # and small irregularities. Noise below a pixel vanishes in the 64 inks.
    if distant:
        # One soft wash across a roof, not subpixel grain on every slate.
        wash = noise(0.75, 0, 'Broad weathering')
        ramp = node('ValToRGB', -340, 0, 'Shade to sun')
        low, high = ramp.color_ramp.elements
        low.color = (*(c*0.64 for c in rgb), 1)
        high.color = (*(c*1.04 for c in rgb), 1)
        link(wash, ramp.inputs['Fac'])
        link(ramp.outputs['Color'], base)
        return
    # The big flags have no pattern of their own: a coarse stone grain, a few pixels across, gives them one.
    flag = name in ('flag', 'flag_worn')
    broad = noise(7 if flag else 1.8, 0, 'Grime')
    if wall:
        fine = noise(11, -440, 'Rain streaks', 0.12)
    else:
        fine = noise(24 if flag else 15, -440, 'Worn surface')
    mix = node('Math', -690, 0, 'Combined wear')
    mix.operation = 'ADD'
    link(broad, mix.inputs[0])
    link(fine, mix.inputs[1])
    mean = node('Math', -520, 0, 'Average')
    mean.operation = 'MULTIPLY'
    mean.inputs[1].default_value = 0.5
    link(mix.outputs[0], mean.inputs[0])
    ramp = node('ValToRGB', -340, 0, 'Stained to clean')
    link(mean.outputs[0], ramp.inputs['Fac'])
    low, high = ramp.color_ramp.elements
    # Moderate contrast on repeated road diamonds; stronger runoff on stone.
    dark = 0.64 if painted else 0.49 if name in GROUND else 0.26
    low.position, high.position = 0.35, 0.65
    low.color = (*(c*dark for c in rgb), 1)
    high.color = (*(c*1.19 for c in rgb), 1)
    link(ramp.outputs['Color'], base)
