# SPDX-License-Identifier: GPL-3.0-or-later
"""Project each street cell into its module, then clip to the pack's own shapes."""
from PIL import Image

from . import layout
from ..vehicles import convert as street

# Split the vehicle atlas allocation only when both options are requested.
VEHICLE_INKS, INKS = street.INKS[:-64], street.INKS[-64:]
ACCENTS = list(range(32, 44))
# Bottle green and a dim, nearly neutral reflection. Without these small
# swatches the much larger river supplies the nearest dark trim and glass.
JOINERY = ((15, 43, 23), (40, 41, 40))
# A clear red brick ramp, light to dark. The trained inks alone come out a
# brown-red, so the redder brick would print browner than it is painted.
BRICK = ((206, 60, 42), (176, 34, 24), (144, 24, 18), (112, 19, 15), (82, 16, 13))
# Sawn timber in the sun and in the shade, and a cool ramp for broken stone and
# shop glass, with two blues for roof lights. The trained inks hold none of them:
# joists came out red, slate brown.
TIMBER = ((222, 160, 84), (184, 120, 50), (138, 84, 32), (90, 52, 18))
TAN = ((150, 98, 66), (106, 68, 48))
COOL = ((138, 150, 170), (104, 114, 132), (76, 84, 100), (50, 56, 70), (28, 32, 44))
BLUE = ((92, 146, 206), (30, 66, 122))
FIXED = BRICK + TIMBER + TAN + COOL + BLUE + JOINERY


def mask(shape):
    # The subset of formats::street_masks::Shape used by these modules.
    if shape == 'empty':
        return bytes(1024)
    if shape == 'full':
        return bytes([255]) * 1024
    if shape == 'upper':
        return bytes([255]) * 512 + bytes(512)
    if shape == 'left':
        return (bytes([255]) * 16 + bytes(16)) * 32
    if shape == 'right':
        return (bytes(16) + bytes([255]) * 16) * 32
    if shape == 'lower':
        return bytes(512) + bytes([255]) * 512
    diagonals = {'lower_left': (1, 32, 'b'), 'lower_right': (-1, 63, 'b'),
                 'over_left': (1, 32, 'a'), 'over_right': (-1, 63, 'a'),
                 'under_right': (-1, 31, 'b'), 'upper_right': (-1, 31, 'a')}
    if shape in diagonals:
        return mask('cut_{}_{}_{}'.format(*diagonals[shape]))
    kind, slope, offset, half = shape.split('_')
    if kind != 'cut' or half not in ('a', 'b'):
        raise ValueError(f'unsupported building mask {shape}')
    slope, offset = int(slope), int(offset)
    return bytes(255 if (2*y - slope*x < offset) != (half == 'b') else 0
                 for y in range(32) for x in range(32))


# Leave room above the ridge for the staggered gable join. The actual
# pitched silhouette comes from the render, not a filled stone corner.
NAVE = {1269: 'under_right', 1755: 'under_right', 1752: 'under_right', 1753: 'under_right',
        1275: 'full', 1756: 'full', 1757: 'full', 1759: 'full', 1754: 'full',
        1274: 'full', 1280: 'full', 1286: 'full', 1265: 'full', 1270: 'full'}


# Recess just the foot of the gable to the fence line. These three
# staggered cells form a single diagonal; the fourth is the small toe
# below it. The rear wall and roof still run the full repeat distance.
PLINTH = {1299: 'cut_1_32_a', 1305: 'cut_1_32_a', 1306: 'cut_1_32_a', 1310: 'empty'}

# Open up the hall brace (1985/1991), far guardrail and shelter cuts.
# These don't change any shared pavement or approach ground cells.
STATION = dict.fromkeys((1985, 1991, 1433, 1434, 1438, 1968, 1969, 1970, 2015,
                         3056, 3057, 3063, 3088, 3089, 3093), 'full')

