# SPDX-License-Identifier: GPL-3.0-or-later
"""Make private, graded proof sheets from a full art_review pack, not an install.

The grades describe the pre-pilot edition. Read the visible pixels after packing;
use the catalogue for locations, but follow current recipes for the print method.
"""
import argparse
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

import art_catalog as atlas
from ui_art import layout
import catalog
import city
import enamel
import fittings
import skills


# An illustrated key and a simple functional mark can both be finished work.
GRADES = {'A': 'Keep', 'B': 'Improve model or print', 'C': 'Redesign'}
INK = '2D drawing'
MODEL = 'Blender model'
PRESS = '2D punch in Blender relief'
MIX = 'Blender Grease Pencil / mixed'
CAST = MODEL + ' + ink'
VERBS = dict(enumerate('destination guard ledger - - rate key purse gift shop - - glasses - patrol recruit - letter demand warning captive break-in - lookout fist bomb grave window flame - - freight'.split()))
VERBS.update({36: 'audit', 38: 'payroll', 39: 'change course', 40: 'ballot', 41: 'payment'})


def subject(name):
    return VERBS.get(name, str(name)) if name is not None else 'empty'


def cast(name):
    key = enamel.ALIASES.get(name, name)
    if key is None:
        return 'A', INK
    if key in enamel.SOLIDS or key in enamel.PORTRAITS:
        return 'B', MODEL
    if key in ('left', 'right', 'up', 'down', 'check', 'cross'):
        return 'A', PRESS
    return 'C', PRESS


def rail(names):
    grades, sources = zip(*(cast(n) for n in names))
    return max(grades), ' + '.join(dict.fromkeys(sources)), ', '.join(map(subject, names))


def overrides(res):
    """The final socket pass supersedes several nominal catalogue entries."""
    result = {}
    for f, bg, first, blank in fittings.groups():
        names = catalog.L[f][bg][1]
        grade, method, subjects = rail(names)
        side = 28 if res == '640' else 36
        result[f, bg] = grade, method, f'{side} px keys: {subjects}'
        for j, name in enumerate(names):
            result[f, first+j] = *cast(name), subject(name) + ' pressed'
            disabled = blank+j+int(res == '640' and (f, blank) == (9, 18))
            result[f, disabled] = 'A', INK, 'empty well'
    for f in (5, 26, 29):
        for start, recipe in catalog.L[f].items():
            if recipe[0] != 'filters':
                continue
            names = recipe[1] if (f, start) != (26, 229) else ('shop',)*5
            first = catalog.NARROW[start] if f == 5 else start+1
            size = layout.SIZES[res, f, start][:2]
            side = catalog.sockets(*size, f*1000+start, len(names))[0][2]
            result[f, start] = 'B', CAST, f'{side} px keys: ' + ', '.join(names)
            for j, name in enumerate(names):
                art = MIX if (f, first+j) == (26, 248) else MODEL
                for step, state in enumerate(('pressed', 'muted')):
                    result[f, first+j+step*len(names)] = 'B', art, f'{name} {state}'
    for f, i, _ in (*fittings.close_keys(res), *fittings.accept_keys(res), *fittings.pay_keys(res)):
        label = 'amount arrow' if f == 27 or (f == 0 and i < 35) else 'decision mark'
        result[f, i] = 'A', INK, label
    return result


