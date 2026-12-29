# SPDX-License-Identifier: GPL-3.0-or-later
"""Clean edges for sprites that have no partial transparency.

A pack sprite is a palette picture with one see-through index, so a pixel is either there or not. Cut a round
key at half coverage and its rim turns into stairs; smooth it against the wrong colour and it gets a halo. So
the edge is mixed here, at build time, with the colour the sprite lies on in the book:

* `key` turns a picture with soft alpha into a sprite. A pixel that is covered by a fifth or more stays, mixed
  with the ground in proportion.
* `finish` runs last, on every packed frame. It finds the discs by their shape, takes their picture as it is
  and draws the rim again from the circle itself, eight samples to a pixel each way.

`ground` is measured from frames of the game (the median of the two pixels round each sprite). A sprite without
one, because it lies on changing pictures, keeps a plain cut: a wrong ground is worse than none.
"""
from collections import deque
from contextlib import contextmanager

import numpy as np
from PIL import Image, ImageChops, ImageFilter

import catalog
import layout

SS = 8
FLOOR = .2      # the least coverage that still prints, on a known ground

CARD, PAGE, LEAF, RAIL, HEAD = (238, 232, 201), (233, 226, 200), (222, 217, 190), (231, 218, 186), (207, 200, 177)
BOARD, CUP, COAT, COVER, NEWS = (238, 230, 206), (189, 185, 174), (118, 104, 90), (79, 32, 28), (214, 211, 202)
GROUNDS = {
    0: {**dict.fromkeys(range(35, 41), HEAD), 99: RAIL, 100: RAIL},
    1: {2: PAGE, 3: LEAF, 4: LEAF, **dict.fromkeys(range(30, 43), CUP), **dict.fromkeys(range(67, 80), COAT)},
    2: {121: COVER, 122: COVER},
    3: {2: LEAF, 3: LEAF},
    5: dict.fromkeys(range(150, 154), BOARD),
    7: dict.fromkeys((*range(15), *range(25, 34), *range(47, 53), *range(54, 65), *range(93, 96), *range(97, 113)), CARD),
    8: {2: PAGE},
    9: dict.fromkeys((*range(22, 37), *range(40, 45)), PAGE),
    10: {0: PAGE},
    13: {17: CARD},
    18: dict.fromkeys(range(1, 21, 3), NEWS),
    16: {**dict.fromkeys(range(7), RAIL), **dict.fromkeys(range(7, 13), LEAF)},
    26: dict.fromkeys(range(240, 247), BOARD),
}
_ground = None


def ground(res, file, index):
    return GROUNDS.get(file, {}).get(layout.index_800(res, file, index))


@contextmanager
def on(colour):
    """Everything keyed inside lies on `colour`."""
    global _ground
    saved, _ground = _ground, colour
    try:
        yield
    finally:
        _ground = saved


def key(image, colour=None):
    """A one-bit sprite from soft alpha."""
    colour = colour or _ground
    data = np.asarray(image, np.float32)
    rgb, a = data[..., :3], data[..., 3]/255
    if colour is None:
        cover = a >= .5
    else:
        cover = a >= FLOOR
        rgb = rgb*a[..., None]+np.array(colour, np.float32)*(1-a[..., None])
    return Image.fromarray(np.dstack([np.clip(np.round(rgb*cover[..., None]), 0, 255), cover*255]).astype(np.uint8), 'RGBA')


def disc(size, inset=0.):
    """Smooth coverage of the ellipse that fills `size`, `inset` pixels in."""
    w, h = size
    y, x = (np.mgrid[:h*SS, :w*SS]+.5)/SS
    inside = ((x-w/2)/max(.1, w/2-inset))**2+((y-h/2)/max(.1, h/2-inset))**2 <= 1
    return Image.fromarray(np.uint8(np.round(inside.reshape(h, SS, w, SS).mean((1, 3))*255)))


def inlay(page, under, ring=None):
    """A round picture let into one that is printed already: soft at the edge, with a fine line round it."""
    size = page.size
    out = Image.composite(page.convert('RGB'), under, disc(size))
    if ring:
        line = ImageChops.subtract(disc(size), disc(size, 1.1))
        out.paste(ring, mask=line)
    return out


# --- the rims of the round keys ----------------------------------------------------------------------------------

