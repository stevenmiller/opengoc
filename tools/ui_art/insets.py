# SPDX-License-Identifier: GPL-3.0-or-later
"""Put small studio pictures in the clipboard sockets, never over a live name.

Only uses the optional PNG directories passed to the pack builder. A kit without the
other art flags keeps its hand-painted subjects. Reductions are shared between sets.
"""
from functools import lru_cache
from pathlib import Path

from PIL import Image, ImageOps

import catalog
from . import layout


# Ground-level and assembled street renders. A modular-only render still works.
FRONTS = ('shop', 'works', 'cafe', 'hall', 'bank', 'depot', 'rowhouse')
MODELS = (265, 267, 268, 245, 293, 263, 269, 253, 294, 273, 307, 264, 295)


def decorate(pictures, portraits, buildings, stock=None):
    if portraits is None and buildings is None:
        return

    @lru_cache(None)
    def layer(name, frame):
        with Image.open(Path(portraits) / (name+'.png')) as im:
            n = im.height
            start = frame % (im.width//n) * n
            return im.crop((start, 0, start+n, n)).convert('RGBA').resize((96, 96), Image.Resampling.LANCZOS)

    @lru_cache(None)
    def street(name):
        with Image.open(Path(buildings) / (name+'.png')) as im:
            tile = im.convert('RGBA')
            tile = tile.crop(tile.getbbox())
            return ImageOps.contain(tile, (128, 128), Image.Resampling.LANCZOS)

    def portrait(subject, seat):
        from blender.portraits import layout as studio
        model = seat % studio.FACES
        female = studio.female(model)
        tones = ((231, 216, 183), (112, 66, 47), (144, 169, 195), (190, 161, 115))
        base = Image.new('RGBA', (96, 96), tones[seat % len(tones)])
        base.alpha_composite(layer(f'face-{model}', seat%6))
        if subject == 'uniform':
            base.alpha_composite(layer('uniform', seat))
        else:
            base.alpha_composite(layer('dress' if female else 'suit', seat))
            base.alpha_composite(layer('scarf' if female else 'tie', seat))
            if subject in ('hat', 'crowd'):
                base.alpha_composite(layer('bonnet' if female else 'hat', seat))
        return base

    @lru_cache(None)
    def snapshot(subject, seat):
        if subject == 'shop':
            if buildings is None:
                return None
            name = f'model-{MODELS[seat % len(MODELS)]}'
            if not (Path(buildings) / (name+'.png')).is_file():
                name = FRONTS[seat % len(FRONTS)]
            if not (Path(buildings) / (name+'.png')).is_file():
                return None
            base = Image.new('RGBA', (128, 128), (230, 215, 184))
            base.paste((172, 146, 111), (0, 86, 128, 128))
            piece = street(name)
            base.alpha_composite(piece, ((128-piece.width)//2, 128-piece.height))
            return base
        if portraits is not None and subject in ('hat', 'uniform', 'crowd', 'bare'):
            return portrait(subject, seat)
        return None

    def inset(image, rect, picture):
        x, y, w, h = rect
        margin = int(min(w, h)*.055+1)
        thumb = picture.resize((w-2*margin, h-2*margin), Image.Resampling.LANCZOS)
        image.paste(thumb, (x+margin, y+margin))

    for res in layout.SETS:
        for file in (5, 26, 29):
            for start, recipe in catalog.L[file].items():
                if recipe[0] != 'filters':
                    continue
                strip = pictures[layout.sprite_name(res, file, start)]
                names = recipe[1]
                slots = catalog.sockets(*strip.size, file*1000+start, len(names))
                for i, (x, y, side) in enumerate(slots):
                    # A strip and all its overlay states must depict the same subject.
                    pressed = start+1+i
                    if file == 5:
                        pressed = catalog.NARROW[start]+i
                    subject = names[i]
                    if file == 26 and start == 247 and subject == 'crowd':
                        # The member selector already contains a group portrait.
                        continue
                    if file == 26 and start == 229:
                        subject = 'shop'  # business setup tabs
                    seat = file*7+start+i
                    if file == 26 and start == 85:
                        seat = i
                    picture = snapshot(subject, seat)
                    if picture is None:
                        continue
                    inset(strip, (x, y, side, side), picture)
                    # A mixed member switch still shares its other socket with the building inset.
                    if stock and layout.sprite_name(res, file, start) in stock:
                        inset(stock[layout.sprite_name(res, file, start)], (x, y, side, side), picture)
                    for idx in (pressed, pressed+len(names)):
                        tile = pictures[layout.sprite_name(res, file, idx)]
                        art = picture if idx == pressed else ImageOps.colorize(
                            picture.convert('L'), (107, 101, 92), (214, 211, 198)).convert('RGBA')
                        inset(tile, (0, 0, *tile.size), art)
