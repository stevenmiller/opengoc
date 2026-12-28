# SPDX-License-Identifier: GPL-3.0-or-later
"""City window furniture. Use the same enamel dies and pressed rims as the book."""
import math
from random import Random

from PIL import Image, ImageDraw, ImageOps

import avenue
import mixed
import paintings
import catalog
import decisions
import enamel
import kit
import layout
import pieces
import stationery
import timepiece

VIEWS = ('pause', 'query', 'city', 'roofs', 'streets', 'flag_roof', 'tag', 'untag')
STREET = VIEWS + ('flip', 'cut')
MAP = VIEWS + catalog.LAYERS
PERSON = ('aim', 'zoom', 'cross', 'wait', 'exit')
ORDERS = ('pistol', 'fist', 'tracks', 'walker', 'run', 'cross')
BUSINESS = (9, 'hammer', 'stop', 'dollar')
LEGEND = ('skyline', 'house', 'badge')
LOG = ('pistol', 'uniform', 'exclaim', 'wait')
FILTERS = ('red', 'green', 'blue', 'gold', 'badge', 'federal')


def street_mark(name, size):
    if name in avenue.SUBJECTS:
        image = mixed.insert('avenue', avenue.SUBJECTS.index(name), avenue.mark(name))
    elif name in ('city', 'plan', 'pistol', 'badge', 'dollar', 'hat', 'gazette', 'shop'):
        subject = {'city': 'map', 'plan': 'map', 'pistol': 'iron', 'badge': 'respect',
                   'dollar': 'cash', 'hat': 'crew', 'gazette': 'poster', 'shop': 'members'}[name]
        number = paintings.KEYS.index(subject)
        image = paintings.cell('keys', '800', number)
        if subject in paintings.MARKS:
            image = mixed.insert('marks', paintings.MARKS.index(subject), image)
        elif 11 <= number <= 15:
            image = mixed.insert('reports', number-11, image)
        elif subject == 'members':
            image = mixed.action(5, image)
    elif name in ('tag', 'untag'):
        image = mixed.profile(4, paintings.cell('profiles', '800', 4))
    else:
        return None
    return ImageOps.contain(image, (size-4, size-4), Image.Resampling.LANCZOS)


