# SPDX-License-Identifier: GPL-3.0-or-later
"""Put the interface kit's PNGs into a generated pack (Pillow only).

The organiser gets a book, desk, two sets of page banks, card and display lettering, and window trim.
The front end gets page backgrounds, buttons and flags.

Palettes: the organiser draws every sprite and its text through the book's palette (`Newspaper.bmp`), and its text
records name palette slots for their ink. Those slots get our own ink colours (INKS); 32 and 192 remain neutral,
while 255 is the newspaper's own ink. Four accents keep the small hatbands distinct. Other slots come from one colour
reduction (median cut, no dithering) of every organiser picture, shared by both sets. The menu pages share one
palette of their own, because the button bank is drawn through each page's palette.
"""
import struct
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageOps

from . import layout, press_type

# Text ink slots of the organiser's records (org_art.rs `ink`) and the colours we give them.
INKS = {
    1: (22, 16, 12),      # plain glyph colour
    8: (17, 87, 45),     # gang ink, second colour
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
    188: (143, 26, 42),   # gang ink, first colour
    209: (117, 60, 5),  # gang ink, fourth colour
    227: (28, 62, 135),  # gang ink, third colour
    # Further slots named by text records of cards and pages that the page views do not open (a scan of the
    # record sets for text records); all get dark inks that read on the paper.
    3: (30, 28, 26), 4: (92, 24, 22), 13: (24, 48, 88), 18: (36, 68, 40), 19: (86, 62, 22), 179: (124, 30, 28),
    181: (62, 42, 30), **{slot: (40 + 4 * (slot - 109), 34, 28) for slot in range(109, 121)},
}
# Slot 255 is the colour of the newspaper and organiser fonts' own pixels (records with fg = bg = 255); it is ink.
BOOK_FIXED = {**{k: v for k, v in {32: (52, 46, 40), 192: (150, 140, 120)}.items()}, **INKS, 255: (24, 18, 14)}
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


def city_pieces(root, folder, framed_bank):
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
    # layer-one fill still uses game.pal, not the book or symbol palette.
    # Give selectable lots a muted jade wash instead of placeholder white.
    fixed[0xE3] = (86, 141, 126)
    # Shared list: dark text and a reversed hover row on warm stock.
    fixed.update({0x88: (44, 38, 32), 0xA8: (217, 200, 169), 0xFB: (250, 239, 210)})
    pictures = {layout.city_name(bank, i): im for bank, frames in banks.items() for i, im in enumerate(frames)}
    stock = mixed_stock(folder, pictures, city=True)
    colours = palette([stock.get(name, im) for name, im in pictures.items()], {**fixed, 0: BOOK_KEY})
    for name, images in banks.items():
        records = []
        for spec, image in zip(layout.CITY[name], images):
            w, h = spec[:2]
            x, y = spec[2:] or (0, 0)
            old = stock.get(layout.city_name(name, len(records)))
            records.append(((w, h, x, y, w, h), print_insert(image, colours, old)))
        (root / name).write_bytes(framed_bank(records))
    colours[0] = base[0]
    path.write_text('JASC-PAL\n0100\n256\n' + ''.join('%d %d %d\n' % rgb for rgb in colours), encoding='ascii')


