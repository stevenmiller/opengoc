# SPDX-License-Identifier: GPL-3.0-or-later
"""Finish the book's replaceable keys after making the shared ink samples."""
from PIL import Image, ImageDraw, ImageEnhance, ImageOps

import catalog
import decisions
import enamel
import kit
import layout
import pieces
import verbs


def socket(side, subject=None, pressed=False, circular=False, *, black=False):
    """A rolled brass rim and an ivory well. A selected key sinks into red lacquer."""
    n = side * 4
    face = Image.new('RGBA', (n, n), kit.SECTION)
    draw = ImageDraw.Draw(face)
    for inset, light, dark in ((0, '#534334', '#38281d'),
                               (4, '#fff2c3', '#a67c42'),
                               (8, '#b89359', '#ebd5a0'),
                               (11, '#745132', '#fff1c9')):
        if pressed and inset in (4, 8):
            light, dark = '#931f16', '#e73b21'
        end = n-1-inset
        radius = max(2, 13-inset)
        if circular:
            draw.ellipse((inset, inset, end, end), dark)
            draw.pieslice((inset, inset, end, end), 135, 315, light)
        else:
            draw.rounded_rectangle((inset, inset, end, end), radius, dark)
            draw.rounded_rectangle((inset, inset, end-2, end-2), radius, light)
    inner = n-26
    well = Image.linear_gradient('L').resize((inner, inner))
    ivory = Image.new('RGBA', well.size, '#f4e8c9')
    ivory.paste('#e6d1ac', (0, 0, inner, inner), well)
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


# The group columns of the lieutenants, lawyer and accountant end in a knob and a slot (a ball in a tray at 640).
WELLS = {(0, 82), (0, 83), (9, 0), (9, 1), (13, 0), (13, 1)}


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
        rail = Image.new('RGBA', (w, h))
        # The map lies under the full width of a right-page strip. Extend the paper
        # back to the binding, without moving its pictures or their click targets.
        start = 0 if bank in (2, 11) else max(0, x-half)
        ImageDraw.Draw(rail).rounded_rectangle((start, 1, min(w-1, x+half), h-2), 4,
                                              kit.SECTION, kit.RULE)
        for row, name in enumerate(names):
            rail.paste(socket(side, name), layout.rail_key(res, bank, bg, row)[:2])
            for start, key in ((pressed, socket(side, name, True)), (blank, socket(side))):
                index = start+row
                if small and (bank, start) == (9, 18):
                    index += 1
                cover = Image.new('RGBA', layout.SIZES[res, bank, index][:2])
                cover.paste(key, layout.rail_key(res, bank, bg, row, index)[:2])
                yield bank, index, cover
        if (bank, bg) in WELLS:
            well = kit.Pic(w, h)
            pieces.rail_well(well, x + 1, w, h, 1000*bank + bg)
            rail.alpha_composite(well.image(threshold=.5))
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
    # An olive pill: the idle keys on it and the disabled covers are grey-olive, a pressed key is bright.
    rail.alpha_composite(pieces.olive_pill(w, h, (3, 39, 36, h) if small else (0, 0, 42, h)))
    for row, name in enumerate(('bust_hat', 'car', 'pistol')):
        index = row+1
        side = 26 if small else 37
        x, y = (9, 52+32*row+int(row > 0)) if small else (3, 11+41*row)
        rail.alpha_composite(pieces.grey_olive(socket(side, name, circular=True, black=True)), (x, y-dy))
        for slot, art in ((index, name), (index+3, None)):
            w, h, sx, _ = layout.SIZES[res, 16, slot]
            # Only replace the disc. An opaque rectangular matte would
            # flatten the brushed rail and cut through its rounded ends.
            cover = Image.new('RGBA', (w, h))
            key = socket(side, art, art is not None, circular=True, black=True)
            cover.alpha_composite(key if art is not None else pieces.grey_olive(key),
                                  (1+int(small and row == 0)-sx, 1))
            yield 16, slot, cover
    yield 16, 0, rail


def card_controls(res):
    # A one-bit key turns the partial coverage of a long straight edge into
    # speckles. Cut a continuous edge just inside each of our two modelled
    # sheets instead. The card and its lower stack are not the same width.
    deck = enamel.ART.get('insert-deck')
    if deck is not None:
        w, h = layout.SIZES[res, 10, 0][:2]
        card = deck.resize((w, h), Image.Resampling.LANCZOS)
        enamel.place(card, 'scales', int(.70*w), int(.58*h), int(.19*h))
        mask = Image.new('L', card.size)
        d = ImageDraw.Draw(mask)
        d.rounded_rectangle((2, 2, w-3, h//2-1), 3, 255)
        d.rounded_rectangle((round(.025*w), h//2-3, round(.94*w), round(.90*h)), 2, 255)
        card.putalpha(mask)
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
                                (7, 0, 5), (7, 54, 55), (7, 62, 63), (22, 29, 31)):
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
            # A broad upright arrow on each knob. Only the direction changes.
            arrow = Image.new('RGBA', (80, 80))
            ImageDraw.Draw(arrow).polygon([(40, 12), (70, 44), (51, 44), (51, 65),
                                           (28, 65), (28, 44), (9, 44)], '#462718')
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


def skill_paper(res, index):
    """Line up the rules under skill_line in both banks, not h/12."""
    w, h = layout.SIZES[res, 1, index][:2]
    small = res == '640'
    if index == 2:
        first, pitch = (26, 13) if small else (33, 16)
        sheet = pieces.paper(w, h, 1000+index)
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
        rules.line((4, y, end, y), '#b1b9ba')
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
