# SPDX-License-Identifier: GPL-3.0-or-later
"""Put the interface kit's PNGs into a generated pack (Pillow only).

The organiser gets a book, desk, two sets of page banks, card and display lettering, and window trim.
The front end gets page backgrounds, buttons and flags.

Palettes: the organiser draws every sprite and its text through the book's palette (`Newspaper.bmp`), and its text
records name palette slots for their ink. Those slots get our own ink colours (INKS); 32 and 192 remain neutral,
while 255 is the newspaper's own ink. Four accents keep the small hatbands distinct. Other slots come from one colour
reduction (median cut, no dithering) of every organiser picture, shared by both sets. The menu pages share one
palette of their own, because the button bank is drawn through each page's palette. Their backdrops are
the one place with diffused dots: see `screened`.
"""
import struct
from pathlib import Path
from random import Random

from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageOps

from . import layout, press_type

# Text ink slots of the organiser's records (org_art.rs `ink`) and the colours we give them.
INKS = {
    1: (22, 16, 12),      # plain glyph colour
    8: (24, 132, 50),     # gang ink, second colour: bright enough for a bar, dark enough for a name
    12: (36, 44, 92),
    21: (24, 25, 32),     # normal text
    74: (104, 36, 26),
    87: (26, 31, 45),     # people lists
    101: (34, 39, 45),    # detail pages
    136: (35, 42, 39),    # squad rows
    146: (20, 55, 48),
    176: (56, 52, 48),
    177: (70, 34, 70),
    178: (178, 34, 28),   # highlighted rows
    188: (196, 34, 58),   # gang ink, first colour
    209: (208, 106, 18),  # gang ink, fourth colour
    227: (62, 116, 190),  # gang ink, third colour
    # Further slots named by text records of cards and pages that the page views do not open (a scan of the
    # record sets for text records); all get dark inks that read on the paper.
    3: (30, 28, 26), 4: (92, 24, 22), 13: (24, 48, 88), 18: (36, 68, 40), 19: (86, 62, 22), 179: (124, 30, 28),
    181: (62, 42, 30), **{slot: (40 + 4 * (slot - 109), 34, 28) for slot in range(109, 121)},
}
# Slot 255 is the colour of the newspaper and organiser fonts' own pixels (records with fg = bg = 255); it is ink.
BOOK_FIXED = {**{k: v for k, v in {32: (52, 46, 40), 192: (150, 140, 120)}.items()}, **INKS, 255: (24, 18, 14)}
# Slots the attribute scenes and the order miniatures may take. The text records
# (org_rec::TextRec) name further slots besides INKS, such as 16 for the white card titles,
# and those must keep their colour. No record of either set, read at any even offset, names
# one of these. Nine more that a second scan could not rule out are left out as well.
SPARE = {15, 23, 25, 29, 31, 40, 42, 45, 47, 48, 50, 52, 61, 62, 63, 70, 71, 72, 73, 75, 76, 79, 80, 81, 84, 86, 88,
         90, 91, 92, 94, 95, 97, 103, 108, 130, 131, 132, 134, 139, 140, 141, 144, 145,
         *range(147, 168), *range(169, 173), *range(189, 192), *range(193, 196)}
# The generated placeholder art's background, border and digits.
NEUTRAL = {32: (52, 46, 40), 192: (150, 140, 120), 255: (250, 246, 236)}
BOOK_KEY = (255, 0, 255)
MENU_KEY = (0, 255, 0)


def _load(folder, name):
    path = Path(folder) / name
    with Image.open(path) as image:
        image.load()
        if image.mode != 'RGBA':
            image = image.convert('RGBA')
    if image.size != layout.size_of(name):
        raise ValueError(f'{path}: expected {layout.size_of(name)}, got {image.size}')
    return image


def _opaque_pixels(images):
    data = bytearray()
    for image in images:
        if image.getchannel('A').getextrema()[0] >= 128:
            data += image.convert('RGB').tobytes()
            continue
        rgba = image.tobytes()
        for i in range(0, len(rgba), 4):
            if rgba[i + 3] >= 128:
                data += rgba[i:i + 3]
    return bytes(data)