def dialog_pieces(graphics, framed_bank):
    """Options information box: the generated pack's common window edges and button bank.

    These go through game.pal, not the book palette. Keep unrelated frames and button hit sizes.
    """
    from .corners import soften
    palette_rows = (graphics / 'game.pal').read_text(encoding='ascii').splitlines()[3:]
    colours = [tuple(map(int,row.split())) for row in palette_rows]

    def match(rgb):
        return min(range(1,len(colours)), key=lambda i: sum((a-b)**2 for a,b in zip(rgb,colours[i])))

    ink, light, face, red = map(match, [(45,32,27),(247,228,181),(218,193,145),(162,27,19)])
    rim = match(tuple((2*r+b)//3 for r, b in zip(colours[red], colours[face])))
    path = graphics / 'Sprites.spr'
    frames = read_bank(path.read_bytes())
    # winframe.rs: the first title piece spans two cells; only the edges of a corner are opaque.
    for index in (0,1,2,3,4,5,6,7,16,17,18):
        left = index in (0,16,17,18)
        w,h = (68,21) if left else [(36,21),(32,21),(4,32),(4,32),(36,36),(36,36),(32,4)][index-1]
        image = Image.new('L',(w,h))
        d = ImageDraw.Draw(image)
        if left or index in (1,2):
            d.rectangle((0,0,w-1,h-1),face)
            d.line((0,0,w-1,0),light)
            d.line((0,1,w-1,1),light)
            d.line((0,h-2,w-1,h-2),ink)
            d.line((0,h-1,w-1,h-1),face)
            if left and index != 18:
                d.rounded_rectangle((3,2,19,18),2,outline=ink)
                # The box is 17 pixels square. An even-width Pillow line favours
                # one side; reflect the same ink about both axes of the centre.
                for dy in range(-5, 6):
                    for dx in range(-5, 6):
                        distance = abs(abs(dx) - abs(dy))
                        if distance <= 1:
                            d.point((11+dx, 10+dy), red if distance == 0 else rim)
        else:
            if index in (3,4,5,6):
                x = 0 if index in (3,5) else w-4
                d.rectangle((x,0,x+3,h-1),face,outline=ink)
            if index in (5,6,7):
                d.rectangle((0,h-4,w-1,h-1),face,outline=ink)
        # Trim only outside corners. The interior edges meet other pieces.
        corner = 'tl' if left else {1:'tr', 5:'bl', 6:'br'}.get(index)
        if corner:
            soften(image, [corner], cut=4)
        frames[index] = ((w,h,0,0,w,h),image.tobytes())
    path.write_bytes(framed_bank(frames))
    path = graphics / 'Buttons.spr'
    frames = read_bank(path.read_bytes())
    for index in range(4,12):
        spec,_ = frames[index]
        image = Image.new('L',spec[:2],face)
        d = ImageDraw.Draw(image)
        d.rounded_rectangle((0,0,31,31),4,outline=ink,width=2)
        d.rounded_rectangle((2,2,29,29),2,outline=red if index%2 else light,width=2)
        soften(image)
        if index//2 == 2:
            d.line((23,16,7,16,14,8),ink,width=3)
            d.line((7,16,14,24),ink,width=3)
        elif index//2 == 4:
            d.line((8,8,23,23),red,width=4)
            d.line((23,8,8,23),red,width=4)
        else:
            d.line((6,16,13,23,25,8),ink,width=4)
        frames[index] = (spec,image.tobytes())
    path.write_bytes(framed_bank(frames))


def member_board(pictures, res):
    """Read-only member list. Keep the left writing margin, bring the edge and insets inside the rings."""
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
    board.alpha_composite(selected, (x+sx+(n-selected.width)//2, y+sy+(n-selected.height)//2))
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
        span = round(side * (layout.BOOK['800'][0]/40) * cm / (2*units))
        x, y = (span-w)//2, (span-h)//2
        tile = cell.resize((span, span), Image.Resampling.LANCZOS).crop((x, y, x+w, y+h))
        # Some soft shadows extend beyond a tight crop.
        mask = Image.new('L', (w, h), 255)
        pen = ImageDraw.Draw(mask)
        for j in range(8):
            pen.rectangle((j, j, w-1-j, h-1-j), outline=j*32)
        tile.putalpha(ImageChops.multiply(mask, tile.getchannel('A')))
        yield tile.tobytes()


def replace(root, folder, framed_bank, portraits=None, buildings=None, font_metrics=None, *,
            illustrated_trio=False, painted_trio=None, tailored_trio=None, tailored_accountant=None,
            tailored_counsel=None, tailored_rivals=None, tailored_newspaper=None, tailored_options=None,
            tailored_stats=None, tailored_map=False, pixel_tabs=False, digitized_tabs=None):
    """Writes the kit's pictures into the pack at `root` (after the placeholder pack was generated)."""
    root = Path(root)
    from . import digitized, insets, trio
    if pixel_tabs:
        from . import pixel_tabs as pixel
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
    # The new Help cutout has no plate. Its palette-only sample preserves
    # every other picture without relaxing the mixed-insert mask checks.
    help_marks = set()
    for res in layout.SETS:
        for frame in (121, 122):
            name = layout.sprite_name(res, 2, frame)
            if (Path(folder) / 'palette' / name).is_file():
                samples[name] = _load(Path(folder) / 'palette', name)
                help_marks.add(name)
    organiser = [samples[layout.book_name(r)] for r in layout.SETS]
    organiser += [samples[layout.sprite_name(r, f, i)] for r in layout.SETS for f, i in layout.SPRITES[r]]
    organiser += [samples[layout.sprite_name(r, f, i)] for r in layout.SETS for f, i in layout.page_sprites(r)]
    # Give the small colourful illustrations a voice alongside the much larger paper backgrounds.
    accents = [image for image in organiser if max(image.size) <= 96]
    # These narrow strokes would otherwise be averaged into the felt and skin tones.
    # The four text inks stay separate, so this does not brighten text on paper.
    ribbons = {2: (229, 34, 25), 5: (20, 174, 78), 6: (38, 108, 226), 7: (247, 156, 16)}
    book_colours = palette(organiser + accents*2, {0: BOOK_KEY, **ribbons, **BOOK_FIXED, **press_type.EDGES})
    for res in layout.SETS:
        folder_out = root / 'Graphics' / 'Interface' / res
        w, h = layout.BOOK[res]
        (folder_out / 'Newspaper.bmp').write_bytes(bmp(w, h, book_colours, indexed(pictures[layout.book_name(res)], book_colours, False)))
        board = member_board(pictures, res)
        size = (*board.size, 0, 0, *board.size)
        old = member_board(samples, res) if layout.sprite_name(res, 26, 248) in stock else None
        (folder_out / 'MemberBoard.spr').write_bytes(framed_bank([(size, print_insert(board, book_colours, old))]))
        target = folder_out / 'DealerBar.spr'
        fitted = dealer_bar(pictures[layout.sprite_name(res, 0, 97)], pictures[layout.sprite_name(res, 1, 27)])
        if fitted:
            size, bar = fitted
            target.write_bytes(framed_bank([(size, indexed(bar, book_colours, True))]))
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
                target.write_bytes(framed_bank([(size, indexed(star.convert('RGBA'), book_colours, True))]))
        else:
            target.unlink(missing_ok=True)
        replaced = {**layout.SPRITES[res], **layout.page_sprites(res)}
        for file in sorted({f for f, _ in replaced}):
            path = folder_out / layout.FILE_NAMES[file]
            if not path.is_file():
                raise FileNotFoundError(f'{path}: run the placeholder pack first (make_art_pack.py does)')
            records = read_bank(path.read_bytes())
            for (f, i), (sw, sh, sx, sy) in replaced.items():
                if f == file:
                    name = layout.sprite_name(res, f, i)
                    pixels = print_insert(pictures[name], book_colours, stock.get(name))
                    top = (f in (0, 2) and 0 <= i <= 4) or (f == 2 and i in (121, 122))
                    if name in help_marks and not pixel_tabs:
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
                    records[i] = ((sw, sh, sx, sy, sw, sh), pixels)
            path.write_bytes(framed_bank(records))
    city_pieces(root, folder, framed_bank)
    dialog_pieces(root / 'Graphics', framed_bank)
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
    # Keep soft shadows and highlights out of the book palette. Both layers
    # are optional, including when rebuilding into an older pack directory.
    for name, source, frames in [('DeskProps.rgba', layout.DESK_PROPS_NAME, layout.DESK_PROPS),
                                 ('DeskClutter.rgba', layout.DESK_CLUTTER_NAME, layout.DESK_CLUTTER)]:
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
        path.write_bytes(bmp(w, h, menu_colours, indexed(picture, menu_colours, False)))
    records = [((bw, bh, 0, 0, bw, bh), indexed(image, menu_colours, True))
               for (bw, bh, _), image in zip(layout.MENU_BUTTONS, buttons)]
    (menu / 'Menu Buttons.spr').write_bytes(framed_bank(records))
    if flags:
        sizes = layout.flags()
        (menu / layout.FLAGS_FILE).write_bytes(framed_bank([((sizes[i][0], sizes[i][1], sizes[i][2], sizes[i][3], sizes[i][0], sizes[i][1]),
                                                             indexed(flags[i], menu_colours, True)) for i in sorted(flags)]))
    return book_colours, menu_colours
