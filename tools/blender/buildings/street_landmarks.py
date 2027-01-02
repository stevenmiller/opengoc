# SPDX-License-Identifier: GPL-3.0-or-later
"""Independent street architecture. Pixel dimensions use the staggered 96-unit lot.

Use the kit's rendered stone wings, add the public entrances and skyline at
native resolution, and build two commercial stacks in the same projection.
"""
from random import Random

from PIL import Image, ImageChops, ImageDraw

from . import layout

# Municipal id -> linked wing record, crown, metalwork, entrance width.
# The terminal has its own complete deck, hall and stairs. Works and
# waterworks share part 25 with ordinary industrial blocks.
CIVIC = {
    0: (10, 'clock', '#427065', 42),
    1: (16, 'dome', '#59796b', 74),
    2: (31, 'monitor', '#745136', 54),
    3: (15, 'steps', '#59616a', 34),
    4: (3, 'watch', '#9a3824', 68),
    5: (14, 'cross', '#a33321', 52),
    6: (32, 'pyramid', '#496567', 64),
    7: (11, 'beacon', '#27456a', 38),
    8: (None, 'stacks', '#743624', 60),
    9: (33, 'glass', '#558493', 48),
    11: (8, 'bell', '#864229', 36),
    12: (34, 'gable', '#344b65', 58),
    13: (None, 'tank', '#41636a', 46),
}
DARK, SLATE, STONE, LIGHT, GOLD = '#241f1a', '#45494c', '#a59680', '#e3d3b6', '#e9ab46'


def shade(colour, factor):
    return tuple(min(255, round(int(colour[i:i+2], 16)*factor)) for i in (1, 3, 5))


