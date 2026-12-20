# SPDX-License-Identifier: GPL-3.0-or-later
"""Finish the Blender plates before cutting the three layer-switch sizes."""
from PIL import Image, ImageChops, ImageFilter


def scenes(folder):
    for name in ('Loading', 'Prison'):
        path = folder / f'{name}.png'
        if not path.is_file():
            raise FileNotFoundError(f'{path}: render tools/blender/loading/render.py into this folder first')
        with Image.open(path) as raw:
            if raw.size != (1280, 960):
                raise ValueError(f'{path}: expected the 1280 x 960 plate')
            picture = raw.convert('RGB')
        # A little halation from the lamp bulbs and the bright sky only.
        hot = picture.convert('L').point(lambda x: max(0, x-192))
        bloom = ImageChops.multiply(picture, hot.convert('RGB'))
        for radius in (5, 19):
            picture = ImageChops.screen(picture, bloom.filter(ImageFilter.GaussianBlur(radius)))
        yield name, picture