def palette(images, fixed):
    """256 RGB entries: the fixed slots, then a median cut of the pictures' opaque pixels in the free ones."""
    free = [i for i in range(256) if i not in fixed]
    pixels = _opaque_pixels(images)
    n = len(pixels) // 3
    width = 1024
    rows = -(-n // width)
    pixels += pixels[:3] * (rows * width - n)
    sample = Image.frombytes('RGB', (width, rows), pixels)
    reduced = sample.quantize(colors=len(free), method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE)
    rgb = reduced.getpalette()[:3 * len(free)]
    rgb += [0] * (3 * len(free) - len(rgb))
    out = [(0, 0, 0)] * 256
    for slot, colour in fixed.items():
        out[slot] = colour
    for k, slot in enumerate(free):
        out[slot] = tuple(rgb[3 * k:3 * k + 3])
    return out


def indexed(image, colours, transparent):
    """Palette indices of an RGBA picture (nearest colour, no dithering); 0 where it is see-through."""
    pal = Image.new('P', (1, 1))
    pal.putpalette([c for rgb in colours for c in rgb])
    flat = image.convert('RGB').quantize(palette=pal, dither=Image.Dither.NONE).tobytes()
    if not transparent:
        if 0 in flat:
            raise ValueError('a picture pixel took the key colour')
        return flat
    alpha = image.getchannel('A').tobytes()
    out = bytes(0 if a < 128 else v for v, a in zip(flat, alpha))
    if any(v == 0 and a >= 128 for v, a in zip(flat, alpha)):
        raise ValueError('a picture pixel took the key colour')
    return out


def screened(image, colours, reserved=()):
    """Palette indices of a menu backdrop, with diffused dots where the light changes slowly.

    One palette serves every menu page, so a lamp's pool on dark wood would break into hard-edged
    patches. Flat areas (the name fields, the sign's letters) keep their one nearest colour.
    No dot takes the key colour or a `reserved` slot, whose bright gang and ribbon colours would sparkle.
    """
    rgb = image.convert('RGB')
    pal = Image.new('P', (1, 1))
    barred = {0, *reserved}
    pal.putpalette([c for i, entry in enumerate(colours) for c in (colours[1] if i in barred else entry)])
    dots = rgb.quantize(palette=pal, dither=Image.Dither.FLOYDSTEINBERG)
    dots = Image.frombytes('L', rgb.size, dots.tobytes().translate(bytes(1 if i in barred else i for i in range(256))))
    spread = ImageChops.difference(rgb.filter(ImageFilter.MaxFilter(3)), rgb.filter(ImageFilter.MinFilter(3)))
    change = ImageChops.lighter(ImageChops.lighter(*spread.split()[:2]), spread.getchannel(2))
    plain = Image.frombytes('L', rgb.size, indexed(rgb, colours, False))
    return Image.composite(dots, plain, change.point(lambda v: 255 if v else 0)).tobytes()


def attribute_inks(colours, images, fixed, count=12, reach=22):
    """Give the attribute scenes the greens, yellows and olives the book lacks.

    Returns the new palette and a byte table for every other picture. Print
    those with the old colours first: the table then moves the freed slots to
    their nearest twin in the paper ramp, a few levels apart, so no other
    picture can pick up a new ink or a different grain.
    """
    table = list(range(256))
    if not images:
        return colours, bytes(table)
    pixels = _opaque_pixels(images)
    flat = Image.frombytes('RGB', (len(pixels)//3, 1), pixels)
    pal = Image.new('P', (1, 1))
    pal.putpalette([c for rgb in colours for c in rgb])
    printed = flat.quantize(palette=pal, dither=Image.Dither.NONE).convert('RGB')
    r, g, b = ImageChops.difference(flat, printed).split()
    miss = ImageChops.lighter(ImageChops.lighter(r, g), b).tobytes()
    far = b''.join(pixels[3*i:3*i+3] for i, error in enumerate(miss) if error > reach)
    if len(far) < 3*count:
        return colours, bytes(table)
    far = Image.frombytes('RGB', (len(far)//3, 1), far)
    ramp = far.quantize(colors=count, method=Image.Quantize.MEDIANCUT, kmeans=4, dither=Image.Dither.NONE)
    ramp = ramp.getpalette()[:3*count]
    live = [i for i in range(256) if i not in fixed]
    spare = SPARE - fixed.keys()
    full = list(colours)
    for k in range(0, len(ramp), 3):
        _, keep, twin = min((sorted((abs(u-v) for u, v in zip(colours[i], colours[j])), reverse=True), i, j)
                            for j in live if j in spare for i in live if i != j)
        live.remove(twin)
        spare.remove(twin)
        full[twin] = tuple(ramp[k:k+3])
        table = [keep if slot == twin else slot for slot in table]
    return full, bytes(table)


def bmp(width, height, colours, pixels):
    """An uncompressed 8-bit Windows bitmap, rows stored bottom-up."""
    stride = (width + 3) & ~3
    offset = 14 + 40 + 256 * 4
    size = stride * height
    out = bytearray(struct.pack('<2sIHHI', b'BM', offset + size, 0, 0, offset))
    out += struct.pack('<IiiHHIIiiII', 40, width, height, 1, 8, 0, size, 0, 0, 256, 0)
    out += b''.join(bytes((b, g, r, 0)) for r, g, b in colours)
    pad = bytes(stride - width)
    for y in range(height - 1, -1, -1):
        out += pixels[y * width:(y + 1) * width] + pad
    return bytes(out)


def read_bank(data):
    count, = struct.unpack_from('<I', data)
    records = []
    for i in range(count):
        w, h, x, y, fw, fh, offset = struct.unpack_from('<hhhhhhI', data, 4 + 16 * i)
        records.append(((w, h, x, y, fw, fh), data[offset:offset + w * h]))
    return records


# The street keys' own colours, which a median cut of the plain pictures would not keep: worn olive stone,
# teal, the gangs' green, the deep blue and orange of a lit list.
STREET_INKS = ((96, 84, 44), (134, 118, 70), (166, 152, 100), (192, 178, 124), (214, 204, 154), (236, 230, 184), (42, 146, 156), (104, 190, 188),
               (36, 204, 34), (30, 142, 32), (24, 62, 146), (58, 118, 194), (248, 152, 32), (240, 104, 22))


def city_pieces(root, folder, framed_bank, scenes=None):
    """Pack the optional city controls through game.pal, not the organiser's book palette."""
    if not (Path(folder) / 'city').is_dir():
        return
    banks = {bank: [_load(folder, layout.city_name(bank, i)) for i in range(len(specs))]
             for bank, specs in layout.CITY.items()}
    path = root / 'Graphics' / 'game.pal'
    base = [tuple(map(int, row.split())) for row in path.read_text(encoding='ascii').splitlines()[3:]]
    # Reserve the generic tiles, marker and text inks, window fills and scroll colours.
    free = set(range(50, 235)) - set(range(40, 116, 5)) - {
        62, 92, 94, 102, 124, 136, 160, 168, 174, 177, 179, 182, 183, 188, 192, 209, 210, 220, 227}
    # msgbox.rs (0x4A5730): every message draws its client with game.pal,
    # even over the book. Never let median cut choose the body ink or paper.
    fixed = {i: rgb for i, rgb in enumerate(base) if i not in free}
    fixed.update({0x4C: (44, 30, 25), 0xF5: (238, 226, 197)})
    # The plan and roof key out their centres for order targets. Their
    # layer fills still use game.pal, not the book or symbol palette
    # (crates/game/src/rooftop.rs tile_colour, plan.rs). Give each layer the
    # hue the original's shows (our own values): the picked target (layer 4)
    # red, layer 2 orange, layer 0x1000 yellow and the selectable lots
    # (layer 1, also the list rows' ink) a muted blue.
    fixed.update({0xBC: (198, 38, 36), 0xB7: (222, 128, 40), 0xD6: (222, 194, 66), 0xE3: (62, 110, 158)})
    # Shared list: dark text and a reversed hover row on warm stock.
    fixed.update({0x88: (44, 38, 32), 0xA8: (217, 200, 169), 0xFB: (250, 239, 210)})
    fixed.update(zip(sorted(free - set(fixed)), STREET_INKS))
    pictures = {layout.city_name(bank, i): im for bank, frames in banks.items() for i, im in enumerate(frames)}
    stock = mixed_stock(folder, pictures, city=True)
    colours = palette([stock.get(name, im) for name, im in pictures.items()], {**fixed, 0: BOOK_KEY})
    for name, images in banks.items():
        records = []
        for spec, image in zip(layout.CITY[name], images):
            w, h = spec[:2]
            x, y = spec[2:] or (0, 0)
            old = stock.get(layout.city_name(name, len(records)))
            pixels = print_insert(image, colours, old)
            if scenes:
                from . import scene_print
                pixels = scene_print.stamp_street(scenes, scene_print.BANKS.get(name), len(records), (w, h), pixels, colours)
            # The list reads its track width and footer height from the packed
            # faces (0x68DD00). Fit the finished inserts, including older kits,
            # without interpolating palette indices or the transparent key.
            if name in (layout.TAGS, layout.ARROWS):
                size = (56, 32) if name == layout.TAGS else (13, 16)
                tile = Image.frombytes('L', (w, h), pixels)
                pixels = tile.resize(size, Image.Resampling.NEAREST).tobytes()
                w, h = size
            records.append(((w, h, x, y, w, h), pixels))
        (root / name).write_bytes(framed_bank(records))
    colours[0] = base[0]
    path.write_text('JASC-PAL\n0100\n256\n' + ''.join('%d %d %d\n' % rgb for rgb in colours), encoding='ascii')


# Title bar of a window from its top row to its last: a dark lip, light where the title stands, a dark foot.
TITLE = [(138, 128, 86)]*2 + [(158, 147, 102), (180, 168, 122), (196, 184, 138), (206, 194, 150), (213, 202, 160)] + [(218, 207, 167)]*4 \
    + [(214, 202, 162), (208, 195, 154), (201, 188, 146), (194, 180, 137), (187, 172, 128), (180, 165, 121), (170, 154, 112), (152, 137, 97)] \
    + [(138, 128, 86)]*2
# The face of a prompt's plate, bulging a little.
PLATE = [(196, 186, 146), (206, 196, 158), (202, 192, 152), (194, 183, 142), (184, 172, 130), (174, 162, 119), (162, 149, 107), (146, 133, 94)]


def dialog_pieces(graphics, framed_bank, scenes=None):
    """Options information box: the generated pack's common window edges and button bank.

    These go through game.pal, not the book palette. Window and hit layout both
    use the plate dimensions, not the square symbol in the middle (0x4A5830).
    """
    from . import decisions, key_print, scene_plan, scene_print
    from .corners import soften
    palette_rows = (graphics / 'game.pal').read_text(encoding='ascii').splitlines()[3:]
    colours = [tuple(map(int,row.split())) for row in palette_rows]

    def match(rgb):
        return min(range(1,len(colours)), key=lambda i: sum((a-b)**2 for a,b in zip(rgb,colours[i])))

    ink, light, face, red, shade, cream = map(match, [(45,32,27),(247,228,181),(190,176,130),(162,27,19),(104,95,62),(251,240,212)])

    def brushed(rows, w, seed, pillow=False, dim=False):
        """Worn olive brass: one tone to a row, streaked down the columns so that any two pieces join.

        A `pillow` also turns from the light at the left to the shade at the right.
        """
        grain = Random(1928+seed)
        streak = [grain.uniform(-7, 7) for _ in range(w)]
        page = Image.new('RGB', (w, len(rows)))
        for y, tone in enumerate(rows):
            for x in range(w):
                turn = (18-52*x/w)*(.6 if dim else 1)-(16 if dim else 0) if pillow else 0
                v = streak[x]+grain.uniform(-6, 6)+turn
                page.putpixel((x, y), tuple(max(0, min(255, round(c+v))) for c in tone))
        return Image.frombytes('L', page.size, key_print.etch(page, colours))

    def imprint(image, mark, x, y, ground=None):
        # Blend coverage into the actual face colour before palette lookup.
        paper = colours[face if ground is None else ground]
        rgb = mark.getpixel((mark.width//2, mark.height//2))[:3]
        ramp = {a: match(tuple((p*(255-a) + c*a)//255 for p, c in zip(paper, rgb)))
                for _, a in mark.getchannel('A').getcolors()}
        image.paste(mark.getchannel('A').point(lambda a: ramp.get(a, face if ground is None else ground)), (x, y))

    path = graphics / 'Sprites.spr'
    frames = read_bank(path.read_bytes())
    # winframe.rs: the first title piece spans two cells; only the edges of a corner are opaque.
    for index in (0,1,2,3,4,5,6,7,16,17,18):
        left = index in (0,16,17,18)
        w,h = (68,21) if left else [(36,21),(32,21),(4,32),(4,32),(36,36),(36,36),(32,4)][index-1]
        image = Image.new('L',(w,h))
        d = ImageDraw.Draw(image)
        if left or index in (1,2):
            image.paste(brushed(TITLE, w, index))
            d.line((0,0,w-1,0),ink)
            if left or index == 1:
                x = 0 if left else w-1
                d.line((x,0,x,h-1),ink)
                d.line((abs(x-1),1,abs(x-1),h-2),light)
            d.line((0,1,w-1,1),light)
            d.line((0,h-1,w-1,h-1),ink)
            # Only corner 0x11 has a close box alone; 0x10 has a second key beside it (0x736FA0, 0x735820).
            for x in {16: (3, 21), 17: (3,)}.get(index, ()):
                d.rectangle((x,2,x+17,19), ink)
                d.rectangle((x+1,3,x+16,18), shade)
                d.line((x+1,18,x+16,18), light)
                d.line((x+16,3,x+16,18), light)
                if x == 3:
                    imprint(image, decisions.stamp(11, colour='#fbf0d4'), 6, 5, shade)
                else:
                    d.polygon([(x+5,14),(x+5,8),(x+11,14)], cream)
                    d.line((x+7,12,x+12,7), cream, 2)
        else:
            # Open-ended rails: winframe repeats these every 32 pixels,
            # sometimes overlapping a corner. Never outline the cut ends.
            if index in (3,4,5,6):
                x = 0 if index in (3,5) else w-4
                d.rectangle((x,0,x+3,h-1),ink)
                d.rectangle((x+1,0,x+2,h-1),face)
            if index in (5,6,7):
                d.rectangle((0,h-4,w-1,h-1),ink)
                start = 1 if index == 5 else 0
                end = w-2 if index == 6 else w-1
                d.rectangle((start,h-3,end,h-2),face)
                if index != 7:
                    d.line((x+1,h-4,x+2,h-4),face)
        # Trim only outside corners. The interior edges meet other pieces.
        corner = 'tl' if left else {1:'tr', 5:'bl', 6:'br'}.get(index)
        if corner:
            soften(image, [corner], cut=4)
        frames[index] = ((w,h,0,0,w,h),image.tobytes())
    path.write_bytes(framed_bank(frames))
    path = graphics / 'Buttons.spr'
    frames = read_bank(path.read_bytes())
    for index in range(16):
        w, h = scene_plan.prompt_size(index)
        down = w > 55
        spec = (w, h, -1 if down else 0, 0, w, h)
        image = Image.new('L', (w, h), face)
        image.paste(brushed([PLATE[y*len(PLATE)//(h-6)] for y in range(h-6)], w-6, index, pillow=True, dim=down), (3, 3))
        d = ImageDraw.Draw(image)
        d.rounded_rectangle((0, 0, w-1, h-1), 4, outline=red if down else ink, width=2)
        d.rounded_rectangle((2, 2, w-3, h-3), 2, outline=ink if down else light)
        soften(image)
        thumbs = 4 <= index < 12
        if scenes and (not thumbs or scene_print.has_thumbs(scenes)):
            pixels = scene_print.stamp_street(scenes, 'prompts', index, (w, h), image.tobytes(), colours)
            image = Image.frombytes('L', (w, h), pixels)
        elif thumbs:
            # A kit without the painted hands: distinguish Cancel from a red No.
            mark = decisions.stamp(22, tick=index//2 in (3, 5), muted=index//2 == 2)
            imprint(image, mark, (w-mark.width)//2, (h-mark.height)//2 + int(down))
        else:
            # A minimal kit still keeps the generated symbol on a full-size plate.
            old, pixels = frames[index]
            symbol = Image.frombytes('L', old[:2], pixels).resize((h-6, h-6), Image.Resampling.NEAREST)
            image.paste(symbol, ((w-symbol.width)//2, 3))
        frames[index] = (spec, image.tobytes())
    path.write_bytes(framed_bank(frames))


def member_board(pictures, res, places=False):
    """Read-only member list. Keep the left writing margin, bring the edge and insets inside the rings.

    With `places`, only say where the switch and its pressed key go.
    """
    from . import catalog

    def sprite(i):
        return pictures[layout.sprite_name(res, 26, i)]

    stock, switch, selected, arrow = map(sprite, (244, 247, 248, 241))
    w, h = stock.width - 32, stock.height
    board = stock.crop((0, 0, w, h))
    board.paste(stock.crop((stock.width-14, 0, stock.width, h)), (w-14, 0))
    x, y = w-switch.width, h-switch.height-6
    board.alpha_composite(switch, (x, y))
    sx, sy, n = catalog.sockets(*switch.size, 26247, 2)[0]
    pressed = x+sx+(n-selected.width)//2, y+sy+(n-selected.height)//2
    if places:
        return {247: (x, y), 248: pressed}
    board.alpha_composite(selected, pressed)
    board.alpha_composite(arrow, (x+(switch.width-arrow.width)//2, y+sy-arrow.height-18))
    return board


def dealer_bar(roll, arch):
    """Fit the brass arch to the straight sides of the notes, not the projecting knobs."""
    y = roll.height // 5
    span = roll.getchannel('A').crop((0, y, roll.width, y+1)).getbbox()
    bounds = arch.getbbox()
    if not span or not bounds:
        return None
    left, _, right, _ = span
    bar = arch.crop((bounds[0], 0, bounds[2], arch.height))
    bar = bar.resize((right-left, arch.height), Image.Resampling.BICUBIC)
    return (*bar.size, left, 0, roll.width, bar.height), bar


def mixed_stock(folder, pictures, city=False):
    manifest = Path(folder) / 'mixed.txt'
    if not manifest.is_file():
        return {}
    stock = {}
    for name in manifest.read_text(encoding='ascii').splitlines():
        if name.startswith('city/') != city:
            continue
        if name not in pictures:
            raise ValueError(f'Unknown mixed picture: {name}')
        old = _load(Path(folder) / 'stock', name)
        if old.getchannel('A').tobytes() != pictures[name].getchannel('A').tobytes():
            raise ValueError(f'Mixed art changed the mask: {name}')
        stock[name] = old
    return stock


def print_insert(image, colours, stock):
    """Never diffuse into the transparent key or the unchanged part of a rail."""
    plain = indexed(image, colours, True)
    if stock is None:
        return plain
    from blender.portraits.tab_print import print_tab
    diff = ImageChops.difference(image.convert('RGB'), stock.convert('RGB'))
    r, g, b = diff.split()
    visible = image.getchannel('A').point(lambda a: 255 if a >= 128 else 0)
    mask = ImageChops.darker(ImageChops.lighter(ImageChops.lighter(r, g), b), visible)
    return print_tab(image, image.size, [v for rgb in colours for v in rgb], mask, plain).tobytes()


def map_tint(plan):
    """Warm the plan before either print process."""
    plan = plan.convert('RGB')
    value = plan.convert('L')
    # Keep the street shadows charcoal, lifting the lighter blocks towards putty.
    paper = ImageOps.colorize(value, (0, 0, 0), (252, 239, 215), (44, 39, 34), midpoint=48, whitepoint=202)
    # The round tank and its edges take a grey-green wash. Retain the park.
    red, green, blue = plan.split()
    water = ImageChops.subtract(blue, red).point(lambda v: (v-14)*5)
    wash = ImageOps.colorize(value, (25, 40, 32), (220, 235, 224))
    park = ImageChops.subtract(green, ImageChops.lighter(red, blue)).point(lambda v: v*12)
    return Image.composite(plan, Image.composite(wash, paper, water), park)


def map_tab(image, res, frame, pixels, colours):
    """Recolour the existing drawing at native size, without training new book inks."""
    from . import trio
    box = trio.tab_box(res, frame, tab=3, file=2)
    tint = map_tint(image.crop(box))
    # No diffusion: neither the fine street grid nor the neighbouring prints should move.
    insert = Image.frombytes('L', tint.size, indexed(tint, colours, False))
    out = Image.frombytes('L', image.size, pixels)
    out.paste(insert, box, out.crop(box).point([0]+[255]*255))
    return out.tobytes()


def desk_cutouts(strip, frames):
    """Pack centred cutouts at 20 logical pixels/cm. Do not stretch to fit."""
    side = strip.height
    for i, (w, h, units, cm) in enumerate(frames):
        cell = strip.crop((i*side, 0, (i+1)*side, side))
        # Studio renders at two samples per model unit. Resize in premultiplied
        # alpha (Pillow RGBA), independently so no adjacent shadow can bleed.
        span = round(side * (layout.BOOK['800'][0]/layout.DESK_BOOK_CM) * cm / (2*units))
        x, y = (span-w)//2, (span-h)//2
        tile = cell.resize((span, span), Image.Resampling.LANCZOS).crop((x, y, x+w, y+h))
        # Some soft shadows extend beyond a tight crop.
        if frames == layout.DESK_EXTRAS and i == 3:
            # The bare tumbler casts a much wider shadow than its foot.
            # Fade the penumbra around the rim, not into a square coaster.
            mask = Image.new('L', (w, h))
            pen = ImageDraw.Draw(mask)
            for j in range(17):
                pen.ellipse((j, j, w-1-j, h-1-j), fill=round(255*j/16))
        else:
            mask = Image.new('L', (w, h), 255)
            pen = ImageDraw.Draw(mask)
            for j in range(8):
                pen.rectangle((j, j, w-1-j, h-1-j), outline=j*32)
        tile.putalpha(ImageChops.multiply(mask, tile.getchannel('A')))
        yield tile.tobytes()


def replace(root, folder, framed_bank, portraits=None, buildings=None, font_metrics=None, *,
            illustrated_trio=False, painted_trio=None, tailored_trio=None, tailored_accountant=None,
            tailored_counsel=None, tailored_rivals=None, tailored_newspaper=None, tailored_options=None,
            tailored_stats=None, tailored_map=False, pixel_tabs=False, digitized_tabs=None, opus_tabs=None):
    """Writes the kit's pictures into the pack at `root` (after the placeholder pack was generated)."""
    root = Path(root)
    from . import digitized, edges, insets, key_print, order_print, registration, scene_print, trio
    shots, orders, scenes = (sitting.load(folder) for sitting in (key_print, order_print, scene_print))
    if pixel_tabs or opus_tabs is not None:
        from . import pixel_tabs as pixel, tab_sitting
        sitting = None if opus_tabs is None else tab_sitting.load(opus_tabs)
        # A set switch can be appended to the usual review options. No
        # painted masters (or external headline font) are needed in this mode.
        illustrated_trio = tailored_map = False
        painted_trio = tailored_trio = tailored_accountant = tailored_counsel = None
        tailored_rivals = tailored_newspaper = tailored_stats = tailored_options = None
    if tailored_trio is not None:
        from . import tailors
        master = tailors.illustration(tailored_trio)
    elif painted_trio is not None:
        from . import oils
        master = oils.finish(painted_trio)
    else:
        master = trio.illustration() if illustrated_trio else None
    tabs = {}
    if master is not None:
        tabs[0, 1] = master
    if tailored_accountant is not None:
        from . import accountant
        tabs[0, 2] = accountant.illustration(tailored_accountant)
    if tailored_counsel is not None:
        from . import counsel, scales
        artist = scales if tailored_counsel in scales.CROPS else counsel
        tabs[0, 3] = artist.illustration(tailored_counsel)
    if tailored_rivals is not None:
        from . import rivals, truce
        artist = truce if tailored_rivals in truce.CROPS else rivals
        tabs[0, 4] = artist.illustration(tailored_rivals)
    if tailored_newspaper is not None:
        from . import extra
        tabs[2, 1] = extra.illustration(tailored_newspaper)
    if tailored_stats is not None:
        from . import stats
        tabs[2, 2] = stats.illustration(tailored_stats)
    if tailored_options is not None:
        from . import strongbox
        tabs[2, 4] = strongbox.illustration(tailored_options)
    pictures = {name: _load(folder, name) for name in layout.all_names()}
    stock = mixed_stock(folder, pictures)
    insets.decorate(pictures, portraits, buildings, stock)
    samples = {**pictures, **stock}
    # New key silhouettes and the Help cutout keep the old palette samples,
    # so a change of shape cannot recolour an unrelated page.
    samples_dir = Path(folder) / 'palette'
    help_marks = set()
    for res in layout.SETS:
        for sample in (samples_dir / res).glob('f*.png'):
            name = sample.relative_to(samples_dir).as_posix()
            if name in samples:
                samples[name] = _load(samples_dir, name)
                if name in (layout.sprite_name(res, 2, i) for i in (121, 122)):
                    help_marks.add(name)
    organiser = [samples[layout.book_name(r)] for r in layout.SETS]
    organiser += [samples[layout.sprite_name(r, f, i)] for r in layout.SETS for f, i in layout.SPRITES[r]]
    organiser += [samples[layout.sprite_name(r, f, i)] for r in layout.SETS for f, i in layout.page_sprites(r)]
    # Give the small colourful illustrations a voice alongside the much larger paper backgrounds.
    accents = [image for image in organiser if max(image.size) <= 96]
    # These narrow strokes would otherwise be averaged into the felt and skin tones.
    # The four text inks stay separate, so this does not brighten text on paper.
    ribbons = {2: (229, 34, 25), 5: (20, 174, 78), 6: (38, 108, 226), 7: (247, 156, 16)}
    book_fixed = {0: BOOK_KEY, **ribbons, **BOOK_FIXED, **press_type.EDGES}
    book_colours = palette(organiser + accents*2, book_fixed)
    ratings = {layout.sprite_name(res, 2, i) for res in layout.SETS for i in layout.ATTRIBUTES} & stock.keys()
    rating_colours, twins = attribute_inks(book_colours, [pictures[name] for name in sorted(ratings)], book_fixed)
    spare = SPARE - book_fixed.keys()
    shared, order_colours, moved = order_print.inks(orders, rating_colours, spare, book_fixed, twins)
    final, last = scene_print.inks(scenes, shared, spare, book_fixed, twins.translate(moved))
    # Print every ordinary page from the trained palette, then move it once through all the
    # tables. A set of scenes is printed after its own step and needs only the later ones.
    moved = moved.translate(last)
    ordinary = twins.translate(moved)
    for res in layout.SETS:
        folder_out = root / 'Graphics' / 'Interface' / res
        w, h = layout.BOOK[res]
        (folder_out / 'Newspaper.bmp').write_bytes(bmp(w, h, final,
                                                      indexed(pictures[layout.book_name(res)], book_colours, False).translate(ordinary)))
        # The old city still fades into the paper on the small diplomacy
        # card. Replace just that print, retaining the kit's palette samples.
        city_key = layout.sprite_name(res, 25, 1)
        pictures[city_key] = insets.skyline(pictures[city_key].size)
        if res == '640':
            # It fills the whole height above the boxes: let the card's bright upper rim show through.
            pictures[city_key].paste((0, 0, 0, 0), (0, 0, pictures[city_key].width, 3))
        stock.pop(city_key, None)
        board = member_board(pictures, res)
        size = (*board.size, 0, 0, *board.size)
        old = member_board(samples, res) if layout.sprite_name(res, 26, 248) in stock else None
        pixels = bytes(print_insert(board, book_colours, old)).translate(ordinary)
        if scenes:
            # The same painted keys as on the interactive clipboard.
            pixels = scene_print.stamp_board(scenes, res, 26, member_board(pictures, res, places=True), board.size, pixels, final)
        (folder_out / 'MemberBoard.spr').write_bytes(framed_bank([(size, pixels)]))
        # The read-only member panel above has no page clip. Fit only the
        # interactive clipboard, keeping palette samples at their old sizes.
        for i in (247, 249, 251):
            key = layout.sprite_name(res, 26, i)
            pictures[key] = insets.fit_building_switch(pictures[key], res, i)
            if key in stock:
                stock[key] = insets.fit_building_switch(stock[key], res, i)
        target = folder_out / 'DealerBar.spr'
        fitted = dealer_bar(pictures[layout.sprite_name(res, 0, 97)], pictures[layout.sprite_name(res, 1, 27)])
        if fitted:
            size, bar = fitted
            target.write_bytes(framed_bank([(size, indexed(bar, book_colours, True).translate(ordinary))]))
        else:
            target.unlink(missing_ok=True)
        shadow = Path(folder) / res / 'jail-shadow.png'
        target = folder_out / 'JailShadow.spr'
        if shadow.is_file():
            with Image.open(shadow) as shade:
                if shade.size != pictures[layout.sprite_name(res, 0, 28)].size or shade.mode != 'L':
                    raise ValueError(f'{shadow}: expected a portrait-sized greyscale shadow')
                size = (*shade.size, 0, 0, *shade.size)
                target.write_bytes(framed_bank([(size, shade.tobytes())]))
        else:
            target.unlink(missing_ok=True)
        outline = Path(folder) / res / 'star-outline.png'
        target = folder_out / 'StarOutline.spr'
        if outline.is_file():
            with Image.open(outline) as star:
                if star.size != layout.page_sprites(res)[1, 3][:2]:
                    raise ValueError(f'{outline}: expected a full rating cell')
                size = (*star.size, 0, 0, *star.size)
                target.write_bytes(framed_bank([(size, indexed(star.convert('RGBA'), book_colours, True).translate(ordinary))]))
        else:
            target.unlink(missing_ok=True)
        replaced = {**layout.SPRITES[res], **layout.page_sprites(res)}
        # Print the bound right leaf first: its indexed margin also lies over the map.
        paper = None
        for file in [3, *sorted({f for f, _ in replaced} - {3})]:
            path = folder_out / layout.FILE_NAMES[file]
            if not path.is_file():
                raise FileNotFoundError(f'{path}: run the placeholder pack first (make_art_pack.py does)')
            records = read_bank(path.read_bytes())
            for (f, i), (sw, sh, sx, sy) in replaced.items():
                if f == file:
                    name = layout.sprite_name(res, f, i)
                    pixels = print_insert(pictures[name], rating_colours if name in ratings else book_colours,
                                          stock.get(name))
                    if shots and f != 0:
                        pixels = key_print.stamp(shots, res, f, i, (sw, sh), pixels, book_colours)
                    top = (f in (0, 2) and 0 <= i <= 4) or (f == 2 and i in (121, 122))
                    if top and opus_tabs is not None:
                        pixels = tab_sitting.stamp(sitting, res, f, i, pixels, book_colours)
                    elif name in help_marks and not pixel_tabs:
                        pixels = digitized.help_mark(pictures[name], book_colours, digitized_tabs or 'medium')
                    elif top and digitized_tabs:
                        sources = tabs
                        if tailored_map and f == 2 and i in (0, 3):
                            box = trio.tab_box(res, i, tab=3, file=2)
                            sources = {**tabs, (2, 3): map_tint(pictures[name].crop(box))}
                        pixels = digitized.stamp(pictures[name], res, f, i, pixels, book_colours,
                                                 sources, digitized_tabs)
                    elif top and pixel_tabs:
                        # The optional flat drawing still fits the old square socket.
                        if name in help_marks:
                            pixels = indexed(samples[name], book_colours, True)
                        pixels = pixel.stamp(res, f, i, pixels, book_colours)
                    elif top:
                        for (bank, tab), drawing in tabs.items():
                            if f == bank and i in (0, tab):
                                pixels = trio.stamp(drawing, res, i, pixels, book_colours, tab=tab, file=f)
                        if tailored_map and f == 2 and i in (0, 3):
                            pixels = map_tab(pictures[name], res, i, pixels, book_colours)
                    pixels = bytes(pixels).translate(moved if name in ratings else ordinary)
                    if orders:
                        pixels = order_print.stamp(orders, res, f, i, pixels, order_colours, last)
                    if scenes:
                        pixels = scene_print.stamp(scenes, res, f, i, pixels, final,
                                                   fitted_switch=f == 26 and i in (247, 249, 251))
                    if shots and f == 0:    # the staff keys need the bright yellow that the later scenes bring
                        pixels = key_print.stamp(shots, res, f, i, (sw, sh), pixels, final)
                    # Last of all: smooth rims for every round key, whoever drew it.
                    pixels = edges.finish(res, f, i, (sw, sh), pixels, final)
                    records[i] = ((sw, sh, sx, sy, sw, sh), pixels)
            if file == 3 and layout.sprite_name(res, 3, 0) in stock:
                paper = registration.image(records[0])
            elif paper is not None and file in registration.ORDER_STRIPS:
                registration.native_order_margin(records, res, file, paper)
            path.write_bytes(framed_bank(records))
    city_pieces(root, folder, framed_bank, scenes)
    dialog_pieces(root / 'Graphics', framed_bank, scenes)
    from . import window_type
    for name, bank in window_type.banks(framed_bank, font_metrics):
        (root / name).write_bytes(bank)
    for res in layout.SETS:
        path = root / 'Graphics' / 'Interface' / res / 'Font.spr'
        path.write_bytes(window_type.book_bank(framed_bank, res, font_metrics))
    interface = root / 'Graphics' / 'Interface' / '800'
    for role in press_type.FACES:
        (interface / f'SP_{role}_FONT.spr').write_bytes(press_type.bank(role, framed_bank))
    desk = pictures[layout.DESK_NAME]
    desk_colours = palette([desk], {0: BOOK_KEY})
    w, h = layout.DESK
    (interface / 'Newspaper1024.bmp').write_bytes(bmp(w, h, desk_colours, indexed(desk, desk_colours, False)))
    target = interface / 'Desk.bmp'
    if (Path(folder) / layout.DESK_WIDE_NAME).is_file():
        # Opaque, with no shared inks or key. Keep all 256 shades for the subtle grain.
        surface = _load(folder, layout.DESK_WIDE_NAME).convert('RGB')
        surface.quantize(colors=256, method=Image.Quantize.MEDIANCUT).save(target)
    else:
        target.unlink(missing_ok=True)
    # Keep soft shadows and highlights out of the book palette. The layers
    # are optional, including when rebuilding into an older pack directory.
    for name, source, frames in [('DeskProps.rgba', layout.DESK_PROPS_NAME, layout.DESK_PROPS),
                                 ('DeskClutter.rgba', layout.DESK_CLUTTER_NAME, layout.DESK_CLUTTER),
                                 ('DeskExtras.rgba', layout.DESK_EXTRAS_NAME, layout.DESK_EXTRAS)]:
        props = interface / name
        if target.is_file() and (Path(folder) / source).is_file():
            props.write_bytes(b''.join(desk_cutouts(_load(folder, source), frames)))
        else:
            props.unlink(missing_ok=True)
    buttons = [pictures[layout.menu_button_name(i)] for i in range(len(layout.MENU_BUTTONS))]
    main, page = pictures[layout.MENU_MAIN_NAME], pictures[layout.MENU_PAGE_NAME]
    flags = {i: pictures[layout.flag_name(i)] for i in layout.flags()} if layout.flags_covered() else {}
    backdrops = {layout.MAIN_MENU: main}
    for filename, key in layout.MENU_PAGES.items():
        name = layout.menu_page_name(key)
        if (Path(folder) / name).is_file():
            backdrops[filename] = _load(folder, name)
    # Reserve saturated choices for the run-time colour selector, even with a mostly brown scene.
    swatches = {8: (196, 15, 18), 9: (12, 185, 48), 10: (20, 59, 169), 11: (222, 148, 14)}
    # The felt and wood dominate the histogram. Keep the small enabled / disabled buttons neutral.
    silver = {i: (v+3, v, v-4) for i, v in enumerate((124, 136, 149, 189, 200, 210, 222), 12)}
    # A single swatch cannot convey a silk fold, especially in blue (little blue elsewhere).
    # Allocate a short ramp from each actual ribbon, so custom kits retain their own hues.
    folds = {}
    for i in range(4):
        pixels = _opaque_pixels([image for index, image in flags.items() if index//2 % 4 == i])
        if not pixels:
            continue
        flag = Image.frombytes('RGB', (len(pixels)//3, 1), pixels)
        ramp = flag.quantize(colors=5, dither=Image.Dither.NONE).getpalette()[:15]
        for j in range(0, len(ramp), 3):
            folds[20 + 5*i + j//3] = tuple(ramp[j:j+3])
    menu_colours = palette([page, *backdrops.values(), *buttons, *flags.values()],
                           {0: MENU_KEY, **NEUTRAL, **swatches, **silver, **folds})
    menu = root / 'Graphics' / 'Menu'
    w, h = layout.MENU_SIZE
    paths = set(menu.glob('*.bmp')) | {menu / name for name in layout.NOTICES if name in backdrops}
    for path in sorted(paths):
        picture = backdrops.get(path.name, page)
        path.write_bytes(bmp(w, h, menu_colours, screened(picture, menu_colours, {*swatches, *folds})))
        # Keep the BMP for its shared control palette. The printed menu can
        # show the studio backdrop without magnifying the dither pattern.
        if path.name in backdrops:
            path.with_suffix('.rgb').write_bytes(picture.convert('RGB').tobytes())
        else:
            path.with_suffix('.rgb').unlink(missing_ok=True)
    records = [((bw, bh, 0, 0, bw, bh), indexed(image, menu_colours, True))
               for (bw, bh, _), image in zip(layout.MENU_BUTTONS, buttons)]
    records = [(size, scene_print.stamp_street(scenes, 'menu', i, size[:2], pixels, menu_colours)) for i, (size, pixels) in enumerate(records)]
    (menu / 'Menu Buttons.spr').write_bytes(framed_bank(records))
    if flags:
        sizes = layout.flags()
        (menu / layout.FLAGS_FILE).write_bytes(framed_bank([
            ((*sizes[i][:4], *sizes[i][:2]), scene_print.stamp_street(scenes, 'flags', i, sizes[i][:2], indexed(flags[i], menu_colours, True), menu_colours))
            for i in sorted(flags)]))
    return rating_colours, menu_colours