# The skyline is not one straight diagonal. Keep the shape as an outer
# limit, then stencil the gaps between the flues from our own render.
TOWER = dict.fromkeys((2627, 2628, 2632, 2633, 2637, 2638, 2639), 'full')
# The two sets of pitched roof IDs meet at a valley. They need the
# same whole ridge, not two different diagonals across the slates.
RIDGE = dict.fromkeys((*range(2199, 2208), *range(2235, 2244)), 'full')
SILHOUETTE = {*range(2609, 2617), 2618, 2619, 2620, 2623,
              *RIDGE, 2213, 2249,
              # The civic parapet replaces a tall hip. Leave the sky open
              # above it, including on the six shared return cells.
              *(p for name in ('civic', 'corner') for p, _, y in layout.cells(name) if y < 112),
              *(p for name in ('rowhouse', 'works') for p, _, y in layout.cells(name) if y < 112),
              *(p for name in layout.MODULES if name.startswith('fence_') for p, _, _ in layout.cells(name)),
              *range(2625, 2631), *TOWER, *NAVE,
              # The church stands inside its fenced lot: all of its cells are
              # outlines, and the lawn and fence pieces show round them.
              *(piece for module in ('nave', 'steeple') for piece, _, _ in layout.MODULES[module]),
              # The torn walls of an open floor: the street shows between the stones.
              *(piece for module in layout.CUTS for piece, _, _ in layout.MODULES[module]),
              # The courtyard opens onto the walls already behind the gate.
              *(piece for piece, _, _ in layout.MODULES['gate']),
              # Railings and the ends of the glazed platform shelter.
              1433, 1434, 1436, 1437, 1438, 1443, 1968, 1969, 1970, 1976,
              2005, 2006, 2007, 2009, 2010, 2011, 2015,
              # The hall's back column and brace straddle the street kerb.
              1977, 1983, 1984, 1985, 1989, 1990, 1991, 1995,
              # The approach is an open span over the existing street.
              3056, 3057, 3063, 3071, *range(3075, 3086), 3088, 3089, 3093, 3102}


# The far fence return is drawn after the street furniture. Stop its
# apron at the kerb instead of painting over the foot of a hydrant.
FENCE = {389: 'cut_1_40_b'}


def floor_image(path, module):
    size = layout.WIDTH, layout.height(module)
    with Image.open(path) as raw:
        if raw.mode != 'RGBA' or raw.size != tuple(n * layout.SAMPLES for n in size):
            raise ValueError(f'expected a supersampled RGBA floor: {path}')
        # Filter whole walls before clipping so both sides of every join agree.
        return raw.resize(size, Image.Resampling.LANCZOS)


def pier_outline(module):
    """Keep only raised stone where the landing overlaps the road behind it."""
    u, v = layout.surfaces.corner(module[-1], 12, 12)
    centre = layout.height(module) - 80 + (u-v)/2
    for x in range(layout.WIDTH):
        dx = abs(x+.5-u-v)
        edge = layout.height(module)-80-min(x+.5, 191.5-x)/2
        yield min([edge] + [centre-z-h-(size-dx)/2
                            for _, size, z, h in layout.surfaces.PIER_COURSES if dx < size])


