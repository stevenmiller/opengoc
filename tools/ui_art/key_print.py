# SPDX-License-Identifier: GPL-3.0-or-later
"""Print the six illustrated keys inside their existing wells, after the palette is chosen.

The models are built on the printed grid (key_models.py), so a resting key is a plain
box reduction: no resampling halo, no grain on the subject. Only the paper is speckled.
"""
from pathlib import Path
from random import Random

from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageOps

import layout


SUBJECTS = ('boot', 'fallen', 'crew', 'ladder', 'pay', 'plus')
CANVAS = {'large': 36, 'small': 24}  # printed pixels across one master
CUTS = {'800': 'large', '640': 'small'}
MASTERS = tuple(f'{name}-{cut}' for name in SUBJECTS for cut in CANVAS)
SIDE = 432
SHEET = 'card-keys.png'
PAPER, CORNER, SHADE, EDGE = '#f4ead0', '#cdb38a', '#6d4a30', '#2a1a14'
# The organiser's City Plan tool keys (bank 4) are faced with mossy green baize, not card.
BAIZE = ('#969a4a', '#5c5832')


def save(folder, studio):
    """Carry the studio sitting with its kit. Older studios keep their old keys."""
    path = Path(folder)/SHEET
    if not any('key-'+name in studio for name in MASTERS):
        path.unlink(missing_ok=True)
        return
    strip = Image.new('RGBA', (len(MASTERS)*SIDE, SIDE))
    for i, name in enumerate(MASTERS):
        im = studio.get('key-'+name)
        if im is None or im.size != (SIDE, SIDE) or im.getchannel('A').getextrema() != (0, 255):
            raise ValueError(f'Missing or invalid studio key: {name}')
        strip.paste(im, (i*SIDE, 0))
    strip.save(path)


def load(folder):
    path = Path(folder)/SHEET
    if not path.is_file():
        return {}
    with Image.open(path) as strip:
        if strip.size != (len(MASTERS)*SIDE, SIDE) or strip.mode != 'RGBA':
            raise ValueError(f'Invalid key sheet: {path}')
        result = {}
        for i, name in enumerate(MASTERS):
            im = strip.crop((i*SIDE, 0, (i+1)*SIDE, SIDE))
            if im.getchannel('A').getextrema() != (0, 255):
                raise ValueError(f'Invalid key silhouette: {name}')
            result[name] = im
        return result