def block(draw, x, y, r, height, colour, cap=STONE):
    """Square in plan, with y at the centre of the bottom diamond."""
    t = y-height
    draw.polygon([(x-r, t), (x, t+r//2), (x, y+r//2), (x-r, y)], colour)
    draw.polygon([(x+r, t), (x, t+r//2), (x, y+r//2), (x+r, y)], shade(colour, .69))
    draw.polygon([(x-r, t), (x, t+r//2), (x+r, t), (x, t-r//2)], cap, DARK)


def hip(draw, x, y, r, rise, colour):
    for sign in (-1, 1):
        edge = x+sign*r
        draw.polygon([(edge, y), (x, y+r//2), (x, y-rise)],
                     shade(colour, 1 if sign < 0 else .63), DARK)
        for i in range(8, r, 8):
            draw.line((x, y-rise, x+sign*i, y+(r-i)//2), shade(colour, 1.2 if sign < 0 else .8))
    draw.line((x-r, y, x, y-rise, x+r, y), LIGHT)


def crown(draw, kind, y, metal):
    x = 96
    if kind in ('clock', 'watch', 'bell', 'beacon'):
        r, h, rise = {'clock': (29, 59, 35), 'watch': (23, 88, 13),
                      'bell': (17, 34, 28), 'beacon': (32, 31, 8)}[kind]
        block(draw, x, y, r, h, STONE)
        for z in (0, h-5, h):
            block(draw, x, y-z, r+3, 3, LIGHT, metal)
        for sign in (-1, 1):
            for i in range(6, r-2, 6):
                a, b = x+sign*i, y+(r-i)//2
                draw.line((a, b-h+9, a, b-5), DARK, 3)
            if kind == 'clock':
                a, b = x+sign*14, y-h+27
                draw.ellipse((a-10, b-12, a+10, b+12), LIGHT, DARK, 2)
                draw.line((a, b-8, a, b, a+5, b+2), DARK, 2)
        hip(draw, x, y-h-3, r+5, rise, metal)
        if kind == 'beacon':
            draw.line((x, y-h, x, y-93), DARK, 2)
            draw.polygon([(x, y-94), (x+24, y-89), (x+20, y-77), (x, y-81)], metal, DARK)
            draw.ellipse((x-5, y-56, x+5, y-46), GOLD, DARK)
    elif kind == 'dome':
        block(draw, x, y, 49, 14, STONE)
        draw.ellipse((48, y-38, 144, y+4), metal, DARK)
        draw.pieslice((48, y-67, 144, y+29), 180, 360, metal)
        for r in range(8, 49, 8):
            draw.arc((x-r, y-67, x+r, y+29), 180, 360, shade(metal, 1.5))
        block(draw, x, y-64, 10, 11, GOLD)
        hip(draw, x, y-75, 12, 12, metal)
    elif kind in ('stacks', 'tank'):
        if kind == 'tank':
            for i in (-23, 23):
                draw.line((x+i, y, x+i, y-49), DARK, 4)
                draw.line((x+i, y, x-i, y-40), SLATE, 3)
            draw.rectangle((66, y-79, 126, y-38), metal, DARK)
            for j in (38, 50, 73, 79):
                draw.ellipse((66, y-j-10, 126, y-j+8), metal, DARK)
            hip(draw, x, y-80, 33, 16, SLATE)
        else:
            for i, h in ((-22, 108), (20, 80)):
                block(draw, x+i, y, 14, h, metal, DARK)
                for z in (h, h-14):
                    block(draw, x+i, y-z, 16, 4, LIGHT, DARK)
    elif kind in ('steps', 'cross'):
        for i in range(3):
            block(draw, x, y-14*i, 68-17*i, 14, LIGHT, SLATE)
        if kind == 'cross':
            draw.line((x, y-44, x, y-83), metal, 10)
            draw.line((x-16, y-67, x+17, y-67), metal, 10)
    elif kind == 'pyramid':
        # A raised gallery admits light below the glazed hip. Leave a
        # walk around it so adjacent wings don't read as one folded sheet.
        block(draw, x, y, 65, 5, SLATE, LIGHT)
        block(draw, x, y-5, 58, 20, STONE, SLATE)
        for sign in (-1, 1):
            for u in range(5, 55, 9):
                a, b = x+sign*u, y-8+(58-u)//2
                draw.line((a, b, a, b-14), DARK, 7)
                for j in range(-2, 3):
                    v = b-(j+1)//2
                    draw.line((a+j*sign, v-2, a+j*sign, v-12),
                              shade(metal, 1.2 if sign < 0 else .7))
                draw.line((a, b-1, a, b-13), SLATE)
        block(draw, x, y-25, 62, 4, LIGHT, metal)
        hip(draw, x, y-29, 60, 42, metal)
        # Horizontal glazing bars follow both faces towards the apex.
        for h in range(1, 6):
            r = 10*h
            v = y-71+7*h
            draw.line((x-r, v, x, v+r//2, x+r, v), SLATE)
            draw.line((x-r, v+1, x, v+1+r//2), shade(metal, 1.65))
        block(draw, x, y-70, 6, 4, SLATE, LIGHT)
    elif kind == 'crane':
        block(draw, x, y, 20, 18, SLATE)
        draw.line((x, y-18, x, y-90, 166, y-63, 58, y-53, x, y-87), DARK, 4)
        draw.line((x, y-20, 60, y-53, 166, y-63, x, y-20), '#b07026', 4)
        for i in range(62, 157, 12):
            draw.line((i, y-54-(i-62)//10, i+6, y-48-(i-62)//10, i+12, y-55-(i-62)//10), DARK, 2)
        draw.line((160, y-62, 160, y-10), DARK, 2)
        draw.arc((154, y-14, 164, y-4), 0, 220, DARK, 2)
    else:
        rise = {'monitor': 15, 'glass': 31, 'gable': 49, 'vault': 22}[kind]
        for i in range(0, 77, 2):
            # A continuous ridge with standing seams and a triangular end.
            a, b = 18+i, y-i//2
            draw.line((a, b, a+38, b+19-rise, a+76, b+38),
                      shade(metal, .6 if i % 12 == 0 else 1.2), 3)
        draw.polygon([(18, y), (56, y+19-rise), (94, y+38)], STONE, DARK)
        draw.line((18, y, 56, y+19-rise, 94, y+38), LIGHT, 2)


def facade(kind, width, metal, height, variant, upper=False):
    """Draw a flat bay before projecting onto each visible wall."""
    wall = Image.new('RGB', (96, height), STONE)
    d = ImageDraw.Draw(wall)
    rng = Random(71+variant)
    stone = '#956140' if kind == 'crane' else '#c4b49b'
    for v in range(0, height, 6):
        for u in range(-20+(v//6 % 2)*10, 96, 20):
            d.rectangle((u, v, u+18, v+4), shade(stone, rng.uniform(.89, 1.08)))
    for v in (0, 5, height-7):
        d.line((0, v, 95, v), SLATE, 2)
        d.line((0, v+2, 95, v+2), LIGHT)
    if upper:
        for u in ([10, 38, 66] if variant else [12, 56]):
            w = 18 if variant else 27
            d.rectangle((u-2, 13, u+w+2, 53), LIGHT, SLATE)
            d.rectangle((u, 15, u+w, 50), DARK)
            for i in range(u+2, u+w-3, 6):
                for j in range(17, 49, 8):
                    d.rectangle((i, j, i+4, j+6), rng.choice((SLATE, '#343b3b', '#252826')))
            d.line((u-4, 52, u+w+4, 52), STONE, 3)
            if height > 64:
                d.arc((u-2, 8, u+w+2, 25), 180, 360, LIGHT, 3)
                d.rectangle((u-2, 57, u+w+2, 69), STONE, LIGHT)
        for u in (1, 89):
            d.rectangle((u, 6, u+5, height-8), STONE, LIGHT)
        return wall
    left, right = 48-width//2, 48+width//2
    d.rectangle((left, 12, right, height-4), DARK)
    if kind == 'crane' and variant:
        # A smaller sliding bay with a glazed transom next to the double
        # freight doors. Keep the lintels aligned across adjoining sections.
        for u in range(left+3, right-5, 7):
            d.rectangle((u, 19, u+5, 31), SLATE)
            d.line((u, 19, u+4, 19), STONE)
            d.rectangle((u, 36, u+5, height-6), shade(metal, rng.uniform(.68, 1.2)))
        for v in (35, height-12):
            d.line((left, v, right, v), DARK, 3)
        d.line((right-9, 49, right-9, 57), GOLD, 2)
    elif kind in ('crane', 'watch', 'stacks'):
        for u in range(left+3, right-4, 6):
            d.rectangle((u, 16, u+4, height-6), shade(metal, rng.uniform(.68, 1.2)))
        for u in (left+3, 49):
            d.line((u, 21, u+width//2-6, height-9), GOLD, 2)
            d.line((u, height-9, u+width//2-6, 21), GOLD, 2)
        d.line((48, 13, 48, height-5), DARK, 3)
    else:
        # Recessed double doors with a fanlight and two stone piers.
        d.pieslice((33, 19, 63, 40), 180, 360, SLATE, GOLD)
        for u in (34, 49):
            d.rectangle((u, 31, u+12, height-10), '#563722', '#835837')
            d.rectangle((u+2, 34, u+10, height-28), '#192626', DARK)
            d.rectangle((u+2, height-22, u+10, height-13), '#412316', DARK)
            d.line((u+6, 34, u+6, height-28), '#815e39')
        for u in (44, 51):
            d.line((u, 52, u, 58), GOLD, 2)
        for u in (left-4, right-2):
            d.rectangle((u, 14, u+6, height-7), STONE, SLATE)
            d.line((u+2, 16, u+2, height-8), LIGHT, 2)
            for v in (16, height-12):
                d.rectangle((u-2, v, u+8, v+4), LIGHT, STONE)
        if kind in ('beacon', 'bell', 'cross'):
            for u in (left-13, right+7):
                d.rectangle((u, 32, u+6, 48), metal, DARK)
                d.ellipse((u, 26, u+6, 33), GOLD, DARK)
        for v in range(height-8, height, 3):
            d.line((left-9, v, right+9, v), LIGHT, 2)
    d.rectangle((left-8, 6, right+8, 15), metal, DARK)
    d.line((left-6, 8, right+6, 8), LIGHT)
    if kind in ('vault', 'dome'):
        d.polygon([(left-7, 13), (48, 0), (right+7, 13)], LIGHT, DARK)
        d.polygon([(left+4, 11), (48, 4), (right-4, 11)], metal)
    return wall


def project(image, wall, foot):
    shade_wall = wall.point(lambda v: v*.76)
    for x in range(192):
        column = x if x < 96 else 191-x
        u = column - (96-wall.width)//2
        if not 0 <= u < wall.width:
            continue
        face = wall if x < 96 else shade_wall
        image.paste(face.crop((u, 0, u+1, face.height)),
                    (x, image.height-foot-(95-column)//2-face.height))


def portal(kind, metal, width, variant):
    """Replace the centre bay from the ground-floor string course to the step."""
    if kind in ('watch', 'stacks'):
        return facade(kind, width, metal, 84, variant)
    # Keep both neighbouring windows. The width of the surround varies
    # independently of the opening, so the doors always meet the jambs.
    half = min(21, max(17, width//3))
    wall = Image.new('RGB', (2*half, 84), STONE)
    d = ImageDraw.Draw(wall)
    for side in (0, half+13):
        for v in range(0, 78, 8):
            d.rectangle((side, v, side+half-14, v+6), '#bcae98')
            d.line((side, v, side+half-14, v), LIGHT)
    x = half
    d.rectangle((x-13, 24, x+12, 77), DARK)
    for r, ink in ((16, LIGHT), (14, STONE), (13, DARK), (11, metal)):
        d.pieslice((x-r, 25-r, x+r-1, 25+r), 180, 360, ink)
    for dx, dy in ((-8, 8), (0, 11), (8, 8)):
        d.line((x, 25, x+dx, 25-dy), STONE)
    d.line((x-13, 26, x+12, 26), LIGHT)
    for u in (x-11, x):
        d.rectangle((u, 29, u+10, 75), '#573821', '#936943')
        d.rectangle((u+2, 32, u+8, 53), '#243030', DARK)
        d.line((u+5, 33, u+5, 52), '#977050')
        d.rectangle((u+2, 61, u+8, 72), '#442b1b', DARK)
    for u in (x-3, x+2):
        d.line((u, 54, u, 58), GOLD)
    for u in (x-16, x+13):
        d.rectangle((u, 24, u+2, 76), STONE)
        d.line((u, 24, u, 76), LIGHT)
        for v in (23, 73):
            d.rectangle((u-1, v, u+3, v+3), LIGHT, STONE)
    for v in (78, 81):
        d.line((0, v, 2*x-1, v), LIGHT)
        d.line((0, v+2, 2*x-1, v+2), SLATE)
    d.rectangle((0, 1, 2*x-1, 6), metal, SLATE)
    d.line((0, 2, 2*x-1, 2), LIGHT)
    return wall


def roof(image, y, kind, metal, variant):
    draw = ImageDraw.Draw(image)
    block(draw, 96, y+7, 96, 7, STONE, '#605950')
    for j in range(6, 95, 9):
        draw.line((j, y-j//2, j+95, y+47-j//2), '#343230')
    # Adjacent roofs share the first two pixels of the diamond. Start
    # the light cornice below that joint and follow the wall projection.
    for x in range(192):
        v = y+min(x, 191-x)//2
        for j, ink in enumerate((SLATE, SLATE, LIGHT, LIGHT, STONE, STONE, DARK)):
            draw.point((x, v+j), ink if x < 96 else shade(ink, .82))
    if kind:
        if variant and kind not in ('tank', 'stacks'):
            # A lower matching lantern on alternate bays. The full size
            # model must bound the smaller one's coverage (cut rows).
            detail = Image.new('RGBA', (192, 192))
            if kind in ('clock', 'bell', 'beacon', 'watch'):
                # Let the neighbouring tower carry the dial or mast.
                block(ImageDraw.Draw(detail), 96, 128, 26, 18, STONE, metal)
                hip(ImageDraw.Draw(detail), 96, 110, 28, 16, metal)
            else:
                crown(ImageDraw.Draw(detail), kind, 128, metal)
            image.alpha_composite(detail.resize((120, 120), Image.Resampling.LANCZOS), (36, y-80))
        else:
            crown(draw, kind, y, metal)
    else:
        # Service wings. Separate the paired vents and the glazed hatch.
        if variant:
            for x in (74, 96, 118):
                block(draw, x, y, 8, 13, SLATE, LIGHT)
        else:
            block(draw, 96, y, 30, 6, STONE, metal)
            for j in range(6, 30, 6):
                draw.line((66+j, y-6-j//2, 96+j, y+9-j//2), LIGHT)


def civic(wing, role, entry, variant):
    _, kind, metal, width = CIVIC[role]
    image = Image.new('RGBA', (192, 416))
    image.paste(wing, (0, image.height-wing.height))
    # Keep the rendered windows and pilasters below the cornice.
    y = image.height-260
    ImageDraw.Draw(image).polygon([(0, 0), (191, 0), (191, y), (96, y+48), (0, y)], 0)
    if entry:
        project(image, portal(kind, metal, width, variant), 16)
    roof(image, y-3, kind if entry else None, metal, variant)
    return image


def stack(kind, part, variant):
    image = Image.new('RGBA', (192, 224 if part == 'roof' else 160))
    metal = '#744322' if kind == 'crane' else '#3b554b'
    if part == 'roof':
        roof(image, image.height-87, kind if not variant else None, metal, variant)
    else:
        upper = part == 'upper'
        width = (68 if kind == 'crane' else 50) - 12*variant
        project(image, facade(kind, width, metal, 64 if upper else 80, variant, upper or part == 'wing'),
                32 if upper else 16)
    return image


def cells(height):
    for col in range(6):
        for row in range(height//32-1+col % 2):
            yield col, row, col*32, row*32+16*(1-col % 2)


def read_grid(grid, data, colours):
    image = Image.new('L', (192, grid['cols']*32))
    for c, r, x, y in cells(image.height):
        i = grid['cells'][c][r]
        if i:
            image.paste(Image.frombytes('L', (32, 32), bytes(data[i*1028:i*1028+1024])), (x, y))
    image.putpalette([v for colour in colours for v in colour])
    image.info['transparency'] = 0
    return image.convert('RGBA')


def sections(rows):
    """Decorate self-contained roof panels and loading halls by tile.

    Building-seeded walls must stay together across floors. Roof details
    and single-level halls instead use the street's alternating tile seed.
    Keep the bounding first picture and one full cycle of eight plans.
    The next cycle shifts by one, repeating a plan on the opposite parity.
    """
    separate = {p for name in ('roof', 'mansard', 'pitched', 'hall')
                for p, _, _ in layout.cells(name)}
    for line in rows:
        seed, *ids = line.removeprefix('cut\t').split('\t')
        if seed in ('wall', 'cap') and int(ids[0]) in separate:
            # The original kit repeats ids across the style columns.
            # The alternate kit supplies a separate id per column.
            choices = list(dict.fromkeys(ids))[:8]
            yield '\t'.join(['cut', 'tile', *choices])
        else:
            yield line


def repair_stone(data, rows, colours):
    """Stagger pale replacements and damp joints along exposed river walls.

    Restrict the work to mid-tone ashlar. The water, coping, paving and
    transparency stay as rendered. Assign absolute tones so rebuilding
    the locations table cannot progressively darken the wall.
    """
    variants = {}
    for line in rows:
        if line.startswith('tile\t'):
            ids = list(map(int, line.split()[1:]))
            variants[ids[0]] = ids
    stone = [i for i, rgb in enumerate(colours) if 75 <= min(rgb) and max(rgb) <= 130
             and max(rgb)-min(rgb) <= 20]
    if not stone:
        return
    light = max(stone, key=lambda i: sum(colours[i]))
    dark = min(stone, key=lambda i: sum(colours[i]))
    for side in ('quay_ne', 'quay_nw'):
        for p, x, y in layout.cells(side):
            for k, piece in enumerate(variants.get(p, [])):
                for offset in range(1024):
                    at = piece*1028 + offset
                    if data[at] not in stone:
                        continue
                    u = x+offset % 32
                    if side == 'quay_ne':
                        u = 191-u
                    v = y+offset//32-48-u//2
                    if not (5 <= u < 91 and 3 <= v < 39):
                        continue
                    course, h = divmod(v, 10)
                    joint = (u+9*course+7*k) % 23
                    if joint == 0 or (h == 0 and joint < 12):
                        data[at] = dark
                    elif 1 < h < 9 and 1 < joint < 21 and abs(u-13-10*k) < 15:
                        data[at] = light if (course+k) % 2 else dark


def trim_fences(data):
    """Keep the raised rails but stop the lawn at the paving."""
    from .convert import INKS
    turf = set(INKS[-8:])
    for name in layout.MODULES:
        if not name.startswith('fence_'):
            continue
        for p, x, y in layout.cells(name):
            for u in range(32):
                h = min((x+u+1)//2, (192-x-u)//2)
                # The ironwork rises above the far edge. At the near
                # edge the render extends below grade into the kerb.
                for v in range(min(32, 96-h-y)):
                    offset = p*1028 + v*32 + u
                    if data[offset] in turf:
                        data[offset] = 0
                for v in range(max(0, 96+h-y), 32):
                    data[p*1028 + v*32 + u] = 0


def finish(tiles, d):
    """Append pairs of native pictures. A tile row alternates adjacent bays
    even when all nine sections have the same simulation anchor.
    """
    path = tiles / 'locations.tyl'
    if not path.exists():
        return
    original = path.read_bytes()
    data = bytearray(original)
    masks = tiles / 'street-masks.tsv'
    variants = tiles / 'street-variants.tsv'
    old_rows = variants.read_text().splitlines()
    rows = list(sections(old_rows))
    colours = [tuple(map(int, line.split())) for line in (tiles / 'street.pal').read_text().splitlines()[3:]]
    repair_stone(data, rows, colours)
    trim_fences(data)
    # Quantize to fixed street colours. Keep transparency out of the search.
    palette = Image.new('P', (1, 1))
    palette.putpalette([v for colour in colours[2:250] for v in colour])
    cache = {}

    def indexed(image):
        # Slight exposure variation breaks up the flat metal and masonry
        # at 1:1. Keep the rendered alpha, including the staggered edges.
        rng = Random(208)
        grain = Image.frombytes('L', image.size, rng.randbytes(image.width*image.height))
        noise = grain.point(lambda n: n//10).convert('RGB')
        rgb = ImageChops.add(image.convert('RGB'), noise, offset=-12)
        pixels = rgb.quantize(palette=palette, dither=Image.Dither.NONE)
        pixels = pixels.point(list(range(2, 250)) + [7]*8, 'L')
        pixels.paste(0, (0, 0, *image.size), image.getchannel('A').point(lambda a: 255 if a < 128 else 0))
        return pixels

    # Reuse identical pairs on re-generation and across repeated sections.
    for line in rows:
        parts = line.split('\t')
        if parts[:2] == ['cut', 'tile'] and len(parts) == 4:
            a, b = map(int, parts[2:])
            cache[tuple(bytes(data[i*1028:i*1028+1024]) for i in (a, b))] = a
    first = len(data)//1028

    def grid(images):
        main, alternate = map(indexed, images)
        columns = [[] for _ in range(6)]
        for c, _, x, y in cells(main.height):
            box = (x, y, x+32, y+32)
            a, b = (image.crop(box).tobytes() for image in (main, alternate))
            if not any(a):
                columns[c].append(0)
                continue
            # Cut variants can expose sky but never extend the first outline.
            key = a, bytes(v if p else 0 for p, v in zip(a, b))
            if key not in cache:
                i = len(data)//1028
                cache[key] = i
                rows.append(f'cut\ttile\t{i}\t{i+1}')
                for pixels in key:
                    # Kind 4 draws both halves using the pixels' transparency.
                    data.extend(pixels + (4 << 13).to_bytes(4, 'little'))
            columns[c].append(cache[key])
        return dict(rows=6, cols=main.height//32, cells=columns)

    locs = d['locations']
    # Older kits have no complete strips. Their original grids remain
    # usable until the street art is rebuilt.
    outlines = set(masks.read_text().splitlines())
    if all(f'{p}\tfull' in outlines for strip in layout.SILHOUETTES.values() for p, _, _ in strip):
        def overlay(base, name):
            columns = [col.copy() for col in base['cells']]
            for p, c, r in layout.SILHOUETTES[name]:
                columns[c][r] = p
            return dict(base, cells=columns)

        church = locs[d['table'][7]+1]
        church['grids'] = [overlay(g, 'steeple') for g in church['grids']]
        for i in d['lists'][2]:
            base = locs[i]['grids'][0]
            locs[i]['grids'] = [overlay(base, name) for name in ('viaduct', 'viaduct', 'approach', 'stop')]
    business, civic_base, parts = (d['table'][i] for i in (3, 8, 11))
    wing = read_grid(locs[parts+10]['grids'][0], data, colours)
    for n, (part, *_) in CIVIC.items():
        for entry, i in [(True, civic_base+n), (False, parts+part if part is not None else None)]:
            if i is not None:
                locs[i].update(whole_building=True, grids=[grid(civic(wing, n, entry, k) for k in range(2))]*4)

    # Shared industrial wings surround the dock in all five block plans.
    # Give the linked sides freight bays too, without putting cranes on
    # unrelated mills that share these ground floors.
    for part in (23, 24, 25):
        section = 'wing' if part == 24 else 'base'
        locs[parts+part]['grids'] = [grid(stack('crane', section, k) for k in range(2))]*4

    # 0x5532D0 uses part zero on the corners of the large bank. Linked
    # tiles copy the anchor's upper storeys. Preserve each sequence's draw
    # counts and overhead flags, including whether it has an extra floor.
    for kind, bases in [('vault', (business+67, business+102, parts)), ('crane', (business+124,))]:
        base, upper, top = [grid(stack(kind, section, k) for k in range(2))
                            for section in ('base', 'upper', 'roof')]
        for i in bases:
            front = grid(stack(kind, 'wing', k) for k in range(2)) if i == parts else base
            locs[i]['grids'] = [front]*4
            record = d['records'][i]
            for j, seq in enumerate(record['bytes']):
                copied = []
                for section, ids in enumerate(d['sequences'][seq]):
                    new = []
                    for old in ids:
                        if section == 1:
                            new.append(old)
                        else:
                            new.append(len(locs))
                            locs.append(dict(locs[old], grids=[top if section == 2 else upper]*4))
                    copied.append(new)
                record['bytes'][j] = len(d['sequences'])
                d['sequences'].append(copied)
    count = len(data)//1028
    if count > 65536:
        raise ValueError(f'Independent street kit needs {count} pieces, exceeding the saved index range')
    if data != original:
        path.write_bytes(data)
    if count > first:
        with masks.open('a', encoding='ascii') as f:
            for i in range(first, count):
                print(i, 'full', sep='\t', file=f)
    if rows != old_rows:
        variants.write_text('\n'.join(rows)+'\n', encoding='ascii')