# (width in pixels of the large book, colour towards the light, colour away from it), from the outside in.
RIMS = {
    'key': (((1.0, '#6b6350', '#3a342a'), (1.3, '#fff6cd', '#a39468'), (.8, '#75684f', '#40352a')),
            ((1.0, '#a11513', '#8a100e'), (1.4, '#f2492c', '#cb2412'), (.8, '#6a1610', '#4a0e0a')),
            ((1.0, '#a59a80', '#8d8269'), (1.3, '#f1ead0', '#c9bd9c'), (.8, '#b3a88d', '#9c9178'))),
    'blank': (((1.0, '#8f856c', '#5e5544'), (1.3, '#f8f0d4', '#b5a883')),)*3,
    'steel': (((1.0, '#4a443c', '#2c2824'), (1.4, '#f0ead8', '#a59c86'), (.8, '#4a443c', '#2c2824')),
              ((1.0, '#c41a10', '#a5140c'), (1.4, '#f64a30', '#d8200f'), (.8, '#6a1610', '#3a100c')),
              ((1.0, '#a0947c', '#8d806a'), (1.4, '#ece5d0', '#c2b79c'), (.8, '#a99d84', '#988c74'))),
    'brass': (((.8, '#8a7146', '#5e4a2a'), (2.2, '#f2e0a8', '#9a7c48'), (.8, '#5a2a1c', '#33120e')),)*3,
    'chosen': (((2.2, '#d0281c', '#a5140c'),),)*3,       # the newspaper's seal in use
    'dial': (((1.9, '#664b3b', '#3a2822'),),)*3,       # the bezel of a gauge, for a dial 42 pixels across
    'plain': ((), (), ()),      # a knob with a rim of its own: only the edge
}


def _rounds():
    """(file, 800 index) -> (rim, state) of everything that may be a disc."""
    found = {}
    for file, entries in catalog.L.items():
        if file == 18:
            continue            # the newspaper's seals are printed on the page; only the chosen one gets a rim
        for index, entry in entries.items():
            if entry[0] == 'round':
                found[file, index] = ('key', 'npb'.index(entry[2])) if entry[1] else ('blank', 0)
            elif entry[0] == 'number':
                found[file, index] = 'brass', 0
            elif entry[0] in ('pie', 'close'):
                found[file, index] = 'key' if entry[0] == 'close' else 'dial', 0
            elif entry[0] == 'tender' and entry[1] == 'knob':
                found[file, index] = 'plain', 0
            elif entry[0] == 'resource':
                found[file, index] = ('key', 'npb'.index(entry[2])) if entry[1] else ('blank', 0)
    found.update({(7, i): ('steel', state) for state, frames in enumerate(((0, 4, 55), (5, 9, 54), (10, 14))) for i in frames})
    found.update({(9, 40): ('key', 0), (9, 41): ('key', 1), (9, 42): ('key', 0), (22, 28): ('key', 0), (22, 29): ('key', 0),
                  (22, 30): ('key', 1), (22, 31): ('key', 1), (16, 0): ('key', 0),
                  **{(18, i): ('chosen', 0) for i in range(1, 21, 3)}})
    return found


ROUND = _rounds()


def _hex(colour):
    return np.array([int(colour[i:i+2], 16) for i in (1, 3, 5)], np.float32)


def coin(picture, box, rim, colour, scale=1.):
    """`picture` (height, width, RGB) cut to the disc in `box` and given its rim. Returns the pixels and their coverage."""
    left, top, right, bottom = box
    w, h = right-left, bottom-top
    y, x = (np.mgrid[:h*SS, :w*SS]+.5)/SS
    u, v = (x-w/2)/(w/2), (y-h/2)/(h/2)
    out = np.hypot(u, v)
    depth = (1-out)*min(w, h)/2
    # the light comes from the upper left and turns smoothly round the rim
    lit = np.clip(.5-.8*(u+v)*.7071/np.maximum(out, 1e-3), 0, 1)[..., None]
    fine = picture[top:bottom, left:right].repeat(SS, 0).repeat(SS, 1).astype(np.float32)
    start = 0.
    for width, light, dark in rim:
        band = (depth >= start) & (depth < start+width*scale)
        fine[band] = (_hex(dark)+(_hex(light)-_hex(dark))*lit)[band]
        start += width*scale
    inside = (depth >= 0)[..., None]
    cover = inside.reshape(h, SS, w, SS).mean((1, 3))
    total = (fine*inside).reshape(h, SS, w, SS, 3).sum((1, 3))/SS**2
    if colour is None:
        total /= np.maximum(cover, 1e-6)[..., None]
    else:
        total += np.array(colour, np.float32)*(1-cover)[..., None]
    return total, cover


