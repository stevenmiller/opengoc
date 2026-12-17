# SPDX-License-Identifier: GPL-3.0-or-later
"""Put the interface kit's PNGs into a generated pack (Pillow only).

The organiser gets a book, desk, two sets of page banks, card and display lettering, and window trim.
The front end gets page backgrounds, buttons and flags.

Palettes: the organiser draws every sprite and its text through the book's palette (`Newspaper.bmp`), and its text
records name palette slots for their ink. Those slots get our own ink colours (INKS); 32 and 192 remain neutral,
while 255 is the newspaper's own ink. All other slots come from one colour
reduction (median cut, no dithering) of every organiser picture, shared by both sets. The menu pages share one
palette of their own, because the button bank is drawn through each page's palette.
"""
import struct
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

from . import layout

# Text ink slots of the organiser's records (org_art.rs `ink`) and the colours we give them.
INKS = {
    1: (22, 16, 12),      # plain glyph colour
    8: (26, 114, 50),     # gang ink, second colour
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
    188: (192, 40, 56),   # gang ink, first colour
    209: (163, 90, 8),  # gang ink, fourth colour
    227: (33, 77, 162),  # gang ink, third colour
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


def dialog_pieces(graphics, framed_bank):
    """Options information box: the generated pack's common window edges and button bank.

    These go through game.pal, not the book palette. Keep unrelated frames and button hit sizes.
    """
    palette_rows = (graphics / 'game.pal').read_text(encoding='ascii').splitlines()[3:]
    colours = [tuple(map(int,row.split())) for row in palette_rows]

    def match(rgb):
        return min(range(1,len(colours)), key=lambda i: sum((a-b)**2 for a,b in zip(rgb,colours[i])))

    ink, light, face, red = map(match, [(45,32,27),(247,228,181),(192,163,104),(162,27,19)])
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
            d.line((0,h-1,w-1,h-1),ink)
            if left and index != 18:
                d.rectangle((3,2,19,18),outline=ink)
                for a,b in [(6,16),(16,6)]:
                    d.line((a,6,b,16),red,width=2)
        else:
            if index in (3,4,5,6):
                x = 0 if index in (3,5) else w-4
                d.rectangle((x,0,x+3,h-1),face,outline=ink)
            if index in (5,6,7):
                d.rectangle((0,h-4,w-1,h-1),face,outline=ink)
        frames[index] = ((w,h,0,0,w,h),image.tobytes())
    path.write_bytes(framed_bank(frames))
    path = graphics / 'Buttons.spr'
    frames = read_bank(path.read_bytes())
    for index in range(4,12):
        spec,_ = frames[index]
        image = Image.new('L',spec[:2],face)
        d = ImageDraw.Draw(image)
        d.rectangle((0,0,31,31),outline=ink,width=2)
        d.rectangle((2,2,29,29),outline=red if index%2 else light,width=2)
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


def card_type(framed_bank):
    """Add a lower case to the pack's capitals. Five dots wide, with room for descenders."""
    from make_placeholder_pack import glyph_bank
    _, glyphs = glyph_bank(255)
    # Each row is a five-bit pen mask. The baseline is row seven; some letters start two rows earlier.
    letters = {
        'a': [14, 1, 15, 17, 15], 'b': [16, 16, 30, 17, 17, 17, 30],
        'c': [15, 16, 16, 16, 15], 'd': [1, 1, 15, 17, 17, 17, 15],
        'e': [14, 17, 31, 16, 14], 'f': [6, 9, 8, 30, 8, 8, 8],
        'g': [15, 17, 17, 17, 15, 1, 14], 'h': [16, 16, 30, 17, 17, 17, 17],
        'i': [4, 0, 12, 4, 4, 4, 14], 'j': [2, 0, 6, 2, 2, 2, 2, 18, 12],
        'k': [16, 16, 18, 20, 24, 20, 18], 'l': [12, 4, 4, 4, 4, 4, 14],
        'm': [26, 21, 21, 21, 21], 'n': [30, 17, 17, 17, 17],
        'o': [14, 17, 17, 17, 14], 'p': [30, 17, 17, 17, 30, 16, 16],
        'q': [15, 17, 17, 17, 15, 1, 1], 'r': [22, 25, 16, 16, 16],
        's': [15, 16, 14, 1, 30], 't': [8, 8, 30, 8, 8, 9, 6],
        'u': [17, 17, 17, 17, 15], 'v': [17, 17, 17, 10, 4],
        'w': [17, 17, 21, 21, 10], 'x': [17, 10, 4, 10, 17],
        'y': [17, 17, 17, 17, 15, 1, 14], 'z': [31, 2, 4, 8, 31],
    }
    records = []
    for code, (w, h, mask) in enumerate(glyphs):
        ch = chr(code)
        if ch in letters:
            rows = letters[ch]
            y = (10 if ch in 'gjpqy' else 8) - len(rows)
            letter = Image.new('L', (5, 10))
            for j, row in enumerate(rows):
                for i in range(5):
                    if row & (16 >> i):
                        letter.putpixel((i, j+y), 255)
        else:
            letter = Image.frombytes('L', (w,h), mask).crop((0,0,5,10))
        bounds = letter.getbbox()
        if bounds:
            letter = letter.crop((bounds[0], 0, bounds[2], 10))
        records.append(((*letter.size, 0, 0, *letter.size), letter.tobytes()))
    return framed_bank(records)


def display_type(framed_bank, width, height):
    """Condensed display sizes of the pack's own lettering, never an installed font."""
    from make_placeholder_pack import glyph_bank
    _, glyphs = glyph_bank(255)
    records = []
    for w,h,mask in glyphs:
        letter = Image.frombytes('L',(w,h),mask)
        enlarged = letter.resize((width,height),Image.Resampling.BILINEAR)
        # Strengthen verticals without closing counters or joining adjacent letters.
        enlarged = enlarged.filter(ImageFilter.MaxFilter(3))
        enlarged.paste(0, (width-1, 0, width, height))
        pixels = enlarged.point(lambda value: 255 if value >= 144 else 0).tobytes()
        records.append(((width,height,0,0,width,height),pixels))
    return framed_bank(records)


def replace(root, folder, framed_bank):
    """Writes the kit's pictures into the pack at `root` (after the placeholder pack was generated)."""
    root = Path(root)
    pictures = {name: _load(folder, name) for name in layout.all_names()}
    organiser = [pictures[layout.book_name(r)] for r in layout.SETS]
    organiser += [pictures[layout.sprite_name(r, f, i)] for r in layout.SETS for f, i in layout.SPRITES[r]]
    organiser += [pictures[layout.sprite_name(r, f, i)] for r in layout.SETS for f, i in layout.page_sprites(r)]
    # Give the small colourful illustrations a voice alongside the much larger paper backgrounds.
    accents = [image for image in organiser if max(image.size) <= 96]
    book_colours = palette(organiser + accents*2, {0: BOOK_KEY, **BOOK_FIXED})
    for res in layout.SETS:
        folder_out = root / 'Graphics' / 'Interface' / res
        w, h = layout.BOOK[res]
        (folder_out / 'Newspaper.bmp').write_bytes(bmp(w, h, book_colours, indexed(pictures[layout.book_name(res)], book_colours, False)))
        replaced = {**layout.SPRITES[res], **layout.page_sprites(res)}
        for file in sorted({f for f, _ in replaced}):
            path = folder_out / layout.FILE_NAMES[file]
            if not path.is_file():
                raise FileNotFoundError(f'{path}: run the placeholder pack first (make_art_pack.py does)')
            records = read_bank(path.read_bytes())
            for (f, i), (sw, sh, sx, sy) in replaced.items():
                if f == file:
                    image = pictures[layout.sprite_name(res, f, i)]
                    records[i] = ((sw, sh, sx, sy, sw, sh), indexed(image, book_colours, True))
            path.write_bytes(framed_bank(records))
    dialog_pieces(root / 'Graphics', framed_bank)
    # The compact view uses the common UI font, but shares the 800 display faces.
    # Keep the common and article fonts (and article pagination) unchanged.
    interface = root / 'Graphics' / 'Interface' / '800'
    (interface / 'Font.spr').write_bytes(card_type(framed_bank))
    for role, width, height in [('TITLE',16,25), ('HEADLINE',14,32)]:
        (interface / f'SP_{role}_FONT.spr').write_bytes(display_type(framed_bank,width,height))
    desk = pictures[layout.DESK_NAME]
    desk_colours = palette([desk], {0: BOOK_KEY})
    w, h = layout.DESK
    (root / 'Graphics' / 'Interface' / '800' / 'Newspaper1024.bmp').write_bytes(bmp(w, h, desk_colours, indexed(desk, desk_colours, False)))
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
    for path in sorted(menu.glob('*.bmp')):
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
