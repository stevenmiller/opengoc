# SPDX-License-Identifier: GPL-3.0-or-later
"""Four pose blocks of four-slot rounds, each slot indexed like the generated people bank."""
from string import digits

from PIL import Image, ImageDraw

from . import chalk, layout
from ..vehicles import convert as street

# Leave map, furniture, shadow, font, fan and vehicle colours intact.
INKS = [i for i in range(2, 116) if i not in (7, 24, 48, 62, 92, 94)
        and not 32 <= i <= 43 and i not in range(45, 116, 5)]


def bodies(source, colours, variants, directions, frames):
    if (variants, directions, frames) != (len(layout.MODELS), layout.DIRECTIONS, layout.FRAMES):
        raise ValueError('people layout differs from procedural description')
    paths = [source / layout.filename(model, pose, d, f)
             for pose in layout.POSES for model in layout.OUTFITS
             for d in range(directions) for f in range(frames)]
    return list(street.indexed_sprites(paths, directions * frames, colours, INKS))


def runners(source, colours, pose='run'):
    # Preserve the original four pose blocks, order and palette byte for byte.
    from ..extras import sprite
    for model in layout.OUTFITS:
        for d in range(layout.DIRECTIONS):
            for f in range(layout.FRAMES):
                path = source / layout.filename(model, pose, d, f)
                yield sprite(path, colours, INKS, street.FRAME, street.FRAME)


# Flames over a burning person, from the street's fire (vehicles/fire.py) in its five heat inks: one ragged column
# around the body while he runs and falls, then a low smoulder once he is down. Per flame: radius, centre height up
# the body (0 feet, 1 head), vertical stretch, holes (0 to 1) and warmth.
RUNNING = ((10, .55, 1.5, .62, .85),)
BLAZE = {'burn': (RUNNING,) * 4,
         'burnfall': (RUNNING, ((10, .5, 1.35, .62, .85),), ((10, .5, 1, .64, .8),),
                      ((6, .5, 1, .5, .6), (5, .5, 1, .55, .5)))}


def blaze(picture, pose, model, direction, frame):
    """Lay the flames of one burning picture over the body, centred on it; returns RGBA."""
    from ..vehicles import fire
    box = picture.getchannel('A').point(lambda a: 255 if a >= 112 else 0).getbbox()
    if not box:
        return picture
    out = picture.copy()
    flames = BLAZE[pose][frame]
    seed = 7919*layout.MODELS.index(model.rstrip(digits)) + 97*direction + 13*frame
    for n, (radius, up, stretch, holes, warmth) in enumerate(flames):
        size = 2*radius + 2
        ball = fire.ball((size, size), radius, warmth, holes, seed + n)
        ball = ball.resize((size, round(size*stretch)), Image.Resampling.NEAREST)
        bands = [[fire.HEAT[i - fire.SOOT][c] if i >= fire.SOOT else 0 for i in range(256)] for c in range(3)]
        colour = Image.merge('RGBA', [ball.point(b) for b in bands] + [ball.point([0] + [255]*255)])
        # Two smoulders sit apart along a body on the ground, one at each end of it.
        x = box[0] + (box[2] - box[0])*((n + 1)/(len(flames) + 1))
        y = box[3] - (box[3] - box[1])*up
        out.alpha_composite(colour, (round(x - ball.width/2), round(y - ball.height/2)))
    return out


def acts(source, colours, pose):
    """One block of layout.ACTS, in bank order; the burning ones also use the five fire inks."""
    from ..extras import indexed_sprite, sprite
    from ..vehicles import fire
    inks = INKS
    if pose in BLAZE:
        colours[fire.SOOT:fire.SOOT + 5] = fire.HEAT
        inks = INKS + list(range(fire.SOOT, fire.SOOT + 5))
    for model in layout.OUTFITS:
        for d in range(layout.DIRECTIONS):
            for f in range(layout.FRAMES):
                path = source / layout.filename(model, pose, d, f)
                if pose not in BLAZE:
                    yield sprite(path, colours, inks, street.FRAME, street.FRAME)
                    continue
                with Image.open(path) as raw:
                    if raw.mode != 'RGBA' or raw.size != tuple(3*n for n in street.FRAME):
                        raise ValueError(f'expected supersampled RGBA sprite: {path}')
                    small = raw.resize(street.FRAME, Image.Resampling.LANCZOS)
                yield indexed_sprite(blaze(small, pose, model, d, f), colours, inks, street.FRAME, name=path)


def outlines(source):
    # One line drawing per direction for everybody, like the original. A block has
    # four pictures per direction and outfit, so the same one fills them all.
    drawn = [chalk.outline(source / f'chalk-{d}.png') for d in range(layout.DIRECTIONS)]
    for _ in layout.OUTFITS:
        for picture in drawn:
            yield from [picture] * layout.FRAMES


def shadow():
    # The renderer already gives living people one shared shadow at the body anchor.
    image = Image.new('L', street.FRAME)
    x, y = street.FRAME[0] // 2 + 2, street.layout.GROUND + 1
    ImageDraw.Draw(image).ellipse((x - 10, y - 5, x + 10, y + 5), fill=24)
    return street.stipple(image)
