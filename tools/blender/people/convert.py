# SPDX-License-Identifier: GPL-3.0-or-later
"""Four pose blocks of four-slot rounds, each slot indexed like the generated people bank."""
from PIL import Image, ImageDraw

from . import layout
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


def shadow():
    # The renderer already gives living people one shared shadow at the body anchor.
    image = Image.new('L', street.FRAME)
    x, y = street.FRAME[0] // 2 + 2, street.layout.GROUND + 1
    ImageDraw.Draw(image).ellipse((x - 10, y - 5, x + 10, y + 5), fill=24)
    return street.stipple(image)
