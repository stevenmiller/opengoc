# SPDX-License-Identifier: GPL-3.0-or-later
"""Print the later sittings (scene_plan.py).

They may use every ink the book already has: the attribute scenes and the order miniatures
brought skin, gold, green and blue. What is still missing gets a few slots of its own.
"""
from functools import lru_cache
from pathlib import Path
from random import Random

from PIL import Image, ImageChops, ImageColor, ImageDraw, ImageEnhance, ImageFilter, ImageOps

import catalog
import edges
import key_print
import staff_keys
import layout
import order_print
import scene_plan

ACROSS = 10
RIMS = {'red': '#e5221a', 'green': '#1fb43a', 'blue': '#2a5be0', 'gold': '#f79c10', 'yellow': '#f8dc48', 'white': '#fffaf0'}


def _sheet(sitting):
    return f'scenes-{sitting.tag}.png'


def _cell(i, side):
    x, y = i % ACROSS*side, i//ACROSS*side
    return x, y, x+side, y+side


def save(folder, studio):
    """Carry each complete sitting with its kit. An older studio keeps its old keys."""
    for sitting in scene_plan.SITTINGS:
        path = Path(folder)/_sheet(sitting)
        names = [f'scene-{name}-{cut}' for name, cut in sitting.MASTERS]
        if not any(name in studio for name in names):
            path.unlink(missing_ok=True)
            continue
        side = sitting.SIDE
        page = Image.new('RGBA', (ACROSS*side, -(-len(names)//ACROSS)*side))
        for i, name in enumerate(names):
            im = studio.get(name)
            if im is None or im.size != (side, side) or im.mode != 'RGBA' or not im.getchannel('A').getextrema()[1]:
                raise ValueError(f'Missing or invalid scene: {name}')
            page.paste(im, _cell(i, side)[:2])
        page.save(path)


def load(folder):
    """{(subject, cut): master} of every sitting the kit has."""
    shots = {}
    for sitting in scene_plan.SITTINGS:
        path = Path(folder)/_sheet(sitting)
        if not path.is_file():
            continue
        side = sitting.SIDE
        with Image.open(path) as page:
            if page.size != (ACROSS*side, -(-len(sitting.MASTERS)//ACROSS)*side) or page.mode != 'RGBA':
                raise ValueError(f'Invalid scene sheet: {path}')
            shots.update({key: page.crop(_cell(i, side)) for i, key in enumerate(sitting.MASTERS)})
    return shots


SLIP = {'800': 1, '640': 3}     # printed pixels to the right


def tab_wells(res, form, bank, strip, count):
    """Resting wells of the tabs down the edge of a spread."""
    w, h = layout.SIZES[res, bank, strip][:2]
    if form == 'booth':
        tw, th = layout.SIZES[res, 24, 39][:2]
        gap = int(res == '800')
        slots = [(w-tw if gap else 0, gap+i*(th+gap), tw, th) for i in range(count)]
    else:
        slots = layout.side_slots(w, h, count)
    return [tuple(a+b for a, b in zip((x, y, x, y), tab_face(form, tw, th))) for x, y, tw, th in slots]


def tab_face(form, w, h, muted=False):
    """The picture inside one tab: an open right side, or the closed booth."""
    if form == 'booth':
        rim = 0 if muted else 5 if h >= 53 else 4
        return rim, rim, w-rim, h-rim
    if form == 'face':
        rim = round(max(2, w*.12))+1
        return rim, rim, w, h-rim
    return 4, 5, w, h-5


@lru_cache(maxsize=2)
def seats(res):
    """Bank address -> [(subject, rectangle, state, round)], for all sittings."""
    result = {}
    for sitting in scene_plan.SITTINGS:
        for bank, bg, pressed, names in sitting.rails:
            for row, name in enumerate(names):
                for cover in (None, pressed+row):
                    x, y, side = layout.rail_key(res, bank, bg, row, cover)
                    result.setdefault((bank, bg if cover is None else cover), []).append(
                        (name, (x+3, y+3, x+side-3, y+side-3), int(cover is not None), False))
        for strip, _, names in sitting.columns:
            for row, name in enumerate(names):
                x, y, side = layout.map_socket(res, layout.SIZES[res, 4, strip][0], row)
                if name:
                    result.setdefault((4, strip), []).append((name, (x+2, y+2, x+side-2, y+side-2), 0, False))
        for bank, bg, pressed, resting, *chosen in sitting.filters[res] if sitting.filters else ():
            w, h = layout.SIZES[res, bank, bg][:2]
            for name, (x, y, side) in zip(resting, catalog.sockets(w, h, bank*1000+bg, len(resting))):
                rim = int(side*.055+1)
                result.setdefault((bank, bg), []).append((name, (x+rim, y+rim, x+side-rim, y+side-rim), 0, False))
            for row, name in enumerate(chosen[0] if chosen else resting):
                for index, state in ((pressed+row, 1), (pressed+len(resting)+row, 2)):
                    w, h = layout.SIZES[res, bank, index][:2]
                    rim = int(min(w, h)*.055+1)
                    result[bank, index] = [(name, (rim, rim, w-rim, h-rim), state, False)]
        for form, bank, strip, names, pressed, muted, *chosen in sitting.tabs:
            result[bank, strip] = [(name, rect, 0, form) for name, rect in zip(names, tab_wells(res, form, bank, strip, len(names)))]
            for state, first in ((1, pressed), (2, muted)):
                shown = chosen[0] if chosen and state == 1 else names
                for i, name in enumerate(shown) if first is not None else ():
                    rect = tab_face(form, *layout.SIZES[res, bank, first+i][:2], state == 2)
                    result[bank, first+i] = [(name, rect, state, form)]
        for bank, strip, pressed, names in sitting.bare:
            for row, name in enumerate(names):
                x, y, side = layout.rail_key(res, bank, strip, row)
                result.setdefault((bank, strip), []).append((name, (x+3, y+3, x+side-3, y+side-3), 0, False))
                w, h = layout.SIZES[res, bank, pressed+row][:2]
                result[bank, pressed+row] = [(name, (4, 4, w-4, h-4), 1, False)]
        for (book, bank, index), (name, state, rim, circular) in sitting.keys.items():
            if book != res:
                continue
            if (bank, index) in result:
                raise ValueError(f'Two scenes for {res}/{bank}:{index}')
            if rim is None:
                x, y, side = layout.round_key(res, index-state, state)
                rect = (x+3, y+3, x+side-3, y+side-3)
            elif isinstance(rim, tuple):
                rect = rim
            elif rim == 'medal':
                w, h = layout.SIZES[res, bank, index][:2]
                side = min(w, h)
                x, y = (w-side)//2, (h-side)//2
                rect = (x, y, x+side, y+side)
            else:
                w, h = layout.SIZES[res, bank, index][:2]
                rect = (rim, rim, w-rim, h-rim)
            result[bank, index] = [(name, rect, state, circular)]
    return result


def base_of(name):
    return name.partition(':')[0]


@lru_cache(maxsize=1)
def _plans():
    return {name: sitting for sitting in scene_plan.SITTINGS for name in sitting.SUBJECTS}


def cut_of(shots, res, name, size=None):
    """The staging for this book, or for this well where one kit serves both sizes."""
    name = base_of(name)
    small = max(size) <= 22 if size and _plans()[name].kinds[name] in ('layer', 'plate') else res == '640'
    cut = 'small' if small else 'large'
    return cut if (name, cut) in shots else 'large' if cut == 'small' else 'small'


def _reduced(shots, res, name, size):
    """A transparent master at the printed size."""
    cut = cut_of(shots, res, name, size)
    layer = key_print.well(shots[name, cut].convert('RGBa'), _plans()[name].cuts(name)[cut][0], size, _native(name, cut, size))
    return layer.convert('RGBA')


def _native(name, cut, size):
    """Shrink the whole scene into a well clearly smaller than its own; otherwise trim the edge."""
    canvas, span = _plans()[name].cuts(name)[cut]
    side = round(canvas*30/span)
    paired = _plans()[name].kinds[name] == 'lens'  # stays on the grid of the approved plus key
    if max(size) >= .93*side or paired:
        return None
    return tuple(v*side/max(size) for v in size)


def marked(page, shots, res, name, mark):
    """A gang's colour along the edge of the well or the figure, or a small object laid over it."""
    if mark not in RIMS and mark != 'all':
        layer = _reduced(shots, res, 'over_'+mark, page.size)
        page.paste(layer, mask=layer.getchannel('A'))
        return
    if name+'_cut' not in _plans():
        for inset in range(1 if min(page.size) < 22 else 2):
            ImageDraw.Draw(page).rectangle((inset, inset, page.width-1-inset, page.height-1-inset), outline=RIMS[mark])
        return
    figure = _reduced(shots, res, name+'_cut', page.size).getchannel('A').point(lambda v: 255 if v > 110 else 0)
    edge = ImageChops.subtract(figure.filter(ImageFilter.MaxFilter(3)), figure)
    if mark != 'all':
        page.paste(RIMS[mark], mask=edge)
        return
    w, h = page.size
    for y in range(h):
        for x in range(w):
            if edge.getpixel((x, y)):
                side = 'white' if y > .72*h or y < .22*h and .3*w < x < .5*w else 'blue' if x < .3*w else 'green' if x > .7*w else \
                    'red' if x < .5*w else 'yellow'
                page.putpixel((x, y), ImageColor.getrgb(RIMS[side]))


def picture(shots, res, name, size, state, circular, baize=False):
    base, _, mark = name.partition(':')
    cut = cut_of(shots, res, base, size)
    stock = key_print.paper(size, Random(1927), key_print.BAIZE) if baize else None
    page = key_print.proof(shots[base, cut], _plans()[base].cuts(base)[cut][0], size, rest=_native(base, cut, size),
                           stock=stock)
    if mark:
        marked(page, shots, res, base, mark)
    if base == 'goblet' and state != 1:
        # A narrow brass lip against the dark door. The pressed picture
        # already sits inside a red frame; the disabled one dulls below.
        w, h = size
        pen = ImageDraw.Draw(page)
        pen.rectangle((0, 0, w-1, h-1), outline='#936433', width=2)
        pen.line([(0, h-1), (0, 0), (w-1, 0)], '#ffe09a')
        pen.line([(1, h-2), (w-2, h-2), (w-2, 1)], '#e8b862')
    if state == 2 and _plans()[base].kinds[base] != 'seal':
        page = ImageOps.colorize(page.convert('L'), '#74654f', '#e0d6bd')
    if _plans()[base].kinds[base] == 'seal' and state == 2:
        page = Image.blend(page.convert('RGB'), Image.new('RGB', size, '#dedbd0'), .74)
    return page


def inks(shots, colours, spare, fixed, table, count=6, reach=8):
    """The finished palette and the last table; every earlier ink keeps its slot."""
    if not shots:
        return colours, bytes(range(256))
    pages = order_print.resting(lambda res: {at: [w for w in wells if (base_of(w[0]), cut_of(shots, res, w[0])) in shots]
                                             for at, wells in seats(res).items()},
                                lambda *spec: picture(shots, *spec))
    colours, _, moved = order_print.claim(pages, colours, spare, fixed, table, count, reach)
    return colours, moved


def stock(shots, name, form, tone, old):
    """Print a weapon or car again in the frame its outline came from (enamel.weapon, vehicle).

    Returns the page and where it changed. A row keeps its outline, a cut-out for sale its white or red contour.
    """
    w, h = old.size
    art = shots[name, 'large']
    art = art.crop(art.getbbox())
    if tone == 'dull':
        grey = ImageOps.colorize(ImageOps.autocontrast(art.convert('L'), cutoff=2), '#33241a', '#d9bf92', mid='#8a6c48').convert('RGBA')
        grey.putalpha(art.getchannel('A'))
        art = grey
    elif tone == 'pressed':
        art = ImageEnhance.Brightness(art).enhance(.78)
    page = old.copy()
    if form == 'list':
        room, frame = (w-3, h-3), (w, h)
    else:
        room, frame = (w-4, h-4), (w+1, h+1)
    art = ImageOps.contain(art.convert('RGBa'), room, Image.Resampling.LANCZOS).convert('RGBA')
    art = art.filter(ImageFilter.UnsharpMask(radius=.8, percent=60, threshold=2))
    x, y = (frame[0]-art.width-1)//2, (frame[1]-art.height-1)//2
    cover = Image.new('L', old.size)
    cover.paste(art.getchannel('A'), (x, y))
    page.paste(art, (x, y), art)
    return page, cover.point(lambda v: 255 if v > 24 else 0)


# Banks outside the book, as scene_plan names them.
BANKS = {layout.TOOLBAR: 'icons', layout.SHOP: 'shop', layout.LOG: 'log', layout.TAGS: 'tags'}
# The two pixels round a street key: outer line, then upper left and lower right of the bevel.
STREET_RIMS = (('#7a1a14', '#fbf2cc', '#8a7a4c'), ('#c41a10', '#ff2a18', '#ff2a18'), ('#5a4c3c', '#b9ab8c', '#8f8268'),
               ('#a87838', '#e0a860', '#c88c40'), ('#c41a10', '#ff2a18', '#ff2a18'))
PLAIN = ('#38281d', '#f4dfae', '#94703f')  # a resting key outside the toolbars


def medal(shots, name, side, state, tone=None, res='800'):
    """A round picture sunk in a steel ring; the ring turns red when pressed. `tone` 'quiet' drains the colour."""
    n, rim = 4*side, 3
    page = picture(shots, res, name, (side-2*rim,)*2, 2 if state == 2 else 0, False).convert('RGB')
    if tone == 'quiet':
        page = Image.blend(page, ImageOps.colorize(page.convert('L'), '#5a5148', '#e6dcc6'), .72)
    edge, light, dark, line = (('#2c2824', '#e4ddca', '#968e7a', '#2c2824'), ('#c41a10', '#f43a22', '#d8200f', '#2a1210'),
                               ('#8d806a', '#e4dcc4', '#b9ae94', '#8d806a'))[state]
    key = Image.new('RGB', (n, n), edge)
    pen = ImageDraw.Draw(key)
    pen.ellipse((4, 4, n-5, n-5), dark)
    pen.pieslice((4, 4, n-5, n-5), 135, 315, light)
    pen.ellipse((4*rim-4, 4*rim-4, n-4*rim+3, n-4*rim+3), line)
    key = key.resize((side, side), Image.Resampling.BOX)
    well_ = Image.new('L', (n, n))
    ImageDraw.Draw(well_).ellipse((4*rim, 4*rim, n-4*rim-1, n-4*rim-1), 255)
    cover = well_.resize((side, side), Image.Resampling.BOX).crop((rim, rim, side-rim, side-rim))
    key.paste(page, (rim, rim), cover)
    return key


def has_thumbs(shots):
    return all((name, cut) in shots for name in ('thumb_up', 'thumb_down') for cut in ('large', 'small'))


def round_mask(side):
    disc = Image.new('L', (4*side,)*2)
    ImageDraw.Draw(disc).ellipse((0, 0, 4*side-1, 4*side-1), 255)
    return disc.resize((side, side), Image.Resampling.BOX).point(lambda v: 255 if v > 127 else 0)


def street_key(shots, name, size, state, form, plain=False):
    """One key of a toolbar or popup, rim and all."""
    w, h = size
    rim = 0 if form == 'full' else 2
    page = picture(shots, '640', name, (h-4, h-4) if form == 'coin' else (w-2*rim, h-2*rim), 2 if state == 2 else 0, False).convert('RGB')
    if not rim:
        return page
    line, light, dark = PLAIN if plain and not state else STREET_RIMS[state]
    key = Image.new('RGB', size, '#cdb98f')
    pen = ImageDraw.Draw(key)
    if form == 'disc':
        disc = Image.new('L', (4*w, 4*h))
        ImageDraw.Draw(disc).ellipse((8, 8, 4*w-9, 4*h-9), 255)
        key.paste(line, (0, 0, w, h))
        key.paste(page, (rim, rim), disc.resize(size, Image.Resampling.BOX).crop((rim, rim, w-rim, h-rim)))
        return key
    if state == 2:
        page = ImageOps.autocontrast(page.convert('L'), cutoff=1)
        page = ImageOps.colorize(page, '#4e4430', '#ece2c4', mid='#b4a684')
    key.paste(page, ((w-page.width)//2, rim))
    if state == 4:
        # Struck out, but still to be recognised under two thin strokes.
        dull = ImageOps.colorize(key.convert('L'), '#2a201a', '#e8d8bc', mid='#94806a')
        key.paste(Image.blend(key, dull, .7))
        pen.line((2, 2, w-3, h-3), '#e8200f', 2)
        pen.line((2, h-3, w-3, 2), '#e8200f', 2)
    pen.rectangle((0, 0, w-1, h-1), outline=line)
    pen.line((1, h-2, 1, 1, w-2, 1), light)
    pen.line((w-2, 1, w-2, h-2, 1, h-2), dark)
    return key


def shop_key(shots, name, size, state):
    """A key of the building window: the personnel page's field and sign, before its square cream rim."""
    if name == 'wage':
        page = key_print.money(size, 'shop', (13, 12))
    else:
        w, h = size
        page = staff_keys.field(name, 'shop', size)
        well = w-4, h-4
        page.paste(key_print.proof(shots[name, 'small'], _plans()[name].cuts(name)['small'][0], well, rest=_native(name, 'small', well),
                                   stock=page.crop((2, 2, w-2, h-2))), (2, 2))
        if name == 'homeward':      # its own sky is brighter than the field of the other keys
            page = ImageChops.multiply(page, Image.new('RGB', size, '#dfd3bc'))
    if state == 2:
        page = ImageOps.colorize(ImageOps.autocontrast(page.convert('L'), cutoff=1), '#4a4030', '#ddd3b8', mid='#a3967a')
    return page


def stamp_street(shots, bank, frame, size, pixels, colours):
    """Paint the keys of one street frame inside the outline it has."""
    target = Image.frombytes('L', size, pixels)
    for sitting in scene_plan.SITTINGS:
        for name, box, state, form in sitting.street.get((bank, frame), ()) if shots else ():
            if form == 'cut':
                # The subject alone, on the plate it had: the old mark goes under a strip from beside it.
                target.paste(target.crop((2*box[0]-box[2], box[1], box[0], box[3])), box[:2])
                layer = _reduced(shots, '800', name, (box[2]-box[0], box[3]-box[1]))
                plate = Image.frombytes('RGB', layer.size, b''.join(bytes(colours[v]) for v in target.crop(box).tobytes()))
                plate.paste(layer, mask=layer.getchannel('A'))
                mask = ImageChops.multiply(layer.getchannel('A').point(lambda v: 255 if v > 24 else 0),
                                           target.crop(box).point(lambda v: 255 if v else 0))
                target.paste(Image.frombytes('L', layer.size, key_print.etch(plate, colours)), box[:2], mask)
                continue
            mask = target.crop(box).point(lambda v: 255 if v else 0)
            if bank == 'shop' and form == 'key':
                key = shop_key(shots, name, (box[2]-box[0], box[3]-box[1]), state)
                target.paste(key_print.engrave(key, 'shop', state, colours)[0], box[:2], mask)
                continue
            if form.startswith('medal'):
                side = box[2]-box[0]
                cover = edges.disc((side, side))
                key = Image.composite(medal(shots, name, side, state, form.partition(':')[2]), printed(target.crop(box), colours), cover)
                mask = ImageChops.multiply(mask, cover.point(lambda v: 255 if v > 12 else 0))
            else:
                key = street_key(shots, name, (box[2]-box[0], box[3]-box[1]), state, form, bank != 'icons' or frame == 4)
            target.paste(Image.frombytes('L', key.size, key_print.etch(key, colours)), box[:2], mask)
    return target.tobytes()


def bare_edge(bank, frame):
    """How far a new socket reaches beyond its picture, on the rails that had none. Zero elsewhere."""
    for sitting in scene_plan.SITTINGS:
        for strip, rail, pressed, names in sitting.bare:
            if bank == strip and (frame == rail or pressed <= frame < pressed+len(names)):
                return 3 if frame == rail else 4
    return 0


def clean_top(target, rect):
    """Rub out the square tile that a lieutenant's tab was drawn with (pieces.side_tab).

    It sat in the upper half and shows round the corner of the new picture. The lower half has
    the same rim without it, so turn that over. No transparent pixel changes.
    """
    x0, y0, x1, y1 = rect
    x0, y0, y1 = x0-2, y0-2, y1+2
    half = (y1-y0)//2
    upper = x0, y0, x1, y0+half
    lower = ImageOps.flip(target.crop((x0, y1-half, x1, y1)))
    solid = [im.point(lambda v: 255 if v else 0) for im in (lower, target.crop(upper))]
    target.paste(lower, upper, ImageChops.multiply(*solid))


def printed(indices, colours):
    """What is on the page already, in RGB."""
    page = Image.frombytes('P', indices.size, indices.tobytes())
    page.putpalette([v for rgb in colours for v in rgb])
    return page.convert('RGB')


def stamp(shots, res, bank, frame, pixels, colours):
    size = layout.SIZES[res, bank, frame][:2]
    for sitting in scene_plan.SITTINGS:
        spec = sitting.stock.get(frame) if bank == 16 else None
        if spec and (spec[0], 'large') in shots:
            old = Image.frombytes('L', size, pixels)
            coloured = old.convert('P')
            coloured.putpalette([v for c in colours for v in c])
            page, changed = stock(shots, *spec, coloured.convert('RGB'))
            changed = ImageChops.multiply(changed, old.point(lambda v: 255 if v else 0))
            old.paste(Image.frombytes('L', size, key_print.etch(page, colours)), (0, 0), changed)
            return old.tobytes()
    wells = [well for well in seats(res).get((bank, frame), ()) if (base_of(well[0]), cut_of(shots, res, well[0])) in shots]
    if not wells:
        return pixels
    target = Image.frombytes('L', size, pixels)
    edge = bare_edge(bank, frame)
    if edge:
        # These rails were drawn without keys: cut the same sockets as in the others.
        import fittings
        for name, (x0, y0, x1, y1), state, _ in wells:
            box = x0-edge, y0-edge, x1+edge, y1+edge
            key = fittings.socket(max(box[2]-box[0], box[3]-box[1]), pressed=state == 1).convert('RGB')
            key = key.resize((box[2]-box[0], box[3]-box[1]), Image.Resampling.LANCZOS)
            place = target.crop(box).point(lambda v: 255 if v else 0)
            target.paste(Image.frombytes('L', key.size, key_print.etch(key, colours)), box[:2], place)
    for name, rect, state, circular in wells:
        inside = rect[2]-rect[0], rect[3]-rect[1]
        if circular == 'face':
            clean_top(target, rect)
        # A transparent pixel stays transparent, whatever the shape of the well.
        mask = target.crop(rect).point(lambda v: 255 if v else 0)
        # A round key is printed square: edges.finish cuts it to its disc and lays the rim over it. The newspaper's
        # seals and the tabs lie in a frame that is already printed, so they are blended into that.
        cover = None
        if circular is True and (bank, layout.index_800(res, bank, frame)) not in edges.ROUND:
            cover = edges.disc(inside)
        elif circular and circular not in (True, 'medal'):
            n, (w, h) = edges.SS, inside
            cover = Image.new('L', (w*n, h*n))      # 'booth' is closed, the other tabs run off the right edge
            ImageDraw.Draw(cover).rounded_rectangle((0, 0, w*n-1 if circular == 'booth' else (w+20)*n, h*n-1), 3*n if circular == 'booth' else w//5*n, 255)
            cover = cover.resize(inside, Image.Resampling.BOX)
        if circular == 'medal':
            page, mask = medal(shots, name, inside[0], state, res=res), ImageChops.multiply(mask, round_mask(inside[0]))
        else:
            # A chosen roster tab is cut off-centre: slip the picture back to where the resting one has it.
            slip = SLIP[res] if circular == 'face' and state == 1 else 0
            page = picture(shots, res, name, (inside[0]+2*slip, inside[1]), state, circular, baize=bank == 4).crop((0, 0, *inside))
        if cover:
            page = Image.composite(page.convert('RGB'), printed(target.crop(rect), colours), cover)
            mask = ImageChops.multiply(mask, cover.point(lambda v: 255 if v > 12 else 0))
        target.paste(Image.frombytes('L', inside, key_print.etch(page, colours)), rect[:2], mask)
    return target.tobytes()


def stamp_board(shots, res, bank, places, size, pixels, colours):
    """Print whole frames of a bank where they were laid on a larger picture: {frame: upper left corner}."""
    target = Image.frombytes('L', size, pixels)
    for frame, (x, y) in places.items():
        w, h = layout.SIZES[res, bank, frame][:2]
        part = target.crop((x, y, x+w, y+h))
        target.paste(Image.frombytes('L', (w, h), stamp(shots, res, bank, frame, part.tobytes(), colours)), (x, y))
    return target.tobytes()
