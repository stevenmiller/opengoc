# SPDX-License-Identifier: GPL-3.0-or-later
"""Finish the book's replaceable keys after making the shared ink samples."""
import math

import numpy as np
from PIL import Image, ImageDraw, ImageEnhance, ImageFilter, ImageOps

import catalog
import decisions
import enamel
import kit
import layout
import pieces
import verbs


def socket(side, subject=None, pressed=False, circular=False, *, black=False):
    """Shallow inset squares, raised circular fittings and a red selection lip."""
    n = side * 4
    face = Image.new('RGBA', (n, n), kit.SECTION)
    draw = ImageDraw.Draw(face)
    if circular:
        rim = ((0, '#655d49', '#383329'), (4, '#fff6cd', '#897b53'),
               (9, '#cec7a4', '#ece4c5'))
    else:
        # Two fine opposed edges, not a second raised button beneath
        # every empty slot. The outer rule belongs to the whole column.
        rim = ((0, '#a49a78', '#fff7d5'), (4, '#d8ceac', '#f7edc8'))
    for inset, light, dark in rim:
        if pressed:
            light, dark = '#a11513', '#e73b21'
        end = n-1-inset
        radius = max(1, 6-inset)
        if circular:
            draw.ellipse((inset, inset, end, end), dark)
            draw.pieslice((inset, inset, end, end), 135, 315, light)
        else:
            draw.rounded_rectangle((inset, inset, end, end), radius, dark)
            draw.rounded_rectangle((inset, inset, end-2, end-2), radius, light)
    inner = n-26
    well = Image.linear_gradient('L').resize((inner, inner))
    ivory = Image.new('RGBA', well.size, '#fff9e3' if circular else '#d5cba9')
    ivory.paste('#d1c69e' if circular else '#eae1c3', (0, 0, inner, inner), well)
    if black:
        # The three resource switches are ink on flat stock, not brass knobs.
        draw.ellipse((0, 0, n-1, n-1), '#b61f17' if pressed else '#807956')
        draw.ellipse((7, 7, n-8, n-8), '#dbd6b2')
        ivory.paste('#fffae4', (0, 0, inner, inner))
        ivory.paste('#aca47c', (0, 0, inner, inner), well)
    name = str(enamel.ALIASES.get(subject, subject))
    car = enamel.motor_badge(inner-4) if subject == 'car' else None
    if black and subject is not None:
        # Use the colour miniature's own cut, including the car's shorter
        # badge and the revolver's trigger guard. Drop the soft cast shadow
        # before reducing the four-times-size key against the ivory.
        cut = car
        if cut is None:
            drawing = kit.Pic(inner, inner, ss=1)
            pieces.icon(drawing, subject, 0, 0, inner)
            cut = drawing.image()
        mask = cut.getchannel('A').point(lambda a: 255 if a >= 128 else 0)
        ivory.paste('black', ((inner-cut.width)//2, (inner-cut.height)//2), mask)
    elif car is not None:
        ivory.alpha_composite(car, ((inner-car.width)//2, (inner-car.height)//2))
    elif name in enamel.ART:
        enamel.place(ivory, name, 0, 0, inner, shadow=2)
    elif subject is not None:
        # The small studio has no enamel castings. Use the same drawn punches.
        drawing = pieces.tile(side, side, 0, subject)
        ivory.alpha_composite(drawing.crop((3, 3, side-3, side-3)).resize(ivory.size))
    mask = None
    if circular:
        mask = Image.new('L', ivory.size)
        ImageDraw.Draw(mask).ellipse((0, 0, inner-1, inner-1), 255)
    face.paste(ivory, (13, 13), mask)
    # The bank has one transparent index. Antialias against the actual
    # rail colour before keying out the corners, not on a black matte.
    face = face.resize((side, side), Image.Resampling.LANCZOS)
    if circular:
        matte = Image.new('L', (n, n))
        ImageDraw.Draw(matte).ellipse((0, 0, n-1, n-1), 255)
        face.putalpha(matte.resize(face.size, Image.Resampling.BOX).point(lambda a: 255 if a else 0))
    return face


def groups():
    """Rail, first pressed cover, first blank cover (0x629B10)."""
    yield from ((0, 82, 41, 47), (0, 83, 53, 57), (9, 0, 2, 8), (9, 1, 14, 18),
                (13, 0, 2, 7), (13, 1, 12, 13), (11, 0, 1, 12),
                (2, 107, 108, 111), (2, 114, 115, 118))
    for bg, first, names in verbs.STACKS:
        yield 2, bg, first, 36 if bg == 29 else first + len(names)


def rails(res):
    """Print the same art into the background and its overlaid states.

    Use the button pitch rather than dividing by the height of the strip:
    short groups have unused paper below them. Account for frame offsets,
    especially the different transparent shoulders of the compact covers.
    """
    small = res == '640'
    half = 19 if small else 23
    for bank, bg, pressed, blank in groups():
        names = catalog.L[bank][bg][1]
        w, h = layout.SIZES[res, bank, bg][:2]
        left, _, side = layout.rail_key(res, bank, bg, 0)
        x = left+side//2
        # Cover the full map width. The independent kit overprints the
        # binding margin from its own page records in registration.fit_book.
        start = 0 if bank in (2, 11) else max(0, x-half)
        # A single strip of stock. Let the lower selectors and the
        # round clipboard clasp sit directly on it, without a second rim.
        end = min(w, x+half+1)
        falloff = Image.linear_gradient('L').resize((w, h))
        shade = ImageOps.colorize(falloff, '#ad9f80', '#c9bd9d',
                                  mid='#fff3cf', midpoint=118)
        rail = Image.new('RGBA', (w, h))
        ImageDraw.Draw(rail).rounded_rectangle((start, 1, end-1, h-2), 5, '#998c6e')
        inside = Image.new('L', rail.size)
        ImageDraw.Draw(inside).rounded_rectangle((start+1, 2, end-2, h-3), 4, 255)
        rail.paste(shade, mask=inside)
        for row, name in enumerate(names):
            rail.paste(socket(side, name), layout.rail_key(res, bank, bg, row)[:2])
            for start, key in ((pressed, socket(side, name, True)), (blank, socket(side))):
                index = start+row
                if small and (bank, start) == (9, 18):
                    index += 1
                cover = Image.new('RGBA', layout.SIZES[res, bank, index][:2])
                cover.paste(key, layout.rail_key(res, bank, bg, row, index)[:2])
                yield bank, index, cover
        yield bank, bg, rail


def round_keys(res):
    """Mode switches, clipboard and resources share the square keys' metalwork."""
    small = res == '640'
    for first, name in ((35, 'document'), (38, 'exclaim'), (99, 'document')):
        for state in range(2 if first == 99 else 3):
            index = first+state
            w, h = layout.SIZES[res, 0, index][:2]
            x, y, side = layout.round_key(res, first, state)
            key = Image.new('RGBA', (w, h))
            key.paste(socket(side, name if state < 2 else None, state == 1, True), (x, y))
            yield 0, index, key

    w, h, _, dy = layout.SIZES[res, 16, 0]
    rail = Image.new('RGBA', (w, h))
    # The compact strip overlaps the clipboard. Leave its top and the
    # binding clear. Seat both states on the same pixel, including the
    # extra left bearing of the first compact pressed sprite.
    for row, name in enumerate(('bust_hat', 'car', 'pistol')):
        index = row+1
        side = 26 if small else 37
        x, y = (9, 52+32*row+int(row > 0)) if small else (3, 11+41*row)
        rail.alpha_composite(pieces.grey_olive(socket(side, name, circular=True, black=True)), (x, y-dy))
        for slot, art in ((index, name), (index+3, None)):
            w, h, sx, _ = layout.SIZES[res, 16, slot]
            # Only replace the disc; leave the stock showing around it.
            cover = Image.new('RGBA', (w, h))
            key = socket(side, art, art is not None, circular=True, black=True)
            cover.alpha_composite(key if art is not None else pieces.grey_olive(key),
                                  (1+int(small and row == 0)-sx, 1))
            yield 16, slot, cover
    yield 16, 0, rail


def card_controls(res):
    # The modelled wheel brings its own outline: discs, stepped cards and all. The sprite has a one-bit key.
    deck = enamel.ART.get('insert-deck')
    if deck is not None:
        card = deck.resize(layout.SIZES[res, 10, 0][:2], Image.Resampling.LANCZOS)
        card.putalpha(card.getchannel('A').point(lambda a: 255 if a >= 128 else 0))
        yield 10, 0, card

    # 0x475570: the large frames navigate the deck; the narrow pair
    # navigates the second card. Leave the two absent end stops invisible.
    for first, up in ((24, False), (26, True), (31, True), (34, False)):
        for index in (first, first+1):
            w, h = layout.SIZES[res, 9, index][:2]
            cast = enamel.ART.get('insert-turn')
            # Bias the head towards the deck so it doesn't hide the mode
            # artwork. The live box already spans the full frame.
            width = min(w, 25 if res == '640' else 31)
            height = min(h, round(width*1.32))
            if cast is None:
                mark = pieces.arrow(width, height, index, 'up' if up else 'down', 'n' if index == first else 'p')
            else:
                mark = cast.resize((width, height), Image.Resampling.LANCZOS)
                if up:
                    mark = ImageOps.flip(mark)
                if index != first:
                    mark = ImageEnhance.Brightness(mark).enhance(.75)
            image = Image.new('RGBA', (w, h))
            image.paste(mark, (0, (h-height)//2))
            image.putalpha(image.getchannel('A').point(lambda a: 255 if a >= 128 else 0))
            yield 9, index, image


def mark_key(size, pressed=False, tick=False):
    """An enamel mark inside the same brass ferrule as the deck switch."""
    w, h = size
    side = min(w, h)
    face = socket(side, circular=True, pressed=pressed)
    decisions.print_on(face, tick)
    key = Image.new('RGBA', size)
    key.paste(face, ((w-side)//2, (h-side)//2))
    return key


def close_keys(res):
    # Person card, clipboard, tax panel and dismiss marks. The folded
    # page corners double as map navigation, not standalone X buttons.
    for bank, idle, pressed in ((9, 40, 41), (26, 245, 246), (0, 104, 105),
                                (7, 0, 5), (7, 55, 54), (7, 62, 63), (22, 29, 31)):
        for index in (idle, pressed):
            yield bank, index, mark_key(layout.SIZES[res, bank, index][:2], index == pressed)
    for bank, index in ((9, 42), (13, 17)):
        yield bank, index, mark_key(layout.SIZES[res, bank, index][:2])


def accept_keys(res):
    for bank, idle, pressed in ((0, 101, 102), (7, 4, 9), (7, 59, 60), (22, 28, 30)):
        for index in (idle, pressed):
            yield bank, index, mark_key(layout.SIZES[res, bank, index][:2], index == pressed, tick=True)
    for index in (10, 14):
        key = mark_key(layout.SIZES[res, 7, index][:2], tick=index == 14)
        muted = ImageOps.colorize(key.convert('L'), '#766c58', '#ded7c4')
        muted.putalpha(key.getchannel('A'))
        yield 7, index, muted


def pay_keys(res):
    # These change the amount directly; neither button closes the panel.
    for bank, first in ((0, 31), (27, 1)):
        for step in range(4):
            w, h = layout.SIZES[res, bank, first+step][:2]
            side = min(w, h)
            face = socket(side, circular=True, pressed=bool(step % 2))
            # Brass thumb pieces at either end of the money clip.
            if not step % 2:
                metal = ImageOps.colorize(face.convert('L'), '#403422', '#f4e4aa', mid='#93733a')
                metal.putalpha(face.getchannel('A'))
                face = metal
            # A broad upright arrow on each knob. Only the direction changes.
            arrow = Image.new('RGBA', (80, 80))
            ImageDraw.Draw(arrow).polygon([(40, 12), (70, 44), (51, 44), (51, 65),
                                           (28, 65), (28, 44), (9, 44)], '#473627', '#f6e6b7', 2)
            if step >= 2:
                arrow = ImageOps.flip(arrow)
            face.alpha_composite(arrow.resize(face.size, Image.Resampling.LANCZOS))
            key = Image.new('RGBA', (w, h))
            key.paste(face, ((w-side)//2, (h-side)//2))
            yield bank, first+step, key


def transfer_keys(res):
    """0x4766B0 / 0x4772B0: one frame for either list. Flip only the arrow."""
    small = res == '640'
    side = 24 if small else 32
    car = enamel.motor_badge(15 if small else 22)
    if car is None:
        drawing = kit.Pic(96, 96, ss=1)
        pieces.icon(drawing, 'car', 0, 0, 96)
        car = drawing.image()
        car = car.crop(car.getbbox()).resize((side-7, side//2), Image.Resampling.LANCZOS)
    gun = enamel.weapon_cut('revolver', 'lit')
    if gun is None:
        drawing = kit.Pic(120, 72, ss=1)
        pieces.side_view(drawing, 'revolver', 0, 0, 120, 72)
        gun = drawing.image()
    gun = ImageOps.contain(gun.crop(gun.getbbox()), car.size, Image.Resampling.LANCZOS)
    empty = socket(side)
    for first, art in ((31, gun), (34, gun), (55, car), (67, car)):
        arrow = enamel.transfer_arrow(first in (31, 67), 92, 0)
        arrow = arrow.resize((side-9, side//4), Image.Resampling.LANCZOS)
        for state in range(3):
            index = first+state
            key = Image.new('RGBA', layout.SIZES[res, 16, index][:2])
            face = empty
            if state != 2:
                face = socket(side, pressed=state == 1)
                face.alpha_composite(art, ((side-art.width)//2, side-2-(car.height+art.height)//2))
                face.alpha_composite(arrow, ((side-arrow.width)//2, 3))
            # Different widths for the empty and live frames. Keep the rim
            # at the same offset from the button origin, not the frame centre.
            key.paste(face, (1, 0))
            yield 16, index, key
    if not small:
        key = Image.new('RGBA', layout.SIZES[res, 16, 84][:2])
        key.paste(empty, (1, 0))
        yield 16, 84, key


def clipboard(res):
    # The ring is a separate sprite. Carry its two feet into the board's
    # jaw, including the shadow along the rolled lip of the hinge.
    w, h = layout.SIZES[res, 26, 244][:2]
    cap_w, cap_h = layout.SIZES[res, 26, 254][:2]
    board = pieces.clipboard(w, h, 26244)
    pen = ImageDraw.Draw(board)
    cx = round(.555*w)
    half = round(.20*cap_w)
    lip = round(.1*h)
    pen.rectangle((cx-half, cap_h-1, cx+half, lip+1), '#49474a', '#322e2c')
    pen.line((cx-half+2, cap_h, cx-half+2, lip), '#c5c2ac')
    pen.line((cx+half-2, cap_h, cx+half-2, lip), '#898d8d')
    pen.rectangle((cx-half-3, lip-2, cx+half+3, lip+2), '#787e7e', '#333332')
    pen.line((cx-half-2, lip-1, cx+half+2, lip-1), '#e9e5cd')
    return board


def wire_clip(side):
    """A narrow steel clip lying across the corner of the note, long side down to the right."""
    clip = kit.Pic(side, side)
    k = side/40

    def run(x, far, near, r, turn):        # a U-turn of radius r about (x, far)
        return [(x+r*math.cos(math.radians(a)), far+near*r*math.sin(math.radians(a))) for a in turn]
    path = [(-1.4, 12)] + run(1.6, 37, 1, 3, range(180, -1, -15)) + run(.7, 4.6, -1, 3.9, range(0, 181, 15)) + [(-3.2, 32)]
    lean = math.radians(-43)
    points = [(k*(4.4+u*math.cos(lean)-v*math.sin(lean)), k*(4+u*math.sin(lean)+v*math.cos(lean))) for u, v in path]
    wire = clip.stroke(points, max(1.4, 1.7*k))
    clip.shadow(wire, 1, 1.2, .8, .55)
    clip.paint(clip.stroke(points, max(2.3, 2.6*k)), (74, 72, 74), .85)
    clip.paint(wire, (166, 169, 176))
    clip.paint(clip.stroke([(x-.35, y-.35) for x, y in points], .6), (255, 255, 252), .75)
    return clip.image(threshold=.5)


def punch(sheet, x, y, r):
    """The half-round cut in the left edge of the note, lit on its lower lip."""
    pen = ImageDraw.Draw(sheet)
    pen.ellipse((x-r-1, y-r-1, x+r+1, y+r+1), '#a79d84')
    pen.arc((x-r-1, y-r-1, x+r+1, y+r+1), 0, 100, '#fffaf0')
    pen.ellipse((x-r, y-r, x+r, y+r), (0, 0, 0, 0))
    pen.rectangle((0, y-r-1, x-1, y+r+1), (0, 0, 0, 0))


def lifted_corner(sheet, edge, bottom, curl):
    """Roll up the lower left corner: a rounded lip, bright along its bend, that shades the page below it."""
    w, h = sheet.size
    n = 4
    u = (np.arange(w*n)+.5)[None, :]/n-edge
    v = bottom-(np.arange(h*n)+.5)[:, None]/n
    over = (u+v-curl)/curl                  # 0 along the fold, near .7 at the tip
    bend = [(0, 1)]
    for a, b, c in (((0, 1), (.42, .74), (.84, .84)), ((.84, .84), (.74, .42), (1, 0))):
        bend += [tuple((1-t)**2*i+2*t*(1-t)*j+t*t*k for i, j, k in zip(a, b, c)) for t in np.linspace(.1, 1, 10)]
    lip = Image.new('L', (w*n, h*n))
    ImageDraw.Draw(lip).polygon([((edge+x*curl)*n, (bottom-y*curl)*n) for x, y in bend], 255)
    fall = lip.transform(lip.size, Image.Transform.AFFINE, (1, 0, -2*n, 0, 1, 1.5*n)).filter(ImageFilter.GaussianBlur(2.2*n))
    page = np.asarray(sheet.convert('RGB').resize(lip.size, Image.Resampling.NEAREST), np.float32)
    # The whole corner turns away from the light before it lifts.
    dim = 1-.26*np.exp(-np.clip(u+v-curl, 0, None)/(1.6*curl))-.38*np.asarray(fall, np.float32)/255
    page = page*np.broadcast_to(dim, page.shape[:2])[..., None]
    tones = [(128, 118, 96), (196, 187, 160), (250, 245, 230), (222, 213, 188), (186, 176, 150)]
    roll = np.stack([np.interp(over, (0, .12, .30, .52, .70), c) for c in zip(*tones)], -1)
    cover = np.asarray(lip, np.float32)[..., None]/255
    page = page*(1-cover)+roll*cover
    small = Image.fromarray(np.clip(page, 0, 255).astype(np.uint8)).resize((w, h), Image.Resampling.BOX)
    x, y = np.arange(w)[None, :]+.5-edge, bottom-(np.arange(h)[:, None]+.5)
    alpha = np.where((x+y < curl) & (y < curl), 0, np.asarray(sheet.getchannel('A')))
    small.putalpha(Image.fromarray(alpha.astype(np.uint8)))
    return small


def skill_paper(res, index):
    """Line up the rules under skill_line in both banks, not h/12."""
    w, h = layout.SIZES[res, 1, index][:2]
    small = res == '640'
    if index == 2:
        first, pitch = (26, 13) if small else (33, 16)
        sheet = pieces.paper(w, h, 1000+index)
        # The clip crosses the corner but ends before the first live label.
        side = 32 if small else 40
        # Turn up the writing paper at the panel switch, not the entire leaf.
        edge = 11 if small else 14
        curl = 19 if small else 24
        bottom = h-3
        sheet = lifted_corner(sheet, edge, bottom, curl)
        punch(sheet, edge, round(h*.41), 4 if small else 5)
        sheet.alpha_composite(wire_clip(side), (0, 0))
        end = w-5
    else:
        # Print straight on the page below the last portrait. Stop before
        # the row of action keys instead of stretching a box under them.
        first, pitch = (18, 13) if small else (27, 16)
        sheet = Image.new('RGBA', (w, h))
        end = w - (32 if small else 41)
    rules = ImageDraw.Draw(sheet)
    for i in range(11):
        y = first + pitch*i
        start = edge + (curl if y > bottom-curl else 0) if index == 2 else 4
        rules.line((start, y, end, y), '#b1b9ba')
    return sheet


def member_card(res):
    # Let the five stars sit on the page, with just a fine rule under
    # them. Do not run the card bevel through the top half of each star.
    w, h = layout.SIZES[res, 3, 4][:2]
    card = pieces.card(w, h, 3004)
    x, right, y = (67, 148, 6) if res == '640' else (85, 184, 9)
    pen = ImageDraw.Draw(card)
    pen.rectangle((x, 0, right, y-1), (0, 0, 0, 0))
    pen.line((x, y, right, y), '#ac9674')
    return card


def page_corner(res):
    """Turn up the top right corner: dark cast shadow, paper back, rolled lip."""
    w, h = layout.SIZES[res, 0, 62][:2]
    paper = Image.new('RGBA', (w*8, h*8))
    pen = ImageDraw.Draw(paper)

    def layer(colour, *points):
        pen.polygon([(round(x*(paper.width-1)), round(y*(paper.height-1))) for x, y in points], colour)

    layer('#513a26', (0, 0), (1, 0), (1, .99), (.9, .93), (.67, .86), (.39, .85),
          (.08, .95), (.14, .69), (.14, .41), (.09, .16))
    layer('#dfc594', (.08, .03), (.97, .03), (.97, .86))
    layer('#fff4d6', (.12, .04), (.95, .04), (.95, .76))
    layer('#b58c54', (.08, .13), (.92, .86), (.68, .81), (.46, .79),
          (.23, .8), (.16, .84), (.19, .55), (.17, .31))
    layer('#f6e6c1', (.1, .16), (.81, .8), (.55, .74), (.32, .74), (.19, .78),
          (.21, .55), (.18, .32))
    layer('#fff9df', (.09, .14), (.86, .79), (.6, .68), (.31, .4))
    # A small return chevron on the lifted flap, clear of the crease.
    layer('#9d2f1c', (.38, .43), (.45, .5), (.34, .59), (.45, .67),
          (.38, .74), (.24, .59))
    result = paper.resize((w, h), Image.Resampling.LANCZOS)
    result.putalpha(result.getchannel('A').point(lambda a: 255 if a >= 128 else 0))
    return result


def frames(res):
    yield 0, 62, page_corner(res)
    yield 3, 4, member_card(res)
    for index in (2, 53):
        yield 1, index, skill_paper(res, index)
    yield 26, 244, clipboard(res)
    yield from rails(res)
    yield from round_keys(res)
    yield from card_controls(res)
    yield from close_keys(res)
    yield from accept_keys(res)
    yield from pay_keys(res)
    yield from transfer_keys(res)