def key(name, state='n', size=24):
    """Normal, pressed, blocked, alert or muted. Muted keeps the subject visible."""
    mark = {'untag': 'tag', 'city': 'plan'}.get(name, name)
    if name in FILTERS[:4]:
        mark = 'fedora'
    if name == 'cross':
        face = pieces.tile(size, size, 913, None, state)
        return decisions.print_on(face, muted=state == 'b')
    picture = street_mark(name, size)
    tile = pieces.tile(size, size, 913, None if picture else mark, state if state in ('p', 'b') else 'n')
    draw = ImageDraw.Draw(tile)
    if picture:
        if state == 'b':
            muted = ImageOps.colorize(picture.convert('L'), '#473f36', '#dfd2b6')
            muted.putalpha(picture.getchannel('A'))
            picture = muted
        tile.alpha_composite(picture, ((size-picture.width)//2, (size-picture.height)//2))
        if state in ('b', 'p'):
            draw.rectangle((1, 1, size-2, size-2), outline='#963e2a')
    if name in FILTERS[:4]:
        colour = pieces.GANG[FILTERS.index(name)]
        draw.rectangle((3, size-9, size-4, size-4), colour, outline='#442b1e')
    if name == 'city':
        # The city map opens a view; the plain folded map toggles a layer.
        lens = street_mark('query', 17)
        tile.alpha_composite(lens, (size-15, size-15))
    if name == 'stop':
        draw.rectangle((6, 6, 17, 17), '#a8291b' if state != 'b' else '#8e8781', '#58251c')
    if state == 'alert':
        draw.rectangle((0, 0, size-1, size-1), outline='#ffcf33', width=2)
        draw.ellipse((size-10, 1, size-2, 9), '#eb301c', outline='#fff9c9')
    if state == 'mute' or name == 'untag':
        line = (4, 4, size-5, size-5)
        draw.line(line, '#fff3d3', 5)
        draw.line(line, '#bb1717', 3)
    return tile


def rail(w, h=24):
    """Continuous sill of worn olive brass, also repeated under the message log counter."""
    pic = kit.Pic(w, h, kit.brushed(w, h, 548, (210, 198, 150), (186, 172, 122), (150, 136, 88)))
    for y, colour in [(0, (150, 136, 88)), (1, (236, 230, 184)), (2, (214, 204, 154)), (3, (134, 118, 70)), (h-3, (134, 118, 70)), (h-2, (96, 84, 44)),
                      (h-1, kit.INK)]:
        pic.paint(pic.rect(0, y, w, y+1), colour)
    image, grain = pic.image(), Random(1928)
    for y in range(4, h-3):     # the pits of a much-handled casting
        for x in range(w):
            v = grain.choice((-14, -7, 0, 0, 7, 14))
            image.putpixel((x, y), (*(max(0, min(255, c+v)) for c in image.getpixel((x, y))[:3]), 255))
    return image


def strip(keys, width, own=None):
    image = rail(width)
    for i, name in enumerate(keys):
        image.paste(key(name, 'b' if name == own else 'n'), (24*i, 0))
    return image


def screen(block):
    # One overprint shared by several subjects. Leave holes so the symbol under it survives.
    veil = Image.new('RGBA', (block, block))
    for y in range(1, block-1):
        for x in range(1+y%2, block-1, 2):
            veil.putpixel((x, y), (183, 178, 164, 255))
    return veil


def window_icons():
    # toolbar::button_frame and winframe::strip_button (0x737990), zero based.
    column = rail(30, 140)
    for i, name in enumerate(ORDERS):
        column.paste(key(name, size=22), (4, 4+22*i))
    frames = [strip(STREET, 288, 'streets'), strip(MAP, 480, 'roofs'), strip(MAP, 480, 'plan'),
              strip(PERSON, 128), column, strip(LOG, 96), strip(BUSINESS, 96), strip(LEGEND, 96), rail(32)]
    frames += [key(name, 'p') for name in STREET + ('play',) + catalog.LAYERS + PERSON]  # 9..34
    frames += [key(name, 'b') for name in PERSON[2:]]
    frames += [key(name, 'p', 22) for name in ORDERS]
    frames += [screen(22) for _ in range(5)]
    frames += [key(name, 'alert') for name in LOG] + [key('bell')]  # 49..53
    frames += [key(name, 'p') for name in ('bell', 'left', 'right')]
    frames += [key(name, 'mute') for name in LOG + ('bell',)]
    frames += [key(name, 'b') for name in ('left', 'right')]
    for names in (BUSINESS, LEGEND):
        for state in ('p', 'b'):
            frames += [key(name, state) for name in names]
    flip = key('flip', size=32)
    frames += [screen(24), flip, ImageOps.mirror(flip), strip(LOG + FILTERS, 256)]
    frames += [key(name, 'mute') for name in FILTERS]
    return frames


def messages():
    def row(state):
        tiles = [key(mark, state) for mark in ('eye', 'bin', 'left', 'left', 'right', 'right')]
        # End stops distinguish first and last from single steps.
        for i, x in [(2, 4), (5, 19)]:
            ImageDraw.Draw(tiles[i]).line((x, 5, x, 18), '#817970' if state == 'b' else '#391d16', 2)
        return tiles

    actions, steps = rail(48), rail(96)
    for i, tile in enumerate(row('n')):
        (actions if i < 2 else steps).paste(tile, (24*(i if i < 2 else i-2), 0))
    return [actions, steps] + row('p') + row('b')


def tags():
    # Only the first two pairs are active: members and orders. Keep the other
    # pairs usable as well, with approval, refusal, return and call symbols.
    frames = []
    for i, name in enumerate(('fedora', 'tag', 'up', 'down', 'up', 'down', 'flip', 'bell')):
        for state in ('p', 'n'):
            tile = pieces.tile(40, 20, 781, name, state)
            if 2 <= i < 6:
                draw = ImageDraw.Draw(tile)
                draw.ellipse((4, 7, 9, 12), '#267146' if i < 4 else '#992c1e', '#43251a')
            frames.append(tile)
    return frames


def arrows():
    frames = [pieces.tile(12, 10, 741, direction, state)
              for state in ('n', 'p') for direction in ('up', 'down')]
    yes, no = [pieces.tile(12, 10, 741) for _ in range(2)]
    ImageDraw.Draw(yes).line([(2, 4), (5, 7), (9, 2)], '#17563d', 2)
    for x in (3, 8):
        ImageDraw.Draw(no).line((x, 2, 11-x, 7), '#982417', 2)
    return frames + [yes, no]


def storefront():
    """A shared entrance, not a sign for any one trade."""
    if 'insert-frontage' in enamel.ART:
        return enamel.ART['insert-frontage'].resize((64, 64), Image.Resampling.LANCZOS)
    image = Image.new('RGBA', (192, 192), '#633c29')
    d = ImageDraw.Draw(image)
    for j in range(12):
        for x in range(-18*(j%2), 192, 36):
            d.rectangle((x, j*16, x+32, j*16+12), '#b56543' if (x+j)%4 else '#cc7951')
    d.rectangle((0, 172, 192, 192), '#bfb49c')
    d.rectangle((12, 16, 180, 171), '#27393c', '#412a20', 6)
    d.rectangle((22, 25, 170, 50), '#213539', '#d1aa69', 3)
    for x in (70, 96, 122):
        d.polygon([(x-8,38),(x,30),(x+8,38),(x,46)], '#ffe098')
    for x in (17, 128):
        d.rectangle((x, 81, x+46, 148), '#735141', '#dcac65', 3)
        for y in (101, 125):
            d.rectangle((x+5,y,x+41,y+9), '#ffc46e')
            d.line((x+2,y+11,x+44,y+11), '#301d16', 5)
        d.polygon([(x+4,91),(x+35,91),(x+4,124)], '#efd5a0')
    d.rectangle((70, 84, 121, 171), '#563527', '#dfb26d', 4)
    d.rectangle((78, 92, 113, 138), '#769291', '#251915', 3)
    d.polygon([(81,95),(107,95),(81,124)], '#e8ede0')
    d.ellipse((104, 141, 114, 151), '#ffd75e')
    for i in range(9):
        left = i*20+6
        cloth = '#b31c14' if i%2 else '#fae6b2'
        d.polygon([(left,75),(left+20,75),(left+29-2*i,52),(left+11-2*i,52)], cloth)
        d.pieslice((left,64,left+20,87),0,180,cloth)
    d.line((6,75,185,75), '#4a231a', 2)
    d.rectangle((63,172,129,180), '#e4cfaa', '#766055', 2)
    return image.resize((64, 64), Image.Resampling.LANCZOS)


def building():
    frames = []
    for mark in ('boot', 'house', 'dollar'):
        for state in ('n', 'p', 'b'):
            # All pixels participate in the hit test at 0x6A1420, even the corners.
            tile = pieces.tile(26, 25, 713, mark, state)
            if mark == 'house':
                d = ImageDraw.Draw(tile)
                d.line((22, 22, 13, 13), '#39261a', 6)
                d.line((22, 22, 13, 13), '#bb2119' if state != 'b' else '#a39988', 3)
                d.polygon([(10,10),(19,11),(11,19)], '#bb2119' if state != 'b' else '#a39988')
            pad = Image.new('RGBA', tile.size, '#443627')
            pad.alpha_composite(tile)
            frames.append(pad)
    star = Image.new('RGBA', (16, 14))
    d = ImageDraw.Draw(star)
    for length, ink in [(7, '#663a14'), (5.6, '#ffca49')]:
        points = []
        for i in range(10):
            r = length if i%2 == 0 else length*.5
            a = math.pi*i/5
            points.append((round(7.5+r*math.sin(a)), round(7-r*math.cos(a))))
        d.polygon(points, ink)
    d.line((7,4,5,7), '#ffffd9', 2)
    frames.extend([storefront(), star, star.crop((0,0,8,14))])
    frames.extend(stationery.merchandise(36, 36, i, 0) for i in range(3))
    return frames


def render():
    pictures = {}
    faces = timepiece.clock()
    for bank, frames in [(layout.TOOLBAR, window_icons()), (layout.SHOP, building()), (layout.DIAL, faces),
                         (layout.SWITCHES, timepiece.switches(faces[48])),
                         (layout.LOG, messages()), (layout.TAGS, tags()), (layout.ARROWS, arrows())]:
        assert len(frames) == len(layout.CITY[bank]), bank
        for index, image in enumerate(frames):
            pictures[layout.city_name(bank, index)] = image
    return pictures