def seat(res, bank, frame):
    """Return subject, print rectangle and muted flag. Leave empty seats empty."""
    if bank == 0 and 6 <= frame <= 19 and frame not in (14, 17):
        name = SUBJECTS[(frame-6)//3]
        w, h = layout.SIZES[res, bank, frame][:2]
        # The money key alone has a transparent shoulder on the large card.
        x, y, w, h = (2, 1, 32, 32) if name == 'pay' and res == '800' else (0, 0, w, h)
        border = 3 if name in ('boot', 'fallen', 'pay') else 2
        return name, (x+border, y+border, x+w-border, y+h-border), frame in (8, 11)
    if bank == 4 and frame in (0, 2):
        w = layout.SIZES[res, bank, frame][0]
        x, y, w = layout.map_socket(res, w, 1) if frame == 0 else (0, 0, w)
        return 'plus', (x+2, y+2, x+w-2, y+w-2), False
    return None


def paper(size, grain, tones=(PAPER, CORNER)):
    """Tea-stained card: light at the upper left, one soft step darker at the lower right."""
    w, h = size
    near, far = (Image.new('RGB', (1, 1), c).getpixel((0, 0)) for c in tones)
    sheet = Image.new('RGB', size)
    for y in range(h):
        for x in range(w):
            t = max(0, .62*(x/w)+.62*(y/h)-.30)**1.5
            speck = grain.uniform(-5, 5)
            sheet.putpixel((x, y), tuple(round(a+(b-a)*t+speck) for a, b in zip(near, far)))
    return sheet


def well(master, canvas, size, rest):
    """Crop on whole printed pixels, and shrink only when the seat is smaller than at rest."""
    unit = master.width//canvas
    w, h = size
    if rest and (w < rest[0] or h < rest[1]):
        fit = max(rest[0]/w, rest[1]/h)
        x, y = (canvas-w*fit)/2, (canvas-h*fit)/2
        return master.resize(size, Image.Resampling.LANCZOS, tuple(v*unit for v in (x, y, x+w*fit, y+h*fit)))
    x, y = (canvas-w)//2*unit, (canvas-h)//2*unit
    return master.crop((x, y, x+w*unit, y+h*unit)).resize(size, Image.Resampling.BOX)


def proof(master, canvas, size, muted=False, rest=None, stock=None):
    """Lay the subject and its short cast shadow on the card, at the printed size."""
    unit = master.width//canvas
    cover = master.getchannel('A')
    cast = ImageChops.offset(cover, round(1.1*unit), round(1.3*unit))
    ImageDraw.Draw(cast).rectangle((0, 0, master.width, round(1.3*unit)), 0)
    ImageDraw.Draw(cast).rectangle((0, 0, round(1.1*unit), master.width), 0)
    cast = cast.filter(ImageFilter.GaussianBlur(.65*unit)).point(lambda v: v*62//100)
    page = stock or paper(size, Random(1927))
    dark = Image.new('RGBA', master.size, SHADE)
    dark.putalpha(cast)
    for layer in (dark, master):
        # premultiply, so a transparent pixel never tints an edge
        layer = layer.convert('RGBa')
        layer = well(layer, canvas, size, rest).convert('RGBA')
        page.paste(layer, mask=layer.getchannel('A'))
    page = page.filter(ImageFilter.UnsharpMask(radius=.8, percent=45, threshold=3))
    if muted:
        page = ImageOps.colorize(page.convert('L'), '#74654f', '#e0d6bd')
    return page


def etch(page, colours):
    """Nearest ink with a light diffusion: gradients stay smooth and edges stay clean."""
    w, h = page.size
    source = page.tobytes()
    out = bytearray(w*h)
    carry = [[0.]*3 for _ in range(w+2)]
    memo = {}
    for y in range(h):
        below = [[0.]*3 for _ in range(w+2)]
        step = -1 if y % 2 else 1
        for x in range(w)[::step]:
            at = 3*(y*w+x)
            rgb = [source[at+c]+carry[x+1][c] for c in range(3)]
            key = tuple(round(v) for v in rgb)
            if key not in memo:
                r, g, b = key
                # Slot zero is the sprite's transparency, not an ink.
                memo[key] = min(range(1, 256), key=lambda i: 3*(r-colours[i][0])**2+4*(g-colours[i][1])**2
                                + 2*(b-colours[i][2])**2)
            index = out[y*w+x] = memo[key]
            for c in range(3):
                error = max(-24, min(24, rgb[c]-colours[index][c]))/60
                carry[x+1+step][c] += 7*error
                below[x+1-step][c] += 3*error
                below[x+1][c] += 5*error
        carry = below
    return bytes(out)


def stamp(shots, res, bank, frame, size, pixels, colours):
    spec = seat(res, bank, frame)
    if spec is None:
        return pixels
    name, rect, muted = spec
    left, top, right, bottom = rect
    inside = right-left, bottom-top
    first = 6+3*SUBJECTS.index(name)
    a, b, c, d = seat(res, 0, first)[1] if bank == 0 else rect
    stock = paper(inside, Random(1927), BAIZE) if bank == 4 else None
    page = proof(shots[f'{name}-{CUTS[res]}'], CANVAS[CUTS[res]], inside, muted, (c-a, d-b), stock)
    target = Image.frombytes('L', size, pixels)
    if not target.crop(rect).getextrema()[0]:
        raise ValueError(f'Key would change mask: {res}/{bank}:{frame}')
    target.paste(Image.frombytes('L', inside, etch(page, colours)), rect)
    return target.tobytes()
