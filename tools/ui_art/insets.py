# SPDX-License-Identifier: GPL-3.0-or-later
"""Put small studio pictures in the clipboard sockets, never over a live name.

Only uses the optional PNG directories passed to the pack builder. A kit without the
other art flags keeps its hand-painted subjects. Reductions are shared between sets.
"""
from functools import lru_cache
from pathlib import Path

from PIL import Image, ImageDraw, ImageOps

import catalog
from . import layout


# Ground-level and assembled street renders. A modular-only render still works.
FRONTS = ('shop', 'works', 'cafe', 'hall', 'bank', 'depot', 'rowhouse')
MODELS = (265, 267, 268, 245, 293, 263, 269, 253, 294, 273, 307, 264, 295)


def skyline(size):
    """A dusk waterfront for the Gangs card. Keep a legible roofline at both book sizes."""
    w, h = size
    image = Image.new('RGBA', size)
    d = ImageDraw.Draw(image)
    water = h - 6
    for y in range(water):
        d.line((0, y, w, y), tuple(a + (b-a)*y//water for a, b in
                                   zip((58, 77, 95), (255, 197, 113))))
    d.ellipse((w-32, 7, w-19, 20), fill='#ffecc1')
    for x in range(0, w, 7):
        d.rectangle((x, water-8-(x*11)%16, x+6, water), fill='#81635a')
    # Alternating towers, stepped crowns and window lights.
    for i, rise in enumerate((20, 29, 22, 42, 25, 33, 21, 16, 28, 18, 23)):
        x, end = w*i//11, w*(i+1)//11
        y = water - rise
        ink = '#26313b' if i%2 else '#3f3b41'
        if rise > 26:
            d.rectangle((x+2, y-4, end-3, y), fill=ink)
            d.line(((x+end)//2, y-8, (x+end)//2, y), fill=ink)
        d.rectangle((x, y, end-1, water), fill=ink)
        for row in range(y+3, water-1, 4):
            for col in range(x+2, end-1, 3):
                if (col*5 + row*3) % 7 < 3:
                    d.line((col, row, col, row+1), fill='#ffcf7a')
    d.rectangle((0, water, w, h), fill='#233643')
    for x in range(3, w, 9):
        y = water+1+x%5
        d.line((x, y, x+3, y), fill='#be975d')
    d.rectangle((0, 0, w-1, h-1), outline='#574534')
    return image


def fit_building_switch(image, res, index):
    """The page ends partway through the lower key. Keep the live rectangle
    and fit a complete miniature and rim above the page edge, after insetting.
    """
    small = res == '640'
    strip = index == 247
    if strip:
        x, y, n = catalog.sockets(*image.size, 26247, 2)[1]
        tile = image.crop((x, y, x+n, y+n))
    else:
        tile = image
    # Both the resting strip and the two overlays have their own bearings.
    origins = ({247: (5, 116), 249: (0, 1), 251: (0, 0)} if small else
               {247: (4, 56), 249: (2, 2), 251: (0, 0)})
    x, y = origins[index]
    w, h = (32, 18) if small else (40, 24)
    pad = int(min(tile.size)*.055+1)
    art = tile.crop((pad, pad, tile.width-pad, tile.height-pad))
    icon = ImageOps.contain(art, (h-4, h-4), Image.Resampling.LANCZOS)
    key = Image.new('RGBA', (w, h), '#ecd8b6')
    d = ImageDraw.Draw(key)
    d.rectangle((0, 0, w-1, h-1), outline='#473526')
    d.rectangle((1, 1, w-2, h-2), outline='#b51f16' if index == 249 else '#fff4d3')
    key.alpha_composite(icon, ((w-icon.width)//2, 2))
    result = image.copy()
    result.paste('#806145', (0, y if strip else 0, image.width, image.height))
    result.paste(key, (x, y))
    return result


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
