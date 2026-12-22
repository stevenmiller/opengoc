# SPDX-License-Identifier: GPL-3.0-or-later
"""One wingbeat over the flock's eight existing animation frames."""
from math import radians

SIZE = (32, 32)
POSES = ('lift', 'spread', 'dip', 'fold')  # legacy single-view kit
# Reach, elbow and tip height. Keep the pale leading edges close to
# level, with a shallow downstroke and a slightly tucked recovery.
# The body and the camera stay fixed across the whole loop.
BEAT = ((.57, .11, .16), (.64, .09, .12), (.69, .05, .03), (.66, .01, -.06),
        (.60, -.01, -.10), (.54, .01, -.06), (.51, .05, .03), (.52, .09, .12))
FACINGS = 8


def filename(frame, direction):
    return f'bird-{frame}-{direction}.png'


def render(output, studio):
    import bpy
    from mathutils import Vector
    s = studio.scene
    s.render.resolution_x, s.render.resolution_y = (3*n for n in SIZE)
    cam = s.camera
    cam.location = (0, -9, 5.196)
    cam.rotation_euler = (-Vector(cam.location)).to_track_quat('-Z', 'Y').to_euler()
    cam.data.ortho_scale = 1.8
    cam.data.shift_x = cam.data.shift_y = 0
    back = studio.paint('Mantle', (.27, .36, .45))
    neck = studio.paint('Neck', (.018, .092, .108))
    dark = studio.paint('Tips', (.027, .032, .05))
    for frame, (reach, bend, tip) in enumerate(BEAT):
        group = bpy.data.objects.new('Flight', None)
        bpy.context.collection.objects.link(group)
        studio.chassis = group
        oval = studio.prop_sphere
        oval((0, 0, 0), (.33, .13, .117), back)
        oval((.23, 0, .065), (.117, .107, .122), neck)
        oval((.34, 0, .126), (.094, .086, .08), dark)
        oval((.442, 0, .104), (.072, .036, .034), studio.brass)
        oval((-.31, 0, .003), (.194, .112, .043), dark)
        for sign in (-1, 1):
            for i in range(5):
                start = Vector((.16-.058*i, 0, .02))
                joint = Vector((.12-.075*i, sign*reach*.52, bend))
                end = Vector((-.06-.065*i, sign*(reach-.024*i), tip))
                studio.piping([start, joint, joint.lerp(end, .65)], .062, studio.ivory if i < 2 else back)
                studio.piping([joint.lerp(end, .65), end], .044, dark)
        for direction in range(FACINGS):
            # facing8, not the motor turntable: 0 down, 2 left, 4 up.
            group.rotation_euler.z = radians(-90 - direction*360/FACINGS)
            path = output / filename(frame, direction)
            s.render.filepath = str(path)
            bpy.ops.render.render(write_still=True)
            studio.remove_stamps(path)
        for ob in list(group.children) + [group]:
            bpy.data.objects.remove(ob, do_unlink=True)


def replace(records, source, colours, inks, directions):
    from PIL import Image, ImageDraw
    from ..extras import sprite
    paths = [source / f'bird-{key}.png' for key in POSES]
    if any(source.glob('bird-*-*.png')):
        frames = [[source / filename(f, d) for d in range(FACINGS)] for f in range(len(BEAT))]
    elif any(p.is_file() for p in paths):
        frames = [[p] for p in paths]
    else:
        return '', ''
    # Every view keeps the same bottom-centre anchor. Repeat the eight
    # facings to fill each sixteen-direction vehicle block.
    views = []
    for frame in frames:
        sprites = [sprite(p, colours, inks, SIZE, (32, 53)) for p in frame]
        views.append([sprites[d % len(sprites)] for d in range(directions)])
    records[20*directions:21*directions] = views[0]
    image = Image.new('L', (13, 5))
    ImageDraw.Draw(image).ellipse((0, 0, 12, 4), fill=24)
    mask = bytes(v if (i%13 + 2*(i//13)) % 3 == 0 else 0 for i, v in enumerate(image.tobytes()))
    shadows = f'20\t{len(records)}\n'
    records.extend([((13, 5, 0, 0, 13, 6), mask)]*directions)
    variants = f'20\t{len(views)-1}\t{len(records)}\n'
    for view in views[1:]:
        records.extend(view)
    return shadows, variants