def badge(n, size, colour):
    """The hood count: an ivory figure on a leather disc in a brass ring, drawn whole at the size it prints."""
    import figures
    import kit
    w, h = size
    face = kit.leather(w, h, 7102+n, (122, 37, 30), (43, 20, 15))
    face = np.asarray(face, np.float32)*(255 if face.max() <= 1 else 1)
    total, cover = coin(face, (0, 0, w, h), RIMS['brass'][0], colour, min(w, h)/33)
    # As tall as half the disc, with as much room above as below.
    tall = round(.52*h)
    tall += (h-tall) % 2
    mark = figures.centred(str(n), round(.62*w), tall, size, True)
    for shape, tone in ((mark.filter(ImageFilter.MaxFilter(3)), kit.INK), (mark, kit.IVORY)):
        a = np.asarray(shape, np.float32)[..., None]/255
        total = total*(1-a)+np.array(tone, np.float32)*a
    return total, cover


def _parts(mask):
    """Bounding boxes of the separate shapes in a mask that fill it as a disc does."""
    h, w = mask.shape
    seen = np.zeros_like(mask)
    for y0, x0 in zip(*mask.nonzero()):
        if seen[y0, x0]:
            continue
        queue, cells = deque([(y0, x0)]), []
        seen[y0, x0] = True
        while queue:
            y, x = queue.popleft()
            cells.append((y, x))
            for j, i in ((y-1, x), (y+1, x), (y, x-1), (y, x+1)):
                if 0 <= j < h and 0 <= i < w and mask[j, i] and not seen[j, i]:
                    seen[j, i] = True
                    queue.append((j, i))
        ys, xs = [c[0] for c in cells], [c[1] for c in cells]
        box = min(xs), min(ys), max(xs)+1, max(ys)+1
        bw, bh = box[2]-box[0], box[3]-box[1]
        if min(bw, bh) >= 12 and abs(bw-bh) <= 2 and .72 < len(cells)/(bw*bh) < .87:
            yield box


def finish(res, file, index, size, pixels, colours):
    """Draw the edge of every disc in a packed frame again. Anything else is returned as it came."""
    spec = ROUND.get((file, layout.index_800(res, file, index)))
    if spec is None:
        return pixels
    w, h = size
    flat = np.frombuffer(bytes(pixels), np.uint8).reshape(h, w).copy()
    table = np.array(colours, np.float32)
    colour = ground(res, file, index)
    rim = RIMS[spec[0]][spec[1]]
    boxes = list(_parts(flat > 0))
    # The see-through index has no colour of its own. Let the picture run out over it before the edge is cut.
    paint, known = table[flat], flat > 0
    for _ in range(3 if boxes else 0):
        near = [np.roll(np.roll(np.pad(paint*known[..., None], ((1, 1), (1, 1), (0, 0))), dy, 0), dx, 1)[1:-1, 1:-1] for dy, dx in ((1, 0), (-1, 0), (0, 1), (0, -1))]
        count = sum(np.roll(np.roll(np.pad(known.astype(np.float32), 1), dy, 0), dx, 1)[1:-1, 1:-1] for dy, dx in ((1, 0), (-1, 0), (0, 1), (0, -1)))
        new = ~known & (count > 0)
        paint[new] = (sum(near)/np.maximum(count, 1)[..., None])[new]
        known = known | new
    for box in boxes:
        left, top, right, bottom = box
        scale = (right-left)/42 if spec[0] == 'dial' else .85 if res == '640' else 1.
        number = file == 7 and 103 <= index <= 112
        if number:
            # Independent mode has cut this frame to its button's size by now. Never print a figure that was shrunk.
            total, cover = badge(index-102, (right-left, bottom-top), colour)
        else:
            total, cover = coin(paint, box, rim, colour, scale)
        here = flat[top:bottom, left:right]
        # Only the rim and the edge are printed anew: the picture inside keeps its own dots.
        y, x = np.mgrid[:bottom-top, :right-left]+.5
        depth = (1-np.hypot((x-(right-left)/2)/((right-left)/2), (y-(bottom-top)/2)/((bottom-top)/2)))*min(right-left, bottom-top)/2
        redo = (depth < sum(v[0] for v in rim)*scale+.8) | number
        ask = total[redo]
        gap = ((ask[:, None]-table[None, 1:])**2*np.array((3, 4, 2), np.float32)).sum(-1)
        here[redo] = 1+gap.argmin(1)
        here[cover < (.5 if colour is None else FLOOR)] = 0
    return flat.tobytes()
