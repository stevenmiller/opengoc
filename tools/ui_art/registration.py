# SPDX-License-Identifier: GPL-3.0-or-later
"""Register the mixed book's finished, indexed keys after every optional illustration pass.

Keep the trained palette and the transparent key. Work from the finished resting
picture, so a separate pressed or unavailable print cannot shift its subject.
"""
from functools import lru_cache
import struct

from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageOps

from . import catalog, edges, layout, verbs


def image(record):
    spec, pixels = record
    return Image.frombytes('L', spec[:2], pixels)


@lru_cache(maxsize=2)
def faded(colours):
    """Print unavailable orders in low-contrast sepia on the neutral key stock."""
    def ink(rgb):
        r, g, b = rgb
        grey = (3*r + 6*g + b)//10
        tone = (grey*2//5+117, grey*2//5+108, grey*2//5+90)
        return nearest(colours, tone)

    return bytes([0] + [ink(rgb) for rgb in colours[1:]])


def order_icons(records, res, colours):
    table = faded(colours)
    for bg, pressed, names in verbs.STACKS:
        rail = image(records[bg])
        disabled = 36 if bg == 29 else pressed + len(names)
        for row in range(len(names)):
            x, y, side = layout.rail_key(res, 2, bg, row)
            icon = rail.crop((x+3, y+3, x+side-3, y+side-3)).point(table)
            index = disabled + row
            cover = image(records[index])
            x, y, _ = layout.rail_key(res, 2, bg, row, index)
            cover.paste(icon, (x+3, y+3))
            records[index] = records[index][0], cover.tobytes()


def job_keys(records, res):
    """0x4735E0: all six band places use one diameter, including edit, weekly and the count.
    Keep the centre of the normal frame, even if a pressed print has wider shoulders.
    """
    side = 32 if res == '800' else 25
    groups = [(i, i+5, i+10) for i in range(5)] + [(56, 57, 58), (93, 94, 95)]
    for group in groups + [(i,) for i in range(103, 113)]:
        w, h, dx, dy = records[group[0]][0][:4]
        spec = side, side, dx+(w-side)//2, dy+(h-side)//2, side, side
        for i in group:
            face = image(records[i])
            if box := face.getbbox():
                # Palette indices (including the key) must never be interpolated.
                face = face.crop(box).resize(spec[:2], Image.Resampling.NEAREST)
                records[i] = spec, face.tobytes()


def nearest(colours, tone):
    return min(range(1, len(colours)), key=lambda i: sum((a-b)**2 for a, b in zip(colours[i], tone)))


def cover(art, dx, dy, frame):
    # group_boxes uses the first pressed frame's size even for the idle
    # state. Retain its transparent margins so the click area never shrinks.
    w, h = frame[:2]
    art = art.crop((0, 0, max(w, art.width), max(h, art.height)))
    return (*art.size, dx, dy, *art.size), art.tobytes()


def team_keys(records, res, colours):
    rail = image(records[30])
    red = nearest(colours, (153, 26, 14))
    lit = nearest(colours, (232, 34, 22))      # a narrow light along the middle of the rim
    for i, ((x, y, w, h), (ox, oy)) in enumerate(zip(layout.side_slots(*rail.size, 8), layout.team_tabs(res))):
        # A selected tab changes its leather rim, never the portrait under the live rank clock.
        tab = rail.crop((x, y, x+w, y+h))
        ImageDraw.Draw(tab).rounded_rectangle((1, 1, w+10, h-2), w//4, outline=red, width=3)
        ImageDraw.Draw(tab).rounded_rectangle((2, 2, w+10, h-3), w//4-1, outline=lit, width=1)
        frame = layout.SIZES[res, 0, 63+i]
        records[63+i] = cover(tab, x-ox, y-oy, frame)

        # The old, smaller blank was itself a complete tab. It left the edges
        # of the baked portrait and a second rim visible. Inlay plain paper
        # in the resting leather instead, all the way to the open right edge.
        empty = rail.crop((x, y, x+w, y+h))
        rim = round(max(2, w*.12))
        empty.paste(nearest(colours, (197, 185, 160)), (rim, rim, w, h-rim))
        records[71+i] = cover(empty, x-ox, y-oy, frame)


# Independent book buttons with separate normal and pressed frames. Excludes
# toggle pairs which *change subject*, such as play/stop, and loose indicators.
# The staff keys (bank 0, 6..20) come with their own pressed rim: staff_keys.py.
PAIRS = {
    0: (22, 25, 31, 33, 35, 38, 79, 99, 101, 104, 107, 109, 117, 120),
    2: (121, 123, 125),
    7: (59, 62, 97, 100),
    9: (24, 26, 28, 31, 34, 37, 40),
    13: (14, 18),
    # The holder and pool pictures (37..54, 70..75) are inventory, not
    # buttons. Preserve both the muted and the full-colour model prints.
    # Market cards already carry a registered highlight. The generic
    # two-pixel inset would paint over narrow parts of the model.
    16: (7, 10, 31, 34, 55, 67, 76, 78, 80, 82),
    18: (*range(0, 27, 3), 27),
    20: range(0, 33, 3),
    22: (12, 16, 19, *range(34, 44, 2), *range(47, 57, 2), 57, 64),
    24: range(22, 32, 2),
    26: (245,),
    27: (1, 3),
}
SPLIT = {5: (150, 151), 7: (47, 48), 22: (28, 29), 26: (240, 241)}


def pairs(res, bank):
    if bank == 7:
        if res == '640':
            yield from ((34, 35), (36, 37))
        yield from ((i, i+5) for i in range(5))
        yield from ((55, 54), (56, 57), (93, 94))  # the second down thumb is stored pressed first
    for i in PAIRS.get(bank, ()):
        if bank == 13 and res == '640' and i == 18:
            continue  # the compact ledger ends with its close key
        if bank == 0 and res == '640' and i >= 117:
            i -= 6
        yield i, i+1
    for i in SPLIT.get(bank, ()):
        yield i, i+2


def highlight(face, red):
    """Print a red line just inside the existing silhouette, keeping the key."""
    mask = face.point([0]+[255]*255)
    inner = ImageOps.expand(mask, 2).filter(ImageFilter.MinFilter(5))
    rim = ImageChops.subtract(mask, inner.crop((2, 2, face.width+2, face.height+2)))
    lit = face.copy()
    lit.paste(red, mask=rim)
    return lit


def tab_cells(res):
    # The two rails use the same vector. Equal cells leave the narrow
    # strip's last transparent column outside the artwork.
    pitch = 68 if res == '640' else 85
    return [(i*pitch, layout.TAB_Y[res], pitch, layout.SPRITES[res][0, 1][1]) for i in range(4)]


def fit_tabs(rail, res):
    """Redistribute the visible rims, preserving the palette and transparent gutters."""
    cells = tab_cells(res)
    # The loose native cells vary in width and have different bearings.
    # Find the four painted runs before cropping so a repeat build is stable.
    columns, _ = rail.getprojection()
    edges = [i for i, (a, b) in enumerate(zip([0]+columns, columns+[0])) if a != b]
    if len(edges) != 8:
        return rail
    result = Image.new('L', rail.size)
    for (x, _, pitch, _), start, end in zip(cells, edges[::2], edges[1::2]):
        face = rail.crop((start, 0, end, rail.height))
        result.paste(face.resize((pitch-2, rail.height), Image.Resampling.NEAREST), (x+1, 0))
    return result


def groups(res, bank):
    """Yield the rail, vector, pressed run, optional muted run and painted seats."""
    small = res == '640'
    if bank in (0, 2):
        yield 0, 4, 1, None, tab_cells(res)
    if bank == 24:
        yield 0, 7, 1, None, list(layout.side_slots(*layout.SIZES[res, bank, 0][:2], 5))
        w, h = layout.SIZES[res, bank, 39][:2]
        for bg in range(35, 39):
            left = 0 if small else layout.SIZES[res, bank, bg][0]-w
            gap = int(not small)
            yield bg, 10, 39+6*(bg-35), None, [(left, gap+i*(h+gap), w, h) for i in range(3)]
    if bank == 16:
        yield 0, 6, 1, None, [(x, y, side, side) for x, y, side in (layout.mode_key(res, i) for i in range(3))]
    if bank == 2:
        yield 66, 2, 67, None, [(20, 9+34*i, 32, 32) if small else
                                (27, 9+43*i, 40, 40) for i in range(11)]
    for bg, recipe in catalog.L.get(bank, {}).items():
        kind = recipe[0]
        if kind not in ('filters', 'maprail', 'stack'):
            continue
        count = len(recipe[1])
        w, h = layout.SIZES[res, bank, bg][:2]
        muted = None
        if kind == 'filters':
            vector = 8 if (bank, bg) in ((26, 247), (5, 195)) else 3
            first = catalog.NARROW[bg] if bank == 5 else bg+1
            muted = first+count
            seats = catalog.sockets(w, h, bank*1000+bg, count)
            if (bank, bg) == (26, 247):
                from .insets import building_switch_box
                x, y, side = seats[0]
                yield bg, vector, first, muted, [(x, y, side, side), building_switch_box(res, bg)]
                continue
        elif kind == 'maprail':
            vector, first = 1, bg+1
            seats = [layout.map_socket(res, w, i) for i in range(count)]
        else:
            vector = 9 if bg == 114 else 2 if bank in (2, 11) else 5
            first = {(0, 82): 41, (0, 83): 53, (2, 28): 93, (9, 0): 2, (9, 1): 14,
                     (13, 0): 2, (13, 1): 12}.get((bank, bg), bg+1)
            seats = [layout.rail_key(res, bank, bg, i) for i in range(count)]
        yield bg, vector, first, muted, [(x, y, side, side) for x, y, side in seats]


# Up, down and their unavailable faces. The pressed faces inherit the
# finished resting print below. A missing end stop stays transparent.
NAVIGATION = {
    5: ((150, 151, None, None),),
    7: ((47, 48, 51, 52), (97, 100, 99, 102)),
    9: ((26, 24, 44, 43), (31, 34, 33, 36)),
    16: ((7, 10, 9, 12), (80, 82, None, None)),
    18: ((21, 24, 23, 26),),
    26: ((240, 241, None, None),),
}


def navigation_pairs(res, bank):
    arrows = NAVIGATION.get(bank, ())
    if bank == 7 and res == '640':
        arrows += ((34, 36, None, None),)
    return arrows


def navigation(records, res, bank, colours):
    """Centre the ink as well as the hit boxes, including older printed kits."""
    for up, down, top_off, bottom_off in navigation_pairs(res, bank):
        for index, off in ((up, top_off), (down, bottom_off)):
            w, h, dx, dy = layout.SIZES[res, bank, index]
            if bank == 7 and up == 47:
                w, h = layout.job_arrow_size(res)
                dx = dy = 0
            elif bank == 7 and up == 34:
                w, dx = 28, 2
            elif bank == 9:
                w = min(layout.SIZES[res, bank, i][0] for i in (up, down))
                dx = 0
            spec = w, h, dx, dy, w, h
            face = image(records[index])
            box = face.getbbox()
            if not box:
                continue
            mark = face.crop(box)
            # Use matching parity for the visible width and its socket.
            mw = min(w, mark.width)
            mw -= (w-mw) % 2
            mh = min(h, mark.height)
            if bank == 7 and up == 47:
                mw, mh = w-6, h-2
            cell = Image.new('L', (w, h))
            cell.paste(mark.resize((mw, mh), Image.Resampling.NEAREST), ((w-mw)//2, (h-mh)//2))
            records[index] = spec, cell.tobytes()
            if off is not None:
                pixels = cell.point(faded(colours)).tobytes() if image(records[off]).getbbox() else bytes(w*h)
                records[off] = spec, pixels


def register(records, res, bank, colours, origin):
    navigation(records, res, bank, colours)
    if bank == 0:
        team_keys(records, res, colours)
    elif bank == 2:
        order_icons(records, res, colours)
    elif bank == 7:
        job_keys(records, res)

    red = nearest(colours, (163, 26, 14))
    for normal, pressed in pairs(res, bank):
        spec, _ = records[normal]
        records[pressed] = spec, highlight(image(records[normal]), red).tobytes()

    for bg, vector, first, muted, seats in groups(res, bank):
        rail = image(records[bg])
        if bank in (0, 2) and bg == 0:
            rail = fit_tabs(rail, res)
            records[bg] = records[bg][0], rail.tobytes()
        dx, dy = records[bg][0][2:4]
        for i, (x, y, w, h) in enumerate(seats):
            ox, oy = origin(vector, i)
            face = rail.crop((x, y, x+w, y+h))
            at = x+dx-ox, y+dy-oy, layout.SIZES[res, bank, first+i]
            records[first+i] = cover(highlight(face, red), *at)
            if muted is not None:
                records[muted+i] = cover(face.point(faded(colours)), *at)
    # The line that marks a pressed key is hard. Give the round ones their smooth rim back.
    for i in list(records) if isinstance(records, dict) else range(len(records)):
        spec, pixels = records[i]
        records[i] = spec, edges.finish(res, bank, i, spec[:2], pixels, colours)


def origins(book, res):
    """Use the emitted positions, including shared vectors and compact insets."""
    import pack_layout

    base = pack_layout.BASE - len(pack_layout.MAGIC) + (pack_layout.STRIDE if res == '640' else 0)

    def origin(vector, row):
        return tuple(struct.unpack_from('<H', book, address-base+2*row)[0]
                     for address in pack_layout.VECTORS[vector])
    return origin


# Recruit's full-height strip also sits on the edge of the right leaf.
ORDER_STRIPS = {2: [107, *(bg for bg, _, _ in verbs.STACKS)], 11: [0]}


def native_order_margin(records, res, bank, paper):
    """Keep the rings on the map's order strips without changing any hit mask.

    The native strip sits one pixel in and three down from our right leaf,
    before the individual sprite bearings. Independent books refit this
    margin later from their own layout records (order_margin below).
    """
    for bg in ORDER_STRIPS[bank]:
        spec, _ = records[bg]
        _, h, dx, dy = spec[:4]
        left, _, _ = layout.rail_key(res, bank, bg, 0)
        strip = image(records[bg])
        x, y = 1+dx, 3+dy
        margin = paper.crop((x, y, x+left-4, y+h))
        strip.paste(margin, (0, 0), strip.crop((0, 0, left-4, h)).point([0]+[255]*255))
        records[bg] = spec, strip.tobytes()


def order_margin(records, res, bank, paper, book, colours):
    """Leave just a button and its border beside the binding (0x471280).

    The map extends behind the strip, so transparency here would show tiles.
    Fill the margin from the bound leaf, including its half of each ring.
    """
    import pack_layout
    base = pack_layout.BASE - len(pack_layout.MAGIC) + (pack_layout.STRIDE if res == '640' else 0)
    px, py = struct.unpack_from('<hh', book, pack_layout.LAW_R-base)
    x, y, _, height = struct.unpack_from('<4h', book, 0x7AC7F0-base)
    rule = nearest(colours, (92, 76, 54))
    for bg in ORDER_STRIPS[bank]:
        w, h, dx, dy = layout.SIZES[res, bank, bg]
        left, _, _ = layout.rail_key(res, bank, bg, 0)
        edge = left + dx - 4
        u, v = x-px, y+dy-py
        layer = paper.crop((u, v, u+w+dx, v+max(h, height-dy)))
        rail = image(records[bg]).crop((left-4, 0, w, h))
        layer.paste(rail, (edge, 0), rail.point([0]+[255]*255))
        ImageDraw.Draw(layer).line((edge, 1, edge, h-2), rule)
        records[bg] = (*layer.size, 0, dy, *layer.size), layer.tobytes()
    if bank == 2:
        # Recruit replaces only the foot of the personnel column. Its
        # right edge is aligned with that column; keep the margin below.
        spec, _ = records[114]
        foot = image(records[114])
        edge = foot.width - (layout.SIZES[res, 2, 29][0] - layout.rail_key(res, 2, 29, 0)[0] + 4)
        foot.paste(0, (0, 0, edge, foot.height))
        ImageDraw.Draw(foot).line((edge, 1, edge, foot.height-2), rule)
        records[114] = spec, foot.tobytes()


def button_banks():
    return sorted(set(PAIRS) | set(SPLIT) | {4, 11, 29})


def fit_book(folder, book):
    """Only the independent printed book. Leave install-mode kits and placeholders alone."""
    from make_art_pack import framed_bank
    from .convert import read_bank

    for res in layout.SETS:
        root = folder / res
        bmp = (root / 'Newspaper.bmp').read_bytes()
        colours = tuple(tuple(bmp[i:i+3][::-1]) for i in range(54, 54+1024, 4))
        origin = origins(book, res)
        paper = image(read_bank((root / layout.FILE_NAMES[3]).read_bytes())[0])
        for bank in button_banks():
            path = root / layout.FILE_NAMES[bank]
            records = read_bank(path.read_bytes())
            if bank in ORDER_STRIPS:
                # Restore native rail coordinates when rebuilding an already
                # registered kit. The button vectors refer to these frames.
                for bg in ORDER_STRIPS[bank]:
                    w, h, dx, dy = layout.SIZES[res, bank, bg]
                    if records[bg][0][:2] != (w, h):
                        rail = image(records[bg]).crop((dx, 0, dx+w, h))
                        records[bg] = (w, h, dx, dy, w, h), rail.tobytes()
            register(records, res, bank, colours, origin)
            if bank in ORDER_STRIPS:
                order_margin(records, res, bank, paper, book, colours)
            path.write_bytes(framed_bank(records))
