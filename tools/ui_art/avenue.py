# SPDX-License-Identifier: GPL-3.0-or-later
"""Shared native-size street and roof marks. See painted/PROVENANCE.md."""
from functools import lru_cache
from pathlib import Path

from PIL import Image

SUBJECTS = ('pause', 'query', 'roofs', 'streets', 'flag_roof', 'flip', 'cut', 'crate', 'check')


@lru_cache(None)
def mark(name):
    y, x = divmod(SUBJECTS.index(name), 3)
    path = Path(__file__).with_name('painted') / 'avenue.png'
    with Image.open(path) as image:
        tile = image.convert('RGBA').crop((32*x, 32*y, 32*x+32, 32*y+32))
    return tile.crop(tile.getbbox())
