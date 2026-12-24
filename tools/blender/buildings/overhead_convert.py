# SPDX-License-Identifier: GPL-3.0-or-later
"""Reduce the overhead renders to the pack's 20 px and 32 px tiles and one shared map palette."""
from PIL import Image

from . import overhead_layout as layout

# Slot 0 stays black: it is the colour key of overlay tiles and of the raised railway. Only the map tiles
# use map.pal, so they may take every other slot. A kit with the optional joined landmarks shares it.
INKS = list(range(1, 256))
SHARED = list(range(64, 192))


def read(source, name, size):
    path = source / name
    with Image.open(path) as raw:
        want = size * layout.SAMPLES
        if raw.mode != 'RGBA' or raw.size != (want, want):
            raise ValueError(f'expected a {want} px RGBA render: {path}')
        # The models stand on the printed pixel grid: average each cell, never its neighbours.
        return raw.resize((size, size), Image.Resampling.BOX)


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


def roof_key(n):
    """Pixels of a rooftop piece that an overlay colour replaces (the land use of the tile)."""
    size = layout.ROOF_SIZE
    if n in layout.LAWNS:
        return octagon(size, 6.5)
    if n in layout.ROOF_KEYS:
        return region(size, lambda x, y: layout.keyed(layout.ROOF_KEYS[n], x, y))
    if 57 <= n < layout.ROOFS and n not in layout.RAIL_ROOFS:
        return region(size, lambda x, y: 2 <= x < 18 and 2 <= y < 18)
    return bytes(size * size)


def plots_key(size):
    """An ordinary block's eight plots (`layout.court_plots`): each plot takes the overlay colour, the centre court,
    the rim and a one-pixel line of ground between neighbouring plots stay as drawn, like the original's 3 x 3
    pattern of lots (feedback 2026-12-22: one flat colour square read as a different picture)."""
    holes = set()
    for px, py in layout.court_plots():
        for y in range(py + (py > 4), py + 8):
            for x in range(px + (px > 4), px + 8):
                holes.add((x, y))
    return region(size, lambda x, y: (x, y) in holes)


def plan_key(n):
    if n in layout.COURTS:
        return plots_key(layout.PLAN_SIZE)
    return region(layout.PLAN_SIZE, lambda x, y: layout.keyed(layout.PLAN_KEYS.get(n, ()), x, y))


def picture_block(source, n):
    """The framed mount of a civic block with its own model laid on top, and the bare card around it."""
    name = layout.plan_name(n)
    base = read(source, name, layout.PLAN_SIZE)
    mark = source / f'mark-plan-{layout.PICTURES[n]}.png'
    if not mark.is_file():
        return base, plan_key(n)        # an older kit draws the picture into the block
    from ..vehicles.map_symbols import cutout, outlined
    model = outlined(cutout(mark, layout.PLAN_SIZE))
    base.alpha_composite(model)
    solid_model = model.getchannel('A').tobytes()
    card = region(layout.PLAN_SIZE, lambda x, y: 4 <= x < 28 and 4 <= y < 28)
    return base, bytes(k and not a for k, a in zip(card, solid_model))


def pieces(source):
    """Every picture as (kind, number, RGB image, transparent mask, keyed mask)."""
    for n in range(layout.ROOFS):
        image = read(source, layout.roof_name(n), layout.ROOF_SIZE)
        yield 'roof', n, image, solid(image, layout.roof_name(n), n in layout.RAIL_ROOFS), roof_key(n)
    # Older kits have only the numbered base set. Opt in per complete row.
    for base, numbers in layout.VARIANTS.items():
        if not all((source / layout.roof_name(n)).is_file() for n in numbers):
            continue
        for n in numbers:
            image = read(source, layout.roof_name(n), layout.ROOF_SIZE)
            yield 'roof', n, image, solid(image, layout.roof_name(n), False), roof_key(base)
    for n in range(layout.BORDERS):
        image = read(source, layout.border_name(n), layout.ROOF_SIZE)
        yield 'border', n, image, solid(image, layout.border_name(n), False), bytes(layout.ROOF_SIZE ** 2)
    for n in range(layout.PLAN):
        if n in layout.PICTURES:
            image, key = picture_block(source, n)
        else:
            image, key = read(source, layout.plan_name(n), layout.PLAN_SIZE), plan_key(n)
        # Block 61 is only the raised line. The clear sides print black, as the bank has no mask.
        yield 'plan', n, image, solid(image, layout.plan_name(n), n == 61), key
    for n in range(layout.LOWBORDERS):
        image = read(source, layout.lowborder_name(n), layout.PLAN_SIZE)
        yield 'low', n, image, solid(image, layout.lowborder_name(n), False), bytes(layout.PLAN_SIZE ** 2)


