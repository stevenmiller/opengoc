# SPDX-License-Identifier: GPL-3.0-or-later
"""Four pose blocks of four-slot rounds, each slot indexed like the generated people bank."""
from collections import Counter
from string import digits

from PIL import Image, ImageDraw

from . import chalk, layout
from ..vehicles import convert as street

# Leave map, furniture, shadow, font, fan and vehicle colours intact.
INKS = [i for i in range(2, 116) if i not in (7, 24, 48, 62, 92, 94)
        and not 32 <= i <= 43 and i not in range(45, 116, 5)]
# The last four of those are kept for blood (people/blood.py), from fresh to dried.
RED = dict(zip(INKS[-4:], ((204, 34, 28), (152, 22, 26), (110, 11, 19), (72, 8, 12))))


def learn(pictures, colours):
    """Choose the people's inks from their own cloth, hair and skin.

    Most of a street crowd is dark wool. Counting every pixel would give a quarter of the inks to near-black and leave
    none for blond hair, a gold waistcoat or a white shirt, so each shade votes with the square root of its area.
    Pixels outside the figures do not count.
    """
    votes = Counter()
    for path in pictures:
        with Image.open(path) as raw:
            image = raw.resize(street.FRAME, Image.Resampling.LANCZOS)
        for count, (r, g, b, a) in image.getcolors(image.width * image.height):
            if a >= 112:
                votes[r & ~7 | 4, g & ~7 | 4, b & ~7 | 4] += count
    ballot = [shade for shade, count in sorted(votes.items()) for _ in range(max(1, round(count**.5)))]
    card = Image.new('RGB', (len(ballot), 1))
    card.putdata(ballot)
    palette = card.quantize(colors=len(INKS) - len(RED), method=Image.Quantize.MEDIANCUT, kmeans=3).getpalette()
    for n, slot in enumerate(INKS[:-len(RED)][:len(palette) // 3]):
        colours[slot] = tuple(palette[3*n:3*n + 3])
    for slot, ink in RED.items():
        colours[slot] = ink


def bodies(source, colours, variants, directions, frames):
    if (variants, directions, frames) != (len(layout.MODELS), layout.DIRECTIONS, layout.FRAMES):
        raise ValueError('people layout differs from procedural description')
    from ..extras import sprite
    paths = [source / layout.filename(model, pose, d, f)
             for pose in layout.POSES for model in layout.OUTFITS
             for d in range(directions) for f in range(frames)]
    # Everybody walking and standing, every other picture, shows each outfit from all sides.
    learn(paths[:len(paths) // 2][::2], colours)
    return [sprite(path, colours, INKS, street.FRAME, street.FRAME) for path in paths]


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
    if pose.startswith(('blazing', 'collapse')):
        frame += int(pose[-1])*4
        pose = 'burn' if pose.startswith('blazing') else 'burnfall'
        flames = BLAZE[pose][frame//3]
    else:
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
    burning = pose in BLAZE or pose.startswith(('blazing', 'collapse'))
    if burning:
        colours[fire.SOOT:fire.SOOT + 5] = fire.HEAT
        inks = INKS + list(range(fire.SOOT, fire.SOOT + 5))
    for model in layout.OUTFITS:
        for d in range(layout.DIRECTIONS):
            for f in range(layout.FRAMES):
                path = source / layout.filename(model, pose, d, f)
                if not burning:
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


def blood(source, colours, kind):
    """One block of layout.BLOOD, in bank order. A wound the body hides is a single see-through pixel."""
    from ..extras import indexed_sprite
    drawn = {}
    for model in ('suit', 'dress'):
        for d in range(layout.DIRECTIONS):
            for f in range(layout.FRAMES):
                name = f'pool-{d}-{f}.png' if kind == 'pool' else layout.filename(model, kind, d, f)
                with Image.open(source / name) as raw:
                    if raw.mode != 'RGBA' or raw.size != tuple(3*n for n in street.FRAME):
                        raise ValueError(f'expected supersampled RGBA sprite: {name}')
                    small = raw.resize(street.FRAME, Image.Resampling.LANCZOS)
                if small.getchannel('A').getextrema()[1] < 112:
                    drawn[model, d, f] = (1, 1, street.FRAME[0]//2, street.layout.GROUND, *street.FRAME), bytes(1)
                else:
                    drawn[model, d, f] = indexed_sprite(small, colours, list(RED), street.FRAME, name=name)
    for outfit in layout.OUTFITS:
        model = 'dress' if outfit.startswith('dress') else 'suit'
        for d in range(layout.DIRECTIONS):
            for f in range(layout.FRAMES):
                yield drawn[model, d, f]


def shadow():
    # The renderer already gives living people one shared shadow at the body anchor.
    image = Image.new('L', street.FRAME)
    x, y = street.FRAME[0] // 2 + 2, street.layout.GROUND + 1
    ImageDraw.Draw(image).ellipse((x - 10, y - 5, x + 10, y + 5), fill=24)
    return street.stipple(image)


def check_actions(pictures, order):
    """Check the actual indexed frames, including all rounds and headings."""
    expected = (*layout.POSES, 'run', *layout.WALK[1:], *layout.RUN[1:],
                'outline', *layout.ACTS, *layout.EXTRA)
    count = len(layout.OUTFITS)*layout.DIRECTIONS*layout.FRAMES
    if tuple(order) != expected or len(pictures) != len(expected)*count:
        raise ValueError('incomplete people action bank')
    for base in range(0, count, layout.FRAMES):
        # No gesture may be a copy of a default standing, running or falling
        # drawing, including a different stage of that default.
        defaults = {pictures[b*count+base+f][-1] for b in range(9) for f in range(layout.FRAMES)}
        standing = {pictures[count+base+f][-1] for f in range(layout.FRAMES)}
        for block, pose in enumerate(expected):
            for f in range(layout.FRAMES):
                pixels = pictures[block*count+base+f][-1]
                if not any(pixels) or (block != 1 and pixels in standing) or (block >= 10 and pixels in defaults):
                    model, d = divmod(base//layout.FRAMES, layout.DIRECTIONS)
                    name = layout.filename(layout.OUTFITS[model], pose, d, f)
                    raise ValueError(f'empty or substituted action picture: {name}')