def book(res, f, i, size):
    ix = layout.index_800(res, f, i)
    kind, *args = catalog.entry(f, ix, *size, res)
    label = ' '.join([kind, *map(str, args)])
    if f in (0, 2) and i <= 4:
        tabs = layout.TAB_ICONS[f]
        method = MIX if (f, i) == (2, 3) else INK + ' + map in ' + MIX if (f, i) == (2, 0) else INK
        return 'A', method, ', '.join(tabs) if not i else tabs[i-1] + ' selected'
    if f == 2 and i in (121, 122):
        return 'A', INK, 'brass help'
    if f == 2 and i in (123, 124) or kind == 'streets':
        return 'A', MODEL, 'corner office'
    if f == 0:
        if 6 <= i <= 20:
            name = ('boot', 'revolver', 'team', 'ladder down', 'pay')[(i-6)//3]
            if i in (14, 17, 20):
                return 'A', MIX if i == 20 else INK, name + ' blank'
            return 'C', (MIX, MIX, MODEL, PRESS, MIX)[(i-6)//3], name + (' idle', ' pressed', ' muted')[i%3]
        if i == 30 or 63 <= i <= 70:
            return 'B', CAST, 'staff portrait tabs'
        if i in (35, 36, 38, 39, 99, 100):
            return 'B', PRESS, 'orders' if i in (38, 39) else 'reports'
        if i == 28:
            return 'B', MODEL, 'bars'
        if kind == 'scene':
            return 'C', INK, label
    if kind == 'arrow':
        return 'A', PRESS if (f, i) not in ((18, 23), (18, 26)) else INK, label
    if f == 4 and kind == 'maprail':
        side = round(29*layout.SCALE[res])
        return 'C', rail(args[0])[1], f'{side} px keys: ' + ', '.join(args[0])
    if f == 4 and kind == 'tile' and args[0]:
        return 'C', cast(args[0])[1], label
    if f == 9 and i in (24, 25, 26, 27, 31, 32, 34, 35):
        return 'A', INK, 'rolodex navigation'
    if (f, i) == (10, 0):
        return 'B', MODEL, 'rolodex with scales'
    if f == 13 and i in (14, 15, 16):
        return ('A', MIX, 'empty') if i == 16 else ('C', MIX, 'card ledger')
    if f == 16:
        if i < 7:
            return 'A', CAST if i in (0, 2) else INK, ('pool / vehicle / weapon', 'pool', 'vehicle', 'weapon', 'empty', 'empty', 'empty')[i]
        if i in (*range(31, 37), *range(55, 58), *range(67, 70)):
            return 'B', CAST, 'transfer ' + ('weapon' if i < 37 else 'vehicle') + (' give' if i < 34 or i >= 67 else ' return')
        if 76 <= i <= 79:
            return 'C', MIX, 'market switch'
        if kind in ('side', 'car'):
            return 'B', MODEL, ('buy ' if 13 <= i <= 30 or 58 <= i <= 66 else 'list ') + label
    if f == 18 and i <= 20:
        return 'B', INK, 'press seal ' + label
    if f == 19 and i in (7, 8, 9):
        return 'B', CAST, ('frontage', 'city', 'vault')[i-7]
    if f == 20 and kind in ('tile', 'graph') and args[0]:
        return 'C', MIX, label
    if f == 22 and i in (44, 45):
        return 'A', CAST, 'mixer grip'
    if f == 24 and i not in (*range(11, 17), 34, 63):
        if kind == 'offer-choice' and args[1]:
            return 'A', INK, 'blocked offer'
        return 'C', MIX, 'diplomacy ' + label
    if kind == 'merchandise':
        return 'B', MODEL, ('bottle', 'ingots', 'vase')[args[0]]
    if kind == 'scene':
        return 'B', CAST, label
    if kind == 'skillrail':
        side = 32 if res == '640' else 40
        return 'C', MIX, f'{side} px keys: ' + ', '.join(skills.SCENES)
    if kind == 'skillcut':
        return 'C', MIX, skills.SCENES[args[0]]
    if kind in ('tile', 'round'):
        if kind == 'round' and f in (0, 2, 7, 9, 13, 16) and args[0] in ('coin', 'document', 'priority', 'privacy', 'wait', 'weekly', 'left', 'right'):
            return 'C', MIX, label
        return *cast(args[0]), subject(args[0]) + ' ' + args[1]
    if kind == 'pie' or kind == 'tender' and args[0] != 'roll':
        return 'B', MIX, label
    if kind == 'tender':
        return 'B', MODEL, 'banknotes'
    return 'A', INK, label


def windows():
    """Index city.window_icons in the same order, including combined strips."""
    strips = [city.STREET, city.MAP, city.MAP, city.PERSON, city.ORDERS, city.LOG, city.BUSINESS, city.LEGEND, ()]
    keys = (city.STREET + ('play',) + catalog.LAYERS + city.PERSON + city.PERSON[2:] + city.ORDERS +
            (None,)*5 + city.LOG + ('bell', 'bell', 'left', 'right') + city.LOG + ('bell', 'left', 'right') +
            city.BUSINESS*2 + city.LEGEND*2 + (None, 'flip', 'flip'))
    frames = strips + [(k,) for k in keys] + [city.LOG + city.FILTERS] + [(k,) for k in city.FILTERS]
    assert len(frames) == len(layout.WINDOW)
    for names in frames:
        if not names or names == (None,):
            yield 'A', INK, 'rail / veil'
            continue
        methods = []
        for name in names:
            if name == 'cross':
                methods.append(INK)
            elif city.street_mark(name, 24) is not None:
                methods.append(MIX)
            else:
                methods.append(cast('fedora' if name in city.FILTERS[:4] else name)[1])
        pitch = ('22 px keys: ' if names == city.ORDERS else '24 px keys: ') if len(names) > 1 else ''
        yield 'A' if names == ('cross',) else 'C', ' + '.join(dict.fromkeys(methods)), pitch + ', '.join(map(subject, names))


def outside(path, kind, pal, i, group, strips):
    if path == layout.TOOLBAR:
        return strips[i]
    if kind == 'bmp' or group.area == 'rooftop':
        return 'B', MODEL, group.where
    if pal == 'menu' and Path(path).name != layout.FLAGS_FILE:
        name = layout.MENU_BUTTONS[i][2]
        if i in (3, 4):
            return 'C', PRESS, name
        if i in (7, 8):
            return 'B', MODEL, name
        return 'C' if i == 10 else 'A', MODEL if i in (0, 1, 2, 9, 11, 12, 15, 16) else INK, name
    if path == layout.SHOP:
        label = ('boot', 'return', 'pay', 'frontage')[i//3] if i < 10 else 'star' if i < 12 else 'goods'
        return ('C' if i < 9 else 'A' if i in (10, 11) else 'B'), (INK if i < 3 or i in (10, 11) else CAST), label
    if Path(path).stem == 'Buttons':
        return ('A', INK, ('cancel', 'yes', 'no', 'ok')[i//2-2]) if 4 <= i <= 11 else ('C', INK, 'stand-in')
    if path == layout.ARROWS:
        return 'A', INK if i >= 4 else PRESS, ('up', 'down', 'up', 'down', 'tick', 'cross')[i]
    if path == layout.TAGS:
        return 'C', PRESS, ('fedora', 'tag', 'up', 'down', 'up', 'down', 'flip', 'bell')[i//2]
    if path == layout.LOG:
        actions = ('eye', 'bin', 'first', 'step back', 'step ahead', 'last')
        return 'C', PRESS, ('eye / bin', 'log navigation')[i] if i < 2 else actions[(i-2)%6]
    if group.area == 'cursors' and 21 <= i <= 24:
        return 'C', INK, 'order pointer'
    improve = path == layout.DIAL or pal in ('menu', 'symbols')
    return 'B' if improve else 'A', INK, group.full_pack.split('·')[-1].strip()


def inventory(pack):
    """One entry per addressable frame, not per possible dressed character."""
    overrides_by_size = {r: overrides(r) for r in layout.SETS}
    strips = list(windows())
    for group in atlas.categories_groups(None):
        if group.area not in ('organiser', 'windows', 'cursors', 'menu', 'plan', 'rooftop'):
            continue
        for path, kind, pal, frames, _ in group.files:
            if kind not in ('spr', 'bmp', ('tyl', 32)):
                continue
            if group.area == 'organiser' and kind == 'bmp':
                continue
            data = pack.frames(path, kind)
            for i in (frames if frames is not None else range(len(data))):
                im = pack.image(data[i], pal)
                where = group.where
                if group.file_no is not None:
                    r, f = pal[4:], group.file_no
                    info = overrides_by_size[r].get((f, i)) or book(r, f, i, im.size)
                    if f == 9 and i >= 24:
                        where = 'Case / person rolodex'
                    if f == 0 and 6 <= i <= 20:
                        where = 'Staff card / roster (shared)'
                    if f == 4:
                        where = 'City Plan right rail'
                elif kind == ('tyl', 32):
                    info = 'B', MODEL, 'plan block / plaque'
                else:
                    info = outside(path, kind, pal, i, group, strips)
                    if path == layout.TOOLBAR:
                        where = next((s for a, b, s in ((3, 4, 'Person popup'), (30, 48, 'Person popup'),
                            (5, 5, 'Log strip'), (6, 6, 'Business popup'), (7, 7, 'Legend'), (64, 71, 'Business popup'),
                            (72, 77, 'Legend'), (81, 87, 'Log filters')) if a <= i <= b), where)
                yield path, i, im, where, info
    for path, (area, where, _, _) in atlas.ADDITIONS.items():
        if area == 'fonts' or path.endswith(('Desk.bmp', 'plan-courts.tyl')):
            continue
        kind = atlas.ADD_KINDS[Path(path).suffix]
        pal = atlas.ADD_PAL.get(Path(path).name, 'book' + Path(path).parent.name)
        data = pack.frames(path, kind)
        for i, frame in enumerate(data):
            if path.endswith('landmarks.spr'):
                if i % 10 < 9:  # Nine roof cells are terrain. The tenth is a plan sign.
                    continue
                info = 'C', CAST, 'plan emblem'
            elif path.endswith('JailShadow.spr'):
                w, h, pixels = frame
                frame = Image.new('RGBA', (w, h), 'black')
                frame.putalpha(Image.frombytes('L', (w, h), pixels))
                info = 'A', INK, 'bars shadow'
            elif path.endswith('StarOutline.spr'):
                info = 'A', INK, 'empty rating'
            elif kind == 'props':
                names = {'DeskProps': 'coffee pen watch banknote ashtray',
                         'DeskClutter': 'folder newspaper matches coins drink telephone pad',
                         'DeskExtras': 'letters extension dish tumbler cash'}
                info = 'A', MODEL, names[Path(path).stem].split()[i]
            else:
                info = 'B', CAST, Path(path).stem
            yield path, i, pack.image(frame, pal), where, info
    for path in sorted((pack.root / 'Graphics/Portraits').glob('*/*.spr')):
        rel = path.relative_to(pack.root).as_posix()
        for i, frame in enumerate(pack.frames(rel, 'spr')):
            yield rel, i, pack.image(frame, 'portraits'), 'Cards, menus and popups', ('B', MODEL, 'portrait layer')
    for path in sorted((atlas.ROOT / 'assets').glob('*.ico')):
        with Image.open(path) as icon:
            for size in sorted(icon.ico.sizes()):
                yield 'assets/'+path.name, size[0], icon.ico.getimage(size).convert('RGBA'), 'Executable (outside pack)', ('B', 'Project artwork', 'icon by edge')


def sheet(rows, out, title, columns=12, step=112):
    height = step+12
    page = Image.new('RGB', (columns*step+24, 56+height*((len(rows)+columns-1)//columns)), '#252125')
    d = ImageDraw.Draw(page)
    font = ImageFont.load_default(9 if step < 100 else 11)
    d.text((14, 10), title, '#f3dcab', font=ImageFont.load_default(21))
    for n, (tag, image) in enumerate(rows):
        x, y = 12+n%columns*step, 44+n//columns*height
        d.rectangle((x+1,y,x+step-2,y+step-6), '#b9ac97')
        thumb = image.copy()
        thumb.thumbnail((step-8, step-11), Image.Resampling.LANCZOS)
        page.paste(thumb, (x+(step-thumb.width)//2, y+(step-thumb.height)//2-3), thumb)
        d.text((x+2, y+step-4), tag, '#fcf2df', font=font)
    if out:
        page.save(out)
    return page


def rails(sections, out):
    """Keep embedded strip pictures readable even when their backing is page height."""
    bands = []
    for (grade, group), rows in sorted(sections.items()):
        for vertical in (True, False):
            strips = [(tag, im) for tag, im in rows if max(im.size) > 112 and min(im.size) <= 100
                      and (im.height > im.width) == vertical]
            if not strips:
                continue
            x, y, line = 12, 44, 0
            positions = []
            for tag, im in strips:
                width = max(im.width, 90) + 12
                if x+width > 1440:
                    x, y, line = 12, y+line, 0
                positions.append((tag, im, x, y))
                x += width
                line = max(line, im.height+32)
            band = Image.new('RGB', (1440, y+line+8), '#302a29')
            d = ImageDraw.Draw(band)
            d.text((12, 10), f'{grade}   /   {group}    •    1x', '#efcf93', font=ImageFont.load_default(18))
            for tag, im, x, y in positions:
                d.text((x, y), tag, '#ffedcd')
                band.paste(im, (x, y+17), im)
            bands.append(band)
    roll = Image.new('RGB', (1440, sum(im.height for im in bands)))
    y = 0
    for band in bands:
        roll.paste(band, (0, y))
        y += band.height
    roll.save(out/'strips.png')


def guide(pack, out):
    """Attach five native crops to the recipe without checking in any renders."""
    from ui_art.trio import tab_box
    crops = []
    for f, i, label in [(0, 1, 'Three coats'), (0, 3, 'Scales'), (0, 4, 'Dove'),
                        (2, 121, 'Help'), (2, 123, 'Corner')]:
        path = 'Graphics/Interface/800/' + layout.FILE_NAMES[f]
        crop = pack.image(pack.frames(path, 'spr')[i], 'book800')
        if i <= 4:
            crop = crop.crop(tab_box('800', i, tab=i, file=f))
        else:
            crop = crop.crop(crop.getbbox())
        crop.save(out/f'crop-{f}-{i}.png')
        crops.append((f'{f}:{i}  {label}', crop))
    width = 20 + sum(4*im.width+16 for _, im in crops)
    height = 116 + 4*max(im.height for _, im in crops)
    plate = Image.new('RGB', (width, height), '#302729')
    draw = ImageDraw.Draw(plate)
    x = 20
    for label, crop in crops:
        draw.text((x, 10), label, '#ecd9b4', font=ImageFont.load_default(14))
        for scale, y in ((1, 32), (4, 100)):
            large = crop.resize((scale*crop.width, scale*crop.height), Image.Resampling.NEAREST)
            plate.paste(large, (x, y), large)
        x += 4*crop.width+16
    plate.save(out/'references.png')
    recipe = (atlas.ROOT/'docs/design/art-recipe.md').read_text(encoding='utf8')
    page = recipe.split('## Illustrated keys at book size\n', 1)[1].split('\n## ', 1)[0]
    page = page.replace('Open `style/guide.md`. ', '![Five packed reference crops](references.png)\n\n')
    (out/'guide.md').write_text('# Illustrated keys at book size\n'+page, encoding='utf8')


def build(root, out, guide_only=False):
    if out.is_relative_to(atlas.ROOT) or out.is_relative_to(root) or not (root/'Graphics/Interface/print-ui').is_file():
        raise ValueError('Use a full review pack and a separate private output outside the repository')
    out.mkdir(parents=True, exist_ok=True)
    pack = atlas.Pack(root)
    if guide_only:
        return guide(pack, out)
    sections = {}
    seen = set()
    lines = []
    for path, i, im, where, (grade, method, label) in inventory(pack):
        if (path, i) in seen:
            raise ValueError(f'Duplicate frame: {path}:{i}')
        seen.add((path, i))
        name = Path(path).name
        f = layout.FILE_NAMES.index(name) if name in layout.FILE_NAMES else None
        bank = str(f) if f is not None else Path(path).stem
        group = 'layers-'+Path(path).parent.name if '/Portraits/' in path else '640' if '/640/' in path else 'main'
        bucket = sections.setdefault((grade, group), [])
        number = len(bucket)
        page = f'{grade}-{group}-{1+number//120:02}'
        tag = f'{bank}:{i}'
        bucket.append((tag, im))
        address = path.removeprefix('Graphics/') + ':' + str(i)
        if f is not None:
            address = f'{tag} · {address}'
        lines.append(f'| {grade} | {page} · {number%120+1} | {address} | {im.width} × {im.height} | {where} | {label} | {method} |')
    expected = {(f'Graphics/Interface/{r}/{layout.FILE_NAMES[f]}', i) for r in layout.SETS
                for f, i in (*layout.SPRITES[r], *layout.page_sprites(r))}
    expected.update((bank, i) for bank, frames in layout.CITY.items() for i in range(len(frames)))
    if expected - seen:
        raise ValueError(f'Missing frames: {sorted(expected-seen)}')
    note = ['# Illustrated icon audit · before the pilot', '',
            'Start with [the contact sheet](contact.png): A, B and C from the 800 book and shared UI, in that order. '
            'See [the long strips at 1×](strips.png) for the resting pictures baked into toolbars and filters. '
            'The detailed pages below keep the bank labels and include both sizes, all states and portrait parts.', '',
            'First pass: 0:6/9/15/12/18 and the plus lens in 4:0/2. These are adjacent, heavily used, '
            'and mix four different kinds of print. Next compare map overlays, action strips, the incident pictures and '
            'street tools. Keep the black resource selectors; improve the lighting on the separate market and list models.', '',
            'Full studio, tailored tabs. **A** keep: illustrated or a crisp, deliberately simple small mark. '
            '**B** improve the model, lighting or reduction. **C** replace the old sign or stand-in. '
            'Grade the whole frame, including embedded strips; a strip can contain stronger individual keys.', '',
            'Counts are packed frames, **not unique designs**. Detailed sheets read left to right, 12 across. '
            'Main = 800 book and shared UI. Numbers before a colon are book bank IDs; filenames below are relative to Graphics. '
            'Frame numbers are zero based. Small pieces appear at 1×; large pieces fit the cell. Sizes below include transparent shoulders. '
            'The 640 book is separate because some frames move or change subject. The portrait appendices are component cuts, not complete sitters.', '',
            'Includes neutral covers, card stock, spare slots and masks for completeness. A reserved frame is not proof of a live draw. '
            'Excludes bank padding, fonts, full book backgrounds, world terrain and actors; includes plan blocks, stamps and traffic. '
            'The launcher uses project icons, not pack banks (ICO suffix = edge). No install pictures or recoloured install art are inputs. '
            'Muted variants are made from our own art. Methods refer to the subject, not the surrounding paper. '
            'For a relief, a drawn punch is cast in Blender; mixed marks are not necessarily full 3D models.', '']
    # One continuous overview. Render in grade bands to keep it readable on zoom.
    bands = []
    for grade, title in GRADES.items():
        rows = sections[grade, 'main']
        bands.append(sheet(rows, None, f'{grade}    /    {title}    /    {len(rows)} frames', 28, 88))
    overview = Image.new('RGB', (bands[0].width, sum(im.height for im in bands)))
    y = 0
    for band in bands:
        overview.paste(band, (0, y))
        y += band.height
    overview.save(out/'contact.png')
    rails(sections, out)
    for (grade, group), rows in sorted(sections.items()):
        links = []
        for start in range(0, len(rows), 120):
            name = f'{grade}-{group}-{1+start//120:02}'
            sheet(rows[start:start+120], out/(name+'.png'), f'{name}    /    {GRADES[grade]}')
            links.append(f'[{1+start//120}]({name}.png)')
        note.append(f'- **{grade} · {group}** ({len(rows)}): ' + ' · '.join(links))
    note += ['', 'Grade | Sheet · cell | Bank:frame | 1× px | Where | Picture | Made with', '---|---|---|---|---|---|---', *lines]
    (out/'NOTE.md').write_text('\n'.join(note)+'\n', encoding='utf8')
    print(f'{len(seen)} frames; {len(expected)} required book and city addresses checked')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('pack', type=Path)
    parser.add_argument('out', type=Path)
    parser.add_argument('--guide', action='store_true', help='just the style page with five reference crops')
    args = parser.parse_args()
    build(args.pack.resolve(), args.out.resolve(), args.guide)