def ramp(images, count):
    """Shared inks. A colour counts by the root of its area, so a red parapet is not lost to the roads."""
    tally = {}
    for image in images:
        for n, (r, g, b, a) in image.convert('RGBA').getcolors(1 << 16):
            if a >= 128:
                cell = tuple(v // 4 * 4 + 2 for v in (r, g, b))
                tally[cell] = tally.get(cell, 0) + n
    pixels = [c for c in sorted(tally) for _ in range(max(1, round(tally[c] ** .5)))]
    strip = Image.new('RGB', (len(pixels), 1))
    strip.putdata(pixels)
    cut = strip.quantize(colors=count, method=Image.Quantize.MEDIANCUT, kmeans=1)
    values = cut.getpalette()[:3 * count]
    found = [tuple(values[i:i+3]) for i in range(0, len(values), 3)]
    return found + [found[-1]] * (count - len(found))


def quantize(everything, colours, inks):
    """Nearest colour only, never diffuse a light pixel into adjacent tiles."""
    found = ramp([image for _, _, image, _, _ in everything], len(inks))
    palette = Image.new('P', (1, 1))
    palette.putpalette([v for c in found for v in c])
    for slot, colour in zip(inks, found):
        colours[slot] = colour
    slots = inks + [inks[0]] * (256 - len(inks))
    return [image.convert('RGB').quantize(palette=palette, dither=Image.Dither.NONE).point(slots, 'L').tobytes()
            for _, _, image, _, _ in everything]


def slots(source):
    return SHARED if any(source.glob('landmark-*.png')) else INKS


def tiles(source, colours):
    """(kind, number, plain pixels, overlay pixels) for each piece; `colours` receives the palette."""
    everything = list(pieces(source))
    out = []
    for (kind, n, image, hole, key), plain in zip(everything, quantize(everything, colours, slots(source))):
        plain = bytes(0 if h else p for h, p in zip(hole, plain))
        over = bytes(0 if k else p for k, p in zip(key, plain))
        out.append((kind, n, plain, over))
    return out


def courts(tiles_dir, colours, source):
    """Alternate inner courts. Never train on them or change the base palette."""
    bank = tiles_dir / 'plan-courts.tyl'
    if not any(source.glob('court-*.png')):
        bank.unlink(missing_ok=True)
        return
    palette = Image.new('P', (1, 1))
    inks = slots(source)
    order = (inks * 4)[:256]
    palette.putpalette([channel for slot in order for channel in colours[slot]])
    data = bytearray()
    for n in layout.COURTS:
        for v in range(1, 4):
            name = f'court-{n:02d}-{v}.png'
            image = read(source, name, layout.PLAN_SIZE)
            solid(image, name, False)
            inner = image.crop((4, 4, 28, 28)).convert('RGB')
            indices = inner.quantize(palette=palette, dither=Image.Dither.NONE)
            data.extend(indices.point(order, 'L').tobytes())
    bank.write_bytes(data)


# Pieces 8 to 12 of the border bank, which the rooftop view never asks for (rooftop.rs: border_piece): bare paving cut by
# a road on two sides, its dark kerbs and the worn joint in the middle, as (kerbs, joint) boxes of x0, y0, x1, y1.
CUTS = {8: (((5, 0, 20, 1), (5, 19, 20, 20)), (11, 9, 20, 11)), 9: (((0, 0, 15, 1), (0, 19, 15, 20)), (0, 9, 9, 11)),
        10: (((0, 5, 1, 20), (19, 5, 20, 20)), (9, 11, 11, 20)), 11: (((0, 0, 1, 15), (19, 0, 20, 15)), (9, 0, 11, 9)),
        12: ((), None)}


def road_cuts(path, colours):
    """Lay them with the paving of our own border piece 0, which fills its right-hand side."""
    size = layout.ROOF_SIZE
    data = bytearray(path.read_bytes())
    paving = [[data[4 + size*y + x] for x in range(size - 5, size - 1)] for y in range(size)]
    kerb, joint = (min(INKS, key=lambda i: sum((a - b)**2 for a, b in zip(colours[i], rgb)))
                   for rgb in ((34, 26, 20), (150, 92, 60)))
    for piece, (kerbs, middle) in CUTS.items():
        start = 4 + size*size*piece
        for y in range(size):
            for x in range(size):
                # Shift each strip of the paving, or its few columns would read as stripes.
                ink = paving[(y + 7*(x//4) + 3*piece) % size][x % 4 if x//4 % 2 else 3 - x % 4]
                for box, colour in (*((k, kerb) for k in kerbs), *(((middle, joint),) if middle else ())):
                    if box[0] <= x < box[2] and box[1] <= y < box[3]:
                        ink = colour
                data[start + size*y + x] = ink
    path.write_bytes(data)


def replace(tiles_dir, colours, source):
    """Overwrite the generated pieces in the map files and fill `colours` with the map palette."""
    new = tiles(source, colours)
    courts(tiles_dir, colours, source)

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
    roofs = {n for kind, n, _, _ in new if kind == 'roof'}
    rows = [(base, *ids) for base, ids in layout.VARIANTS.items() if roofs.issuperset(ids)]
    if rows:
        with (tiles_dir / 'roof-variants.tsv').open('w', encoding='ascii') as out:
            for row in rows:
                print(*row, sep='\t', file=out)
    patch('medborders.tyl', layout.ROOF_SIZE, 4, 'border', layout.BORDERS, lambda n, p, o: ((n, p),))
    road_cuts(tiles_dir / 'medborders.tyl', colours)
    patch('maptiles.tyl', layout.PLAN_SIZE, 0, 'plan', layout.PLAN, lambda n, p, o: ((n, p),))
    patch('EcoOverlay.tyl', layout.PLAN_SIZE, 0, 'plan', layout.PLAN, lambda n, p, o: ((n, o),))
    patch('lowborders.tyl', layout.PLAN_SIZE, 4, 'low', layout.LOWBORDERS, lambda n, p, o: ((n, p),))
