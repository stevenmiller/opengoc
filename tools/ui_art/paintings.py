# SPDX-License-Identifier: GPL-3.0-or-later
"""Final-size Krita inserts for the optional book renderer. See painted/PROVENANCE.md."""
from functools import lru_cache
from pathlib import Path

from PIL import Image, ImageDraw

from corners import soften
import dollar
import mixed
import sans


# Columns, rows. Pictures start at the top left of their cells; only padding is transparent,
# except for the two daybreak silhouettes, whose transparent margins belong to the button.
GRIDS = {'tabs': (8, 2), 'buttons': (2, 2), 'keys': (6, 4), 'profiles': (6, 3), 'office': (11, 2)}
OFFICE = ('square-empty', 'square-chart', 'square-document', 'square-dollar',
          'card-empty', 'card-chart', 'card-dollar', 'card-car',
          'notice-empty', 'notice-document', 'notice-exclaim', 'clip',
          'mode-empty', 'mode-bust_hat', 'mode-car', 'mode-pistol',
          'gauge-ivory', 'gauge-red', 'tab-ivory', 'tab-red', 'bonnet', 'market')
KEYS = ('mind', 'crew', 'cash', 'iron', 'fist', 'knife', 'fire', 'bomb', 'glare', 'wheel', 'stealth',
        'power', 'map', 'respect', 'crime', 'poster', 'agreement', 'truce', 'cancel', 'punch', 'charge',
        'members', 'members-in', 'members-off')
# Emblems with a second job on the map layers and the listening keys.
MARKS = ('crew', 'cash', 'iron')


@lru_cache(None)
def sheet(group, res):
    path = Path(__file__).with_name('painted') / f'{group}-{res}.png'
    with Image.open(path) as src:
        return src.convert('RGBA')


def tender(w, h, res, part, index=0, studio=None):
    """The live figures and buttons retain their native cells and offsets."""
    if part == 'roll' and studio is not None:
        roll = studio.resize((w, h), Image.Resampling.LANCZOS)
        roll.putalpha(roll.getchannel('A').point(lambda a: 255 if a >= 128 else 0))
        return roll
    if part in ('offer', 'balance'):
        return figures(w, h, '0123456789$'[index], part == 'offer')
    src = sheet('tender', res)
    if part == 'roll':
        # Without Blender, extend the plain paper below the painted brass
        # over both engraved fields. Leave the curled edges and bar intact.
        roll = src.crop((0, 0, w, h))
        if res == '800':
            strip = (28, 110, 132, 118)
            fields = ((24, 21, 137, 69), (23, 107, 138, 141))
        else:
            strip = (23, 88, 106, 94)
            fields = ((19, 17, 110, 55), (18, 86, 111, 113))
        paper = roll.crop(strip).convert('RGB').point(lambda c: min(c+54, 255))
        for x, y, right, bottom in fields:
            roll.paste(paper.resize((right-x, bottom-y)), (x, y))
        return roll
    if part == 'knob':
        # Up, pressed up, down, pressed down. Each cell includes its own
        # transparent padding to centre the round face in the button box.
        x = 30 * index
        return mixed.insert('tender', index, src.crop((x, 222, x+w, 222+h)))
    raise ValueError(f'Unknown clip part: {part}')


def figures(w, h, ch, offer):
    """One upright ledger face, printed light on brass and dark on paper."""
    # 0x62B3B0 advances by each full cell plus two pixels. Keep the
    # original cells; only change the pen, not the number's position.
    scale = 12
    plate = Image.new('L', (w*scale, h*scale))
    pen = ImageDraw.Draw(plate)
    # A narrow one still belongs to the same line as the other figures.
    compact = h <= 21
    weight = 1.85 if compact else 2.45
    height = 11 if compact else 15
    width = min(w, 9 if compact else 13) - weight - .5
    paths = sans.PATHS[ch]
    if ch == '2':
        paths = [sans.arc(.48, .26, .47, .26, -166, 40) + [(0, 1), (1, 1)]]
    elif ch == '$':
        height = min(height, (h-weight)/1.24)
        paths = [sans.SERPENT]
        # One bar from end to end, a pixel wide so that the bowls stay open. Upright, it stands on a pixel column.
        middle = .5 if w % 2 else .5+.5/width
        stem = dollar.bar(middle, .5, .5, min(dollar.REACH, (h-weight)/height))
    for path in paths:
        points = [((w/2 + (u-.5)*width)*scale,
                   (h/2 + (v-.5)*height)*scale) for u, v in path]
        pen.line(points, 255, round(weight*scale), joint='curve')
        for x, y in points:
            r = weight*scale/2
            pen.ellipse((x-r, y-r, x+r, y+r), 255)
    if ch == '$':
        pen.line([((w/2 + (u-.5)*width)*scale, (h/2 + (v-.5)*height)*scale) for u, v in stem], 255, scale)
    coverage = plate.resize((w, h), Image.Resampling.BOX)
    return mixed.amount(coverage, offer)