def clipped_cells(image, module, shapes):
    outline = list(pier_outline(module)) if module.startswith('pier_') else None
    for piece, x, y in layout.cells(module):
        box = x, y, x+32, y+32
        clip = mask(shapes[piece])
        if outline:
            clip = bytes(m if y+i//32+.5 >= outline[x+i%32] else 0 for i, m in enumerate(clip))
        alpha = image.crop(box).getchannel('A').tobytes()
        if piece in SILHOUETTE:
            clip = bytes(m if a >= 128 else 0 for m, a in zip(clip, alpha))
        elif any(m and a < 112 for m, a in zip(clip, alpha)):
            raise ValueError(f'{module} does not cover street piece {piece}')
        yield piece, box, clip


def facade_pieces(source, colours, shapes):
    # No new training samples: adding facades must not recolour any other
    # piece. Use the existing masonry palette and the fixed street accents.
    renders = list(layout.facade_renders())
    if any(source.glob('style-*.png')):
        # Preserve the first eight columns, including their record IDs.
        # A partial second kit would shift the style on borrowed cells.
        renders.extend(layout.style_renders())
    elif not any(source.glob('facade-*.png')):
        return
    yield from mapped_pieces(source, colours, shapes, renders, INKS + ACCENTS, 'facade')


def mapped_pieces(source, colours, shapes, renders, slots, family, modules=None):
    """Append whole renders without retraining the street palette."""
    palette = Image.new('P', (1, 1))
    palette.putpalette([c for i in slots for c in colours[i]])
    for name, module, variant in renders:
        path = source / f'{name}.png'
        if not path.is_file():
            raise ValueError(f'incomplete {family} kit: missing {path.name}; render the full building kit')
        image = floor_image(path, module)
        indexed = image.convert('RGB').quantize(palette=palette, dither=Image.Dither.NONE)
        indexed = indexed.point(slots + [0]*(256-len(slots)), 'L')
        # Several grids can share a crop of the same whole floor.
        cuts = {}
        for part in modules or (module,):
            for piece, box, clip in clipped_cells(image, part, shapes):
                key = box, clip
                if key not in cuts:
                    cuts[key] = bytes(i & m for i, m in zip(indexed.crop(box).tobytes(), clip))
                yield piece, variant, cuts[key]


def varied_lawn(source):
    # Older kits have only lawn.png. Never rotate a partial set of cuts.
    return all((source / f'lawn-v{i}.png').is_file() for i in range(1, layout.VARIED['lawn']))


def pieces(source, colours, shapes):
    width = layout.WIDTH
    varied = varied_lawn(source)
    # Keep the original four roofs in the training atlas. A previous kit
    # has none of the extra renders; a partial update would split shared caps.
    renders, roofs, interiors = [], [], []
    for row in layout.renders():
        _, module, variant = row
        if module in layout.CUTS and variant:
            interiors.append(row)
        elif module in layout.ROOFS and variant >= 4:
            roofs.append(row)
        elif varied or module != 'lawn' or not variant:
            renders.append(row)
    swatches = {}
    if any(source.glob('swatch-*.png')):
        for name, _, _ in layout.palette_renders():
            if not (source / f'{name}.png').is_file():
                raise ValueError(f'incomplete roof swatches: missing {name}.png')
            swatches[name.removeprefix('swatch-')] = name
    elif not any((source / f'{name}.png').is_file() for name, _, _ in roofs):
        roofs.clear()
    total = sum(layout.height(module) for _, module, _ in renders)
    atlas = Image.new('RGB', (width, total), (110, 110, 110))
    cells = []
    top = 0
    lawns, fences, walls = [], [], []
    for name, module, variant in renders:
        height = layout.height(module)
        image = floor_image(source / f'{swatches.get(name, name)}.png', module)
        if module in layout.FACADES:
            walls.append((top, height))
        if varied and module == 'lawn':
            lawns.append((top, height))
        if varied and module.startswith('fence_'):
            fences.append((top, height))
        for piece, box, clip in clipped_cells(image, module, shapes):
            tile = image.crop(box)
            x, y = box[0], box[1]+top
            atlas.paste(tile, (x, y), Image.frombytes('L', (32, 32), clip))
            cells.append((piece, variant, (x, y, x+32, y+32), clip))
        top += height
    if lawns:
        # Reserve eight of the existing inks so the rare cool greens are
        # never quantized to iron or asphalt. Only sample solid centres.
        turf = Image.new('RGB', (96, 32*len(lawns)))
        for i, (y, _) in enumerate(lawns):
            turf.paste(atlas.crop((64, y+80, 160, y+112)), (0, 32*i))
        street.quantize(turf, colours, INKS[-8:])
    masonry = INKS[:-8] if lawns else INKS
    indexed = street.quantize(atlas, colours, masonry[:-len(FIXED)])
    for slot, rgb in zip(masonry[-len(FIXED):], FIXED):
        colours[slot] = rgb
    # Use the same joinery for the base walls and their optional dressings.
    # Keep the full palette for the railings and stone on a fenced verge.
    for rows, slots in ((lawns, INKS[-8:]), (fences, INKS), (walls, masonry)):
        if not rows:
            continue
        palette = Image.new('P', (1, 1))
        palette.putpalette([c for slot in slots for c in colours[slot]])
        for y, height in rows:
            box = (0, y, width, y+height)
            tile = atlas.crop(box).quantize(palette=palette, dither=Image.Dither.NONE)
            indexed.paste(tile.point(slots + [0]*(256-len(slots)), 'L'), box)
    # Substitute the new art in place, not at the end: the order defines
    # the variant columns and the base masks for every later choice.
    changed = (row for row in renders if row[0] in swatches)
    replacements = {(p, v): pixels for p, v, pixels in
                    mapped_pieces(source, colours, shapes, changed, INKS, 'roof')}
    for piece, variant, box, visible in cells:
        pixels = replacements.get((piece, variant))
        if pixels is None:
            pixels = bytes(i & m for i, m in zip(indexed.crop(box).tobytes(), visible))
        yield piece, variant, pixels
    yield from mapped_pieces(source, colours, shapes, roofs, INKS, 'roof')
    # Older render folders have just the six plain floors. Keep their
    # palette and require complete sets once any furnishing is present.
    if any((source / f'{name}.png').is_file() for name, _, _ in interiors):
        yield from mapped_pieces(source, colours, shapes, interiors, INKS, 'interior')
    yield from independent_strips(source, colours, shapes)


def join_caps(data, whole):
    """Use one lighting pass across the flat roof and its raised copies."""
    # Embedded caps sit closer to the lamps. Where their masks overlap the
    # standalone roof, use its ink down to the top of the wall, never below.
    # The same screen coordinate in all three renders is the same roof point.
    tar = {}
    for piece, x, y in layout.cells('tar'):
        tar.setdefault((x, y), piece)
    for module in ('annex', 'mezzanine'):
        for piece, x, y in layout.cells(module):
            base = tar.get((x, y))
            if base is None:
                continue
            for src, dst in zip(whole[base], whole[piece], strict=True):
                for i in range(1024):
                    u = x + i % 32
                    if 2 * (y + i // 32) >= layout.HEIGHT + min(u, layout.WIDTH-u):
                        continue
                    ink = data[1028*src+i]
                    if ink and data[1028*dst+i]:
                        data[1028*dst+i] = ink


def clip_stacks(data, whole):
    """The broad base stack bounds the other silhouettes, including filtered edges."""
    cut = set()
    skyline = {piece for part in ('rowhouse', 'terrace', 'works')
               for piece, _, y in layout.cells(part) if y < 112}
    for piece in skyline.intersection(whole):
        start = 1028*piece
        base = data[start:start+1024]
        for record in whole[piece][1:]:
            offset = 1028*record
            for i, ink in enumerate(base):
                if not ink:
                    data[offset+i] = 0
                elif not data[offset+i]:
                    cut.add(piece)
    return cut


def roof_columns():
    """The pack stores eight pictures. Link them to all 48 wall choices."""
    from .styles import STYLES, roof_choice
    from .facades import SCHEMES
    for module in layout.ROOFS:
        for piece, _, _ in layout.cells(module):
            # Two sets of mansard cells trade places with the two pitched
            # grids. The later pair (2300 onward) stays mansard in both.
            paired = module == 'pitched' or (module == 'mansard' and piece < 2300)
            yield piece, [roof_choice(style, scheme, paired) if paired or module == 'mansard' else scheme
                          for style in STYLES for scheme in range(len(SCHEMES))]


def rail_end(deck, near):
    """Terminate the repeated deck across the track, keeping the column."""
    from PIL import ImageDraw
    image = deck.copy()
    draw = ImageDraw.Draw(image)
    if near:
        draw.polygon([(102, 144), (186, 102), (186, 0), (192, 0), (192, 320), (102, 320)], 0)
        # Riveted end plate seen from the approaching street.
        draw.polygon([(102, 144), (186, 102), (186, 168), (102, 210)], '#342f29')
        for z in (0, 4, 60, 65):
            draw.line((102, 144+z, 186, 102+z), '#776956', 2)
        for x in range(104, 186, 20):
            y = 195-x//2
            draw.line((x, y+5, x, y+59), '#594e42', 3)
            draw.line((x, y+5, x+18, y+50), '#231f1b', 2)
            draw.line((x, y+59, x+18, y-4), '#615547', 2)
        for x in range(106, 186, 8):
            y = 195-x//2
            for z in (8, 56):
                draw.point((x, y+z), '#aea28e')
    else:
        draw.polygon([(0, 0), (90, 0), (90, 54), (6, 96), (6, 320), (0, 320)], 0)
    return image


def independent_strips(source, colours, shapes):
    # The mixed kit borrows diagonal cuts from neighbouring modules.
    # Here the render itself defines the whole outline, including the
    # tips of the spire, cornices and open space under the ironwork.
    palette = Image.new('P', (1, 1))
    palette.putpalette([c for i in INKS for c in colours[i]])
    deck = floor_image(source / 'viaduct.png', 'viaduct')
    images = {'steeple': floor_image(source / 'steeple.png', 'steeple'),
              'viaduct': deck, 'approach': rail_end(deck, False), 'stop': rail_end(deck, True)}
    for name, image in images.items():
        indexed = image.convert('RGB').quantize(palette=palette, dither=Image.Dither.NONE)
        indexed = indexed.point(INKS + [0]*(256-len(INKS)), 'L')
        indexed.paste(0, (0, 0, *image.size), image.getchannel('A').point(lambda a: 255 if a < 128 else 0))
        for p, c, r in layout.SILHOUETTES[name]:
            x, y = 32*c, 32*r+16*(1-c%2)
            shapes[p] = 'full'
            yield p, 0, indexed.crop((x, y, x+32, y+32)).tobytes()


def replace(tiles, colours, source, shapes, damage_pngs=None, shopfront_pngs=None):
    shapes = {**shapes, **NAVE, **PLINTH, **STATION, **TOWER, **RIDGE, **FENCE}
    path = tiles / 'locations.tyl'
    data = bytearray(path.read_bytes())
    whole = {}

    def append_record(piece, pixels):
        extra = len(data)//1028
        start = 1028 * piece
        shapes[extra] = shapes[piece]
        data.extend(pixels + data[start+1024:start+1028])
        return extra

    def modules():
        yield from pieces(source, colours, shapes)
        if damage_pngs is not None:
            from . import damage_convert
            yield from damage_convert.pieces(damage_pngs, colours, shapes)
        # Keep all older record numbers stable, including the damage kit.
        yield from facade_pieces(source, colours, shapes)

    for piece, variant, pixels in modules():
        start = 1028 * piece
        if not variant:
            data[start:start+1024] = pixels
            continue
        # Append a fresh ID with the same mask and metadata. Each column
        # in the variant table must refer to the same render for every cell.
        whole.setdefault(piece, [piece]).append(append_record(piece, pixels))
    join_caps(data, whole)
    cut = clip_stacks(data, whole)

    # Append after every ordinary kit. The wall groups stay unchanged.
    table = tiles / 'shopfront-variants.tsv'
    if shopfront_pngs is None:
        table.unlink(missing_ok=True)
    else:
        if not any(source.glob('style-*.png')):
            raise ValueError('--shopfront-pngs requires the complete wall styles in --building-pngs')
        # Share only after palette mapping and clipping, across all grids,
        # trades and wall choices. Mixed mode splits conflicting install
        # stencils at load time, before applying them to shared pictures.
        shared = {}
        rows = []
        for render, trade in enumerate(layout.TRADES, 1):
            by_piece = {}
            for piece, column, pixels in mapped_pieces(shopfront_pngs, colours, shapes, layout.shop_renders(trade),
                                                       INKS + ACCENTS, 'shopfront', layout.SHOP_MODULES):
                picture = whole[piece][column]
                start = 1028 * picture
                if data[start:start+1024] != pixels:
                    key = shapes[piece], bytes(data[start+1024:start+1028]), pixels
                    if key not in shared:
                        shared[key] = append_record(piece, pixels)
                    picture = shared[key]
                by_piece.setdefault(piece, []).append(picture)
            # A missing row falls back to the ordinary wall. An entirely
            # unchanged trade must not name a render without any rows.
            changed = {p: ids for p, ids in by_piece.items() if ids != whole[p]}
            if changed:
                rows.append(f'category\t{trade}\t{render}\n')
            for piece, ids in changed.items():
                if len(ids) != len(whole[piece]):
                    raise ValueError(f'incomplete shopfront choices for {piece}')
                rows.append('\t'.join(map(str, ('shop', render, piece, *ids))) + '\n')
        table.write_text(''.join(rows), encoding='ascii')
    path.write_bytes(data)
    (tiles / 'street-masks.tsv').write_text(
        ''.join(f'{i}\t{shapes.get(i, "empty")}\n' for i in range(len(data)//1028)), encoding='ascii')
    # Open water may still shuffle individual cells. Never mix these
    # with whole-tile groups, even where the masks happen to match.
    groups = {}
    for piece, _, _ in layout.cells('water'):
        groups.setdefault(shapes[piece], []).append(piece)
    # Keep the legacy tile rows byte-for-byte for colour-only kits.
    walls = {p for m in layout.FACADES for p, _, _ in layout.cells(m)} if any(source.glob('style-*.png')) else set()
    caps = dict(roof_columns()) if walls and any(source.glob('swatch-*.png')) else {}
    with (tiles / 'street-variants.tsv').open('w', encoding='ascii') as out:
        for ids in groups.values():
            print(*ids, sep='\t', file=out)
        for piece, ids in whole.items():
            if piece in caps:
                print('cap', *(ids[v] for v in caps[piece]), sep='\t', file=out)
            else:
                kind = 'wall' if piece in walls else 'tile'
                print('cut\t' + kind if piece in cut else kind, *ids, sep='\t', file=out)
