# SPDX-License-Identifier: GPL-3.0-or-later
"""Reduce the overhead renders to the pack's 20 px and 32 px tiles and one shared map palette."""
from PIL import Image

from . import overhead_layout as layout

# Own 128 slots of the map palette (map.pal). Slot 0 stays black: it is the colour key of overlay tiles
# and of the raised railway. The remaining slots keep the pack's panel colours.
INKS = list(range(64, 192))


def read(source, name, size):
    path = source / name
    with Image.open(path) as raw:
        want = size * layout.SAMPLES
        if raw.mode != 'RGBA' or raw.size != (want, want):
            raise ValueError(f'expected a {want} px RGBA render: {path}')
        return raw.resize((size, size), Image.Resampling.LANCZOS)


def solid(image, name, transparent):
    """Split a render into RGB and a transparency mask; only the raised railway may have holes."""
    alpha = image.getchannel('A').tobytes()
    if transparent:
        return bytes(a < 128 for a in alpha)
    if min(alpha) < 224:
        raise ValueError(f'{name} has holes: every overhead piece must cover its whole tile')
    return bytes(len(alpha))


def region(size, test):
    return bytes(1 if test(x, y) else 0 for y in range(size) for x in range(size))


def octagon(size, radius):
    c = (size - 1) / 2
    return region(size, lambda x, y: max(abs(x - c), abs(y - c)) <= radius and abs(x - c) + abs(y - c) <= radius * 1.5)


def inset(size, margin):
    return region(size, lambda x, y: margin <= x < size - margin and margin <= y < size - margin)


def roof_key(n):
    """Pixels of a rooftop piece that an overlay colour replaces (the land use of the tile)."""
    size = layout.ROOF_SIZE
    if n in layout.QUADS:
        paved = layout.QUADS[n].split()
        return region(size, lambda x, y: ('t' if y < size // 2 else 'b') + ('l' if x < size // 2 else 'r') not in paved)
    if n == 19:
        return inset(size, 0)
    if n in layout.LAWNS:
        return octagon(size, 6.5)
    if 57 <= n < layout.ROOFS and n not in layout.RAIL_ROOFS:
        return inset(size, 2)
    return bytes(size * size)


def plan_key(n):
    size = layout.PLAN_SIZE
    return inset(size, 3 if n not in (5, 25, 26, 27, 28, 29, 30, 31, 32, 33) and n < 62 else 5) if n in layout.PLAN_BLOCKS else bytes(size * size)


def pieces(source):
    """Every picture as (kind, number, RGB image, transparent mask, keyed mask)."""
    for n in range(layout.ROOFS):
        image = read(source, layout.roof_name(n), layout.ROOF_SIZE)
        yield 'roof', n, image, solid(image, layout.roof_name(n), n in layout.RAIL_ROOFS), roof_key(n)
    for n in range(layout.BORDERS):
        image = read(source, layout.border_name(n), layout.ROOF_SIZE)
        yield 'border', n, image, solid(image, layout.border_name(n), False), bytes(layout.ROOF_SIZE ** 2)
    for n in range(layout.PLAN):
        image = read(source, layout.plan_name(n), layout.PLAN_SIZE)
        yield 'plan', n, image, solid(image, layout.plan_name(n), False), plan_key(n)
    for n in range(layout.LOWBORDERS):
        image = read(source, layout.lowborder_name(n), layout.PLAN_SIZE)
        yield 'low', n, image, solid(image, layout.lowborder_name(n), False), bytes(layout.PLAN_SIZE ** 2)


def quantize(everything, colours):
    """One median-cut palette for all the pictures, written into this pack's map palette."""
    height = sum(image.height for _, _, image, _, _ in everything)
    atlas = Image.new('RGB', (layout.PLAN_SIZE, height), (110, 110, 110))
    boxes, top = [], 0
    for _, _, image, _, _ in everything:
        atlas.paste(image.convert('RGB'), (0, top))
        boxes.append((0, top, image.width, top + image.height))
        top += image.height
    indexed = atlas.quantize(colors=len(INKS), method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE)
    palette = indexed.getpalette()
    for n, slot in enumerate(INKS):
        if 3 * n < len(palette):
            colours[slot] = tuple(palette[n * 3:n * 3 + 3])
    indexed = indexed.point(INKS + [0] * (256 - len(INKS)), 'L')
    return [indexed.crop(box).tobytes() for box in boxes]


def tiles(source, colours):
    """(kind, number, plain pixels, overlay pixels) for each piece; `colours` receives the palette."""
    everything = list(pieces(source))
    out = []
    for (kind, n, image, hole, key), plain in zip(everything, quantize(everything, colours)):
        plain = bytes(0 if h else p for h, p in zip(hole, plain))
        over = bytes(0 if k else p for k, p in zip(key, plain))
        out.append((kind, n, plain, over))
    return out


def replace(tiles_dir, colours, source):
    """Overwrite the generated pieces in the map files and fill `colours` with the map palette."""
    new = tiles(source, colours)

    def patch(name, size, header, kind, count, pick):
        path = tiles_dir / name
        data = bytearray(path.read_bytes())
        step = size * size
        for k, n, plain, over in new:
            if k != kind:
                continue
            for index, pixels in pick(n, plain, over):
                start = header + step * index
                data[start:start + step] = pixels
        path.write_bytes(data)

    patch('mediumroofs.tyl', layout.ROOF_SIZE, 0, 'roof', layout.ROOFS, lambda n, p, o: ((2 * n, p), (2 * n + 1, o)))
    patch('medborders.tyl', layout.ROOF_SIZE, 4, 'border', layout.BORDERS, lambda n, p, o: ((n, p),))
    patch('maptiles.tyl', layout.PLAN_SIZE, 0, 'plan', layout.PLAN, lambda n, p, o: ((n, p),))
    patch('EcoOverlay.tyl', layout.PLAN_SIZE, 0, 'plan', layout.PLAN, lambda n, p, o: ((n, o),))
    patch('lowborders.tyl', layout.PLAN_SIZE, 4, 'low', layout.LOWBORDERS, lambda n, p, o: ((n, p),))