def cell(group, res, index):
    image = sheet(group, res)
    cols, rows = GRIDS[group]
    w, h = image.width // cols, image.height // rows
    if not 0 <= index < cols*rows or (w*cols, h*rows) != image.size:
        raise ValueError(f'Invalid {group} sheet or cell {index} at {res}')
    x, y = index % cols * w, index // cols * h
    cut = image.crop((x, y, x+w, y+h))
    if group == 'buttons' and index >= 2:
        return cut
    bounds = cut.getbbox()
    if not bounds or bounds[:2] != (0, 0):
        raise ValueError(f'Empty or shifted {group} cell {index} at {res}')
    return cut.crop(bounds)


def office(name, compact, pressed=False):
    face = cell('office', '640' if compact else '800', OFFICE.index(name))
    face = mixed.insert('controls', OFFICE.index(name), face)
    if pressed:
        d = ImageDraw.Draw(face)
        box = (1, 1, face.width-2, face.height-2)
        if name.startswith(('notice-', 'mode-')) or name == 'clip':
            d.ellipse(box, outline='#cb3021', width=2)
        else:
            d.rounded_rectangle(box, 2, outline='#cb3021', width=2)
    return face


def card_key(w, h, name, pressed):
    # The disabled frames are narrower than the ordinary keys.
    face = office('card-' + (name or 'empty'), w < 30, pressed)
    image = Image.new('RGBA', (w, h))
    image.paste(face, ((w-face.width)//2, (h-face.height)//2))
    return image


def market(w, h, pressed):
    # The record is much taller than the visible market switch.
    side = min(w-4, (h-1)//2)
    base = Image.new('RGBA', (side, side), '#202739')
    d = ImageDraw.Draw(base)
    d.rectangle((0, 0, side-1, side-1), outline='#c5a572', width=2)
    for direction, colour in ((1, '#f1be48'), (-1, '#fff1cf')):
        d.polygon([(round(side*(.5+direction*(u-.5))), round(side*(.5+direction*(v-.5))))
                   for u, v in ((.16,.25),(.57,.25),(.57,.14),(.86,.33),(.57,.5),(.57,.40),(.16,.40))], colour)
    face = soften(mixed.insert('controls', OFFICE.index('market'), base))
    image = Image.new('RGBA', (w, h))
    x, y = (w-face.width)//2, (h-face.height)//2
    image.paste(face, (x+int(pressed), y+int(pressed)))
    return image


def gauge(w, h, k, n, small=False):
    # Keep all badge levels, including both endpoints. Clip the red
    # glass to the same arc as the ivory dial, leaving the bezel intact.
    compact = w < (30 if small else 40)
    dial = 'tab-' if small else 'gauge-'
    face = office(dial + 'ivory', compact)
    if k:
        mask = Image.new('L', face.size)
        d = ImageDraw.Draw(mask)
        # The red dial is red outside its ring as well. Take the glass only, up to the bright band inside the ring,
        # where the two dials are the same.
        rim = .07*face.width
        d.pieslice((rim, rim, face.width-1-rim, face.height-1-rim), -90, -90 + 360*k/n, fill=255)
        face.paste(office(dial + 'red', compact), (0, 0), mask)
    image = Image.new('RGBA', (w, h))
    image.paste(face, ((w-face.width)//2, (h-face.height)//2))
    return image


def tab(res, index, w, h, pressed):
    art = cell('tabs', res, index + (8 if pressed else 0))
    if pressed and art.size == (w-4, h-3):
        # The selected cell was painted for a tile two pixels wider and three
        # taller than the resting one it now covers: keep its middle and foot.
        art = art.crop((1, 3, art.width-1, art.height))
    if art.size != (w-6, h-6):
        raise ValueError(f'Wrong tab dimensions at {res}: {index}')
    # Leave the whole picture opening available to alternate illustrations.
    # The pressed tab gets a bright inner lip under a narrow red edge.
    tile = Image.new('RGBA', (w, h), '#5d5547')
    d = ImageDraw.Draw(tile)
    d.rectangle((0, 0, w-1, h-1), outline='#a41811' if pressed else '#37342d')
    d.rectangle((1, 1, w-2, h-2), outline='#e53222' if pressed else '#877d65')
    d.line([(2, h-3), (2, 2), (w-3, 2)], '#fff8dd' if pressed else '#c5b996')
    if pressed:
        tile.paste(art, (3, 3))
        tile = mixed.insert('tabs', index, tile)
    else:
        tile.paste(mixed.insert('tabs', index, art, trim=32), (3, 3))
    return soften(tile, corners=('tl', 'tr'))


def key(name, w, h, pressed=False, rating=None):
    """One face shared by the normal and recessed states; only the rim changes.
    The eleven sort keys pass their rating and show its scene, not the emblem."""
    rim = 2 if pressed else 0
    width, height = w-2*rim, h-2*rim
    number = KEYS.index(name)
    art = cell('keys', '800' if width >= 38 else '640', number)
    if rating is not None:
        art = mixed.insert('attributes', rating, art)
    elif name in MARKS:
        art = mixed.insert('marks', MARKS.index(name), art)
    elif 11 <= number <= 15:
        art = mixed.insert('reports', number-11, art)
    elif 16 <= number <= 20:
        art = mixed.action(number-16, art)
    if art.size != (width-4, height-4):
        raise ValueError(f'{name}: {art.size} does not fit {width} x {height}')
    face = Image.new('RGBA', (width, height), '#8c785f')
    d = ImageDraw.Draw(face)
    d.rectangle((0, 0, width-1, height-1), outline='#493a30')
    d.line([(1, height-2), (1, 1), (width-2, 1)], '#fff3cd')
    face.paste(art, (2, 2))
    if not pressed:
        return soften(face)
    image = Image.new('RGBA', (w, h), '#ca3021')
    image.alpha_composite(soften(face), (rim, rim))
    return soften(image)


def members(w, h, state):
    # The clipboard switch and the precomposed MemberBoard share this insert. Its
    # pressed rectangle is one pixel shorter than it is wide in the larger book.
    res = '800' if w >= 39 else '640'
    art = cell('keys', res, KEYS.index(state))
    pressed = state == 'members-in'
    art = mixed.action(5, art, dim=pressed, disabled=state == 'members-off')
    tile = Image.new('RGBA', (w, h), '#ca3021' if pressed else '#615344')
    inset = 2 if pressed else 1
    tile.paste('#3d332e', (inset, inset, w-inset, h-inset))
    x, y = (w-art.width)//2, (h-art.height)//2
    if min(x, y) < inset:
        raise ValueError(f'{state} would overwrite the frame')
    tile.paste(art, (x, y))
    return soften(tile)


def informant(w, h, res, slot, disabled):
    """Horizontal choices, distinct from the listening tabs and their receiver."""
    tile = Image.new('RGBA', (w, h))
    d = ImageDraw.Draw(tile)
    d.rounded_rectangle((0, 0, w-1, h-1), 3, '#beb29c' if disabled else '#44372c', '#756856')
    if disabled:
        d.line((5, h-5, w-6, 4), '#8c806d', 2)
        return tile
    colour = ('#e52219', '#14ae4e', '#266ce2', '#f79c10', '#f2e6c9')[slot]
    d.rounded_rectangle((2, 2, w-3, h-3), 2, colour)
    face = mixed.profile(slot, cell('profiles', res, slot))
    # Cut a square head study out of the taller profile.
    side = min(face.width, face.height)
    top = (face.height-side)//3
    cut = face.crop((0, top, side, top+side)).resize((h-8, h-8), Image.Resampling.LANCZOS)
    tile.paste(cut, ((w-cut.width)//2, 3))
    return tile


def profile(w, h, slot, selected, disabled):
    """Columns 0..3 are gangs, 4 is unattached, 5 is the separate informer list."""
    # Disabled frames use different dimensions and origins from pressed frames.
    res = '800' if h >= 53 else '640'
    row = 2 if disabled else int(selected)
    number = 6*row + slot
    art = mixed.profile(number, cell('profiles', res, number))
    tile = Image.new('RGBA', (w, h))
    d = ImageDraw.Draw(tile)
    if slot == 5:
        # The booth is a closed socket, unlike the open-ended gang tabs.
        # A disabled record is already inset into the idle socket.
        rim = 0 if disabled else 5 if res == '800' else 4
        if rim:
            d.rounded_rectangle((1, 1, w-2, h-2), 7, '#e0cfaa',
                                '#cd3324' if selected else '#685443', 3 if selected else 1)
        face = art.resize((w-2*rim, h-2*rim), Image.Resampling.LANCZOS)
        mask = Image.new('L', face.size)
        ImageDraw.Draw(mask).rounded_rectangle((0, 0, face.width-1, face.height-1), 3, 255)
        tile.paste(face.convert('RGB'), (rim, rim), mask)
        return tile
    d.rounded_rectangle((0, 0, w+6, h-1), w//3, '#d5c7a2',
                        '#cd3324' if selected else '#5f5143', 3 if selected else 1)
    d.rounded_rectangle((3, 4, w+6, h-5), w//4, '#807661' if disabled else '#50453a', '#634032')
    # Keep the image within the curved lip and clear of the foreground clipboard.
    right = w-2
    if res == '800' and slot >= 4 and not disabled:
        right = 34 if selected else 31
    # One compact selected socket is two rows shorter than the other four.
    if art.height > h-12:
        trim = (art.height-(h-12))//2
        art = art.crop((0, trim, art.width, trim+h-12))
    x, y = 5 + (right-5-art.width)//2, (h-art.height)//2
    if x < 5 or y < 6:
        raise ValueError(f'Profile {slot} would overwrite the frame')
    mask = Image.new('L', (w, h))
    ImageDraw.Draw(mask).rounded_rectangle((5, 6, w-3, h-7), max(1, w//4-2), 255)
    tile.paste(art, (x, y), mask.crop((x, y, x+art.width, y+art.height)))
    return tile
