# SPDX-License-Identifier: GPL-3.0-or-later
"""Render the kit's own reliefs once and reuse each sitting at both resolutions.

python tools/ui_art/enamel.py <blender> <portrait-png-directory> <studio-directory> [--cache <folder>]

With --cache, a Blender render whose inputs have not changed is copied from the folder
(render_cache.py): one entry per script, and one per sitting of scene_models.py.
"""
from pathlib import Path
import subprocess
import sys
import tempfile

import numpy as np
from PIL import Image, ImageDraw, ImageEnhance, ImageFilter, ImageOps

sys.path.insert(1, str(Path(__file__).resolve().parents[1]))
from blender.portraits import convert  # noqa: E402

# The order columns and the toolbar share subjects, including the map fist.
ALIASES = {24: 'fist', 25: 'bomb', 28: 'fire', 'bust_hat': 'hat', 'bust': 'bare', 'shop': 'house', 'crowd': 'trio'}
SOLIDS = {'fire', 'bomb', 'fist', 'pistol', 'dollar', 'zoom', 'zoom_in', 'scales', 'blank', 'watch', 'bottle', 'ingots', 'vase'}
PORTRAITS = {'hat', 'bust_hat', 'bare', 'bust', 'uniform', 'trio', 'crowd'}
# The portrait keys: a face ID from the card studio, then its clothes in layout.CELLS' words.
SITTINGS = {
    'hat': (9, 'tie garnet', 'jacket pinstripe', 'fedora black'), 'bare': (21, 'tie royal', 'jacket navy'), 'uniform': (5, 'patrol'),
    'clerk': (16, 'tie garnet', 'jacket brown'), 'counsel': (17, 'tie black', 'jacket pinstripe'),
    'west': (0, 'tie royal', 'jacket navy', 'fedora tan'), 'east': (12, 'tie black', 'jacket black', 'fedora brown'),
}
TRANSFERS = {'give_weapon', 'return_weapon'}
OFFICE_CREDIT = None
ART = {}
# Set while the organiser's map tool strip (file 4) is drawn.
BAIZE = False
WEAPON_ART = {}
OFFICE = {
    'main': 'main', 'new': 'new-game', 'details': 'details', 'missions': 'scene-select',
    'gameoptions': 'game-options', 'advanced': 'advanced', 'load': 'load', 'hall1': 'hall',
}


def desk_surface(blender):
    """Refresh a missing or old prop-filled desk without writing into the supplied studio."""
    import layout
    image = ART.get('extension-desk')
    if image is None or image.size == layout.DESK:
        script = Path(__file__).resolve().parents[1] / 'blender' / 'office' / 'extension.py'
        with tempfile.TemporaryDirectory() as tmp:
            subprocess.run([blender, '-b', '--factory-startup', '-t', '2', '--python-exit-code', '1',
                            '-P', script, '--', tmp, 'desk'], check=True)
            with Image.open(Path(tmp) / 'extension-desk.png') as photo:
                image = photo.convert('RGBA')
    if image.size != layout.DESK_WIDE:
        raise ValueError(f'Expected a desk of size {layout.DESK_WIDE}')
    return image


def stamps():
    import catalog
    import kit
    import pieces
    import marks
    names = marks.NAMES | set('male female tower query files up down left right star coin house truck ship trophy disc bowl'.split())
    for bank, entries in catalog.L.items():
        if bank in (18, 19):
            continue
        for kind, *args in entries.values():
            if kind in ('stack', 'maprail', 'filters'):
                names.update(args[0])
            elif kind in ('tile', 'round'):
                names.add(catalog.CARD_STOCK.get(args[0], args[0]))
    for name in sorted(names - SOLIDS - PORTRAITS - TRANSFERS - set(ALIASES) - {None, 'shop'}, key=str):
        # The punch is our own vector drawing. Encode four materials, leaving a clear border.
        p = kit.Pic(96, 96)
        pieces.icon(p, name, 3, 3, 90, (0,0,150), (250,0,0), (255,255,255))
        r, g, b, a = np.asarray(p.image(threshold=.5)).transpose(2,0,1)
        key = np.where(r > b, 2, 1)
        key[g > 150] = 3
        if name in ('cross', 'exclaim', 'demote', 'down', 'stop', 'clear_map', 19, 21):
            key[key == 1] = 4
        if name in marks.NAMES or name == 'flag_roof':
            key[key == 2] = 4
        if name in ('check', 'up', 'left', 'right', 'query', 'star', 'coin', 'promote'):
            key[key == 1] = 2
        key[a == 0] = 0
        # dies() joins each sample to its right and lower neighbours. A round
        # stroke cap at the outer edge must never create an out-of-bounds quad.
        key[-1, :] = key[:, -1] = 0
        if not key.any():
            raise ValueError(f'Empty punch: {name}')
        yield str(name), key.astype(np.uint8)


def studio(blender, out, script, cache, step, extra=(), scripts=()):
    """Run one Blender script into `out`, or take its earlier output from the cache."""
    flags = ['-b', '--factory-startup', '-t', '2', '--python-exit-code', '1']

    def render(folder):
        subprocess.run([blender, *flags, '-P', script, '--', folder, *extra], check=True)

    if cache is None:
        render(out)
    else:
        cache.render(step, out, render, [script, *scripts], [*flags, script.name, *extra])


def scenes(blender, out, cache=None, sittings=None):
    """The later sittings of painted keys. Cached one sitting at a time, so an interrupted run resumes."""
    here = Path(__file__).resolve().parent
    if cache is None and sittings is None:
        studio(blender, out, here / 'scene_models.py', None, 'scenes')
        return
    import scene_plan
    for plan in scene_plan.SITTINGS:
        if sittings is None or plan.tag in sittings:
            studio(blender, out, here / 'scene_models.py', cache, 'scenes-' + plan.tag, ['--sitting', plan.tag],
                   [here / (scene_plan.MODULES[plan.tag] + '.py')])


def castings(blender, out, cache=None):
    """The punched keys and the solids, cast from the stamps drawn here."""
    script = Path(__file__).resolve().with_name('models.py')
    flags = ['-b', '-t', '2', '--python-exit-code', '1']
    masks = dict(stamps())

    def render(folder):
        with tempfile.TemporaryDirectory() as tmp:
            work = Path(tmp)
            np.savez(work / 'stamps.npz', **masks)
            subprocess.run([blender, *flags, '--python', script, '--', work], check=True)
            for name in sorted(SOLIDS | set(masks)):
                with Image.open(work / (name + '.png')) as picture:
                    picture.convert('RGBA').save(folder / (name + '.png'))

    if cache is None:
        render(out)
    else:
        # The stamps depend on the drawing code and the installed fonts: key on the pixels.
        blobs = [f'{name}{mask.shape}'.encode() + mask.tobytes() for name, mask in sorted(masks.items())]
        cache.render('castings', out, render, [script], [*flags, script.name, *sorted(SOLIDS)], blobs)


def generate(blender, portraits, out, cache=None):
    out.mkdir(parents=True, exist_ok=True)
    castings(blender, out, cache)
    here = Path(__file__).resolve().parent
    for script in ('key_models.py', 'order_models.py'):
        studio(blender, out, here / script, cache, Path(script).stem)
    scenes(blender, out, cache)
    kits = here.parent / 'blender'
    for script in ('portraits/miniatures.py', 'vehicles/showroom.py', 'office/render.py', 'office/interiors.py',
                   'office/extension.py', 'office/inserts.py', 'gunshop.py'):
        studio(blender, out, kits / script, cache, script[:-3].replace('/', '-'))
    for name, (face, *garments) in SITTINGS.items():
        convert.sitter(portraits, face, 0, garments).save(out / (name + '.png'))


def load(folder):
    """Only studio output, not game sprites. Do not mix two runs in one interpreter."""
    global OFFICE_CREDIT
    import layout
    import mixed
    mixed.load(folder)
    OFFICE_CREDIT = None
    ART.clear()
    WEAPON_ART.clear()
    if folder is None:
        return
    for path in Path(folder).glob('*.png'):
        with Image.open(path) as img:
            ART[path.stem] = img.convert('RGBA')
    import catalog
    weapons = {'weapon-' + name for name in catalog.WEAPONS}
    if weapons & ART.keys():
        if weapons - ART.keys():
            raise ValueError(f'Incomplete weapon studio: {sorted(weapons - ART.keys())}')
        WEAPON_ART.update((key, ART.pop(key)) for key in weapons)
        if not ART:
            return  # A weapon-only sitting needs neither portraits nor stamps.
    if mixed.masters and ART.keys() <= {'extension-tender', 'extension-desk'}:
        # A miniature-only studio has no enamel castings or large scenes.
        mixed.clip = ART.pop('extension-tender', None)
        return
    missing = (SOLIDS | {'clerk', 'counsel', 'hat', 'west', 'east'}) - ART.keys()
    if missing:
        raise ValueError(f'Incomplete interface studio: {sorted(missing)}')
    cars = {'showroom-' + name for name in ('sedan', 'delivery', 'coupe')}
    if cars & ART.keys():
        if cars - ART.keys():
            raise ValueError('Incomplete showroom set')
        for key in cars | (ART.keys() & {'showroom-badge', 'showroom-saloon'}):
            shot = ART[key]
            bounds = shot.getbbox()
            if bounds is None or shot.getchannel('A').getextrema() != (0, 255):
                raise ValueError(f'Expected a transparent vehicle: {key}')
            ART[key] = shot.crop(bounds)
        # The small holder badges, vehicle selector and transfer keys use
        # a square socket, not the rectangular resource picture frames.
        for key, model in [('car', 'sedan'), ('truck', 'delivery')]:
            ART[key] = ImageOps.pad(ART['showroom-' + model], (240, 240), color=(0, 0, 0, 0))
    # A studio made before the office series still uses the illustrated menus.
    scenes = {'office-' + key for key in OFFICE.values()}
    if scenes & ART.keys():
        for key in sorted(scenes):
            if key not in ART or ART[key].size != (800, 600):
                raise ValueError(f'Missing or wrong-sized office scene: {key}')
    # One room and its controls, not a mixture of the old and new sets.
    if any(key.startswith('book-') for key in ART):
        for subject in ('vault', 'city', 'deposit', 'withdraw', 'trophy', 'note', 'disc', 'exit'):
            if 'book-' + subject not in ART:
                raise ValueError(f'Missing book scene: {subject}')
    if any(key.startswith('extension-') for key in ART):
        for page in ('short', 'hall2', 'lessons', 'credits', 'network', 'desk'):
            key = 'extension-' + page
            sizes = (layout.DESK, layout.DESK_WIDE) if page == 'desk' else ((800, 600),)
            if key not in ART or ART[key].size not in sizes:
                raise ValueError(f'Missing or wrong-sized extension scene: {key}')
        # The same Blender pass makes the wad. A partial studio must
        # not quietly substitute a different clip for a missing output.
        clip = ART.get('extension-tender')
        if clip is None or clip.size != (648, 660) or clip.getchannel('A').getextrema() != (0, 255):
            raise ValueError('Missing or invalid extension-tender.png: rerun the interface studio')
    if any(key.startswith('insert-') for key in ART):
        for key in ('insert-deck', 'insert-informant', 'insert-frontage', 'insert-vacant'):
            if key not in ART:
                raise ValueError(f'Missing book insert: {key}')
    group = Image.new('RGBA', (240, 240))
    for name, x, size in [('west', -55, 192), ('east', 101, 192), ('hat', 9, 222)]:
        group.alpha_composite(ART[name].resize((size, size), Image.Resampling.LANCZOS), (x, 240-size))
    ART['trio'] = group
    credit = Path(folder) / 'office-credits.md'
    if scenes & ART.keys() and credit.is_file():
        OFFICE_CREDIT = credit.read_bytes()


def print_cutout(shot, w, h):
    """Keep fractional coverage until the last composite, including on tiny sockets."""
    # Pad *before* filtering. Premultiplication keeps clear pixels from leaving
    # a black fringe; the narrow filter softens even axis-aligned cuts by a pixel.
    layer = Image.new('RGBA', (w, h))
    layer.paste(shot, ((w-shot.width-1)//2, (h-shot.height-1)//2))
    rim = layer.convert('RGBa').filter(ImageFilter.GaussianBlur(.4)).convert('RGBA')
    # Keep fine interior detail (e.g. the radiator and tyres) in focus.
    layer = Image.composite(layer, rim, layer.getchannel('A').filter(ImageFilter.MinFilter(3)))
    small = h < 32
    shade = Image.new('RGBA', layer.size, '#49362c')
    alpha = layer.getchannel('A').filter(ImageFilter.GaussianBlur(.8 if small else 1.2))
    shade.putalpha(alpha.point(lambda a: round(a*.32)))
    result = Image.new('RGBA', layer.size)
    result.alpha_composite(shade, (1, 1 if small else 2))
    result.alpha_composite(layer)
    return result


def on_stock(layer):
    """Key the list sprites only after printing the rim and shadow on the tone of the photograph behind."""
    import clippings
    paper = Image.new('RGBA', layer.size, clippings.GROUND)
    paper.alpha_composite(layer)
    paper.putalpha(layer.getchannel('A').point(lambda a: 255 if a >= 12 else 0))
    return paper


def sale_cut(picture, state, size, name=None):
    """Fit the live picture inside its button, then key it and its highlight together."""
    import clippings
    w, h = size
    art = picture.crop(picture.getbbox()).convert('RGBa')
    # The market tests set pixels inside overlapping button rectangles. Reserve
    # a band for each long gun and lower the bundle clear of the rifle above it
    # by shrinking its frame. Leave the drag origins alone.
    top, bottom = 0, h
    if name == 'shotgun':
        bottom = round(.77*h)
    elif name == 'rifle':
        art = art.rotate(-6, Image.Resampling.BICUBIC, expand=True)
        art = art.crop(art.getchannel('a').getbbox())
        top, bottom = round(.20*h), round(.70*h)
    elif name in ('bundle', 'dynamite'):
        top, bottom = round(.16*h), round(.92*h)
    shot = ImageOps.contain(art, (w-4, bottom-top-4), Image.Resampling.LANCZOS).convert('RGBA')
    layer = Image.new('RGBA', size)
    layer.paste(shot, ((w-shot.width)//2, (top+bottom-shot.height)//2))
    alpha = layer.getchannel('A')
    # Blend the fractional edge once against the highlight. Blend the outer
    # contour into the studio tone before reducing to one-bit transparency.
    ground = Image.new('RGBA', size, clippings.GROUND)
    cover = alpha
    if state not in ('dim', 'disabled', 'dull'):
        cover = alpha.filter(ImageFilter.MaxFilter(3))
        colour = '#ee1208' if state == 'pressed' else '#fffdf4'
        ground.paste(colour, (0, 0), cover)
    ground.alpha_composite(layer)
    ground.putalpha(cover.point(lambda a: 255 if a >= 96 else 0))
    return ground


def weapon_cut(name, state):
    source = WEAPON_ART.get('weapon-' + name)
    if source is None:
        return None
    # Warm reflected light in the blacks, a gentler slope through the
    # mid-tones and room for the pale highlights on the polished steel.
    cut = source.crop(source.getbbox())
    if state in ('disabled', 'inactive'):
        muted = ImageOps.colorize(cut.convert('L'), '#604a39', '#e6c797').convert('RGBA')
        muted.putalpha(cut.getchannel('A'))
        cut = muted
    else:
        curve = [round(low + (high-low)*(i/255)**.82)
                 for low, high in ((56, 247), (50, 234), (47, 216)) for i in range(256)]
        cut = cut.point(curve + list(range(256)))
    return cut


def weapon(w, h, name, state):
    cut = weapon_cut(name, state)
    if cut is None:
        return None
    if state in ('normal', 'pressed', 'disabled'):
        return sale_cut(cut, state, (w, h), name)
    shot = ImageOps.contain(cut, (w-3, h-3), Image.Resampling.BICUBIC)
    return on_stock(print_cutout(shot, w, h))


def motor_badge(width):
    """Frame the tall radiator, lamps and tyres separately from the long list view."""
    image = ART.get('showroom-badge')
    if image is None:
        image = ART.get('showroom-sedan')
    if image is None:
        return None
    height = round(width*.62)
    tile = image.resize((width, height), Image.Resampling.BICUBIC)
    # Keep coverage for the actual badge ground, including the pressed key.
    return print_cutout(tile, width+3, height+3)


def vehicle(name, state, w, h, market=False):
    """Keep both states on the same silhouette: dragging uses the unlit mask."""
    # The list row shows the saloon from the side, the sale from its front corner.
    side = name == 'sedan' and not market and 'showroom-saloon' in ART
    image = ART.get('showroom-saloon' if side else 'showroom-' + name)
    if image is None:
        return None
    if state == 'dim':
        image = ImageEnhance.Color(image).enhance(.58)
        image = ImageEnhance.Brightness(image).enhance(.82)
    elif state == 'pressed':
        image = ImageEnhance.Brightness(image).enhance(.72)
    if market:
        return sale_cut(image, state, (w, h))
    shot = ImageOps.contain(image, (w-3, h-3), Image.Resampling.BICUBIC)
    return on_stock(print_cutout(shot, w, h))


def backdrop(w, h, name='', circular=False):
    """Warm ivory keys, watch brass, and a separate ground for each illustrated subject."""
    high, low = (242,222,182), (133,96,70)
    if circular:
        high, low = (255,246,211), (160,148,114)
    elif BAIZE and name in ('zoom', 'zoom_in', 'flag_roof'):
        # The organiser's City Plan tools sit on a mossy green baize (the street toolbar keeps its ivory).
        high, low = (176,184,104), (70,88,40)
    elif name in ('zoom', 'zoom_in', 'flag_roof', 'car', '2', '8', '20'):
        high, low = (219,206,135), (103,102,49)
    elif name in ('fire', 'grave', 'scales', 'files', '12', '19', '26', '38'):
        high, low = (171,142,103), (36,33,31)
    elif name in ('bomb', 'fist', 'split_bolt', 'skyline', 'portico', 'badge', 'dove', 'ship', 'pistol',
                  '1', '5', '6', '14', '17', '23', '27', '31', '40'):
        high, low = (168,186,200), (44,60,85)
    elif name in ('trio', 'ledger', 'chart', 'gazette', 'document', 'note', 'door'):
        high, low = (252,248,219), (123,116,99)
    elif name in ('plan', 'clear_map', 'hat', 'bare', 'uniform', 'bust'):
        high, low = (242,211,173), (141,78,55)
    elif name in ('0', '7', '9', '15', '18', '21', '36', '39', '41'):
        high, low = (223,203,152), (92,66,39)
    y, x = np.mgrid[:h, :w]
    t = np.minimum(1, np.hypot(1.09*(x/w-.36), y/h-.35))[...,None]
    return Image.fromarray(np.uint8((1-t)*high + t*low)).convert('RGBA')


def place(image, name, x, y, size, shadow=0, tilt=0):
    obj = ART[name].resize((size, size), Image.Resampling.LANCZOS)
    if tilt:
        obj = obj.rotate(tilt, Image.Resampling.BICUBIC)
    if shadow:
        shade = Image.new('RGBA', obj.size, (8,14,20))
        shade.putalpha(obj.getchannel('A').filter(ImageFilter.GaussianBlur(shadow)).point(lambda a: int(a*.73)))
        image.alpha_composite(shade, (x+shadow, y+2*shadow))
    image.alpha_composite(obj, (x, y))


def plaque(w, h, state):
    """Satin front for a menu label. Keep the centre light under the live black text."""
    blank = ART['blank']
    x, y, right, bottom = blank.getbbox()
    face = blank.crop((x+8, y+3, right-8, bottom-4)).convert('RGB')
    face = face.resize((w, h), Image.Resampling.LANCZOS).convert('RGBA')
    # Frosted silver over the cast surface. Keep the label field light even if
    # the metal picks up a dark reflection from the studio.
    face = Image.blend(face, Image.new('RGBA', face.size, (186, 180, 169)), .36)
    if state == 'disabled':
        face = ImageEnhance.Brightness(face).enhance(.68)
    if state == 'pressed':
        face = ImageEnhance.Brightness(face).enhance(.89)
        face = face.transpose(Image.Transpose.FLIP_TOP_BOTTOM)
    return face


def shoe(image):
    """Side view of a chestnut lace-up with a notched heel and pale welt."""
    boot = Image.new('RGBA', image.size)
    d = ImageDraw.Draw(boot)
    d.polygon([(21,98),(141,108),(144,122),(134,131),(86,134),(68,125),
               (60,125),(60,136),(21,136)], '#301e1c')
    d.polygon([(24,21),(75,21),(77,54),(93,78),(110,85),(132,88),(144,98),
               (147,112),(138,121),(90,126),(62,117),(20,117),(17,104),(24,77)],
              '#aa5428', '#472418', 6)
    d.polygon([(30,28),(65,28),(64,73),(47,95),(24,88)], '#ca8046')
    d.line([(26,28),(71,28)], '#fff0b9', 6)
    d.line([(25,109),(59,109),(93,119),(138,113)], '#ffd681', 6)
    d.line([(106,91),(124,95),(132,100)], '#ffe0a5', 6)
    d.line([(95,85),(85,94),(82,107)], '#632718', 5)
    for x, y in ((51,43),(52,59),(58,74)):
        d.ellipse((x-6,y-6,x+6,y+6), '#301814')
        d.line((x,y,x+23,y-4), '#fff2c6', 5)
    boot = boot.rotate(30, Image.Resampling.BICUBIC, expand=True)
    boot = boot.crop(boot.getbbox())
    boot.thumbnail((144, 144), Image.Resampling.LANCZOS)
    pos = ((160-boot.width)//2, (160-boot.height)//2)
    shadow = Image.new('RGBA', boot.size, '#50342a')
    shadow.putalpha(boot.getchannel('A').filter(ImageFilter.GaussianBlur(3)))
    image.alpha_composite(shadow, (pos[0]+3, pos[1]+5))
    image.alpha_composite(boot, pos)


PORTRAIT_SPAN = 174


def hat_ground(n):
    """Bare cloth only, excluding the sitter and bevel of a normal hat key."""
    alpha = ART['hat'].getchannel('A').resize((PORTRAIT_SPAN,)*2, Image.Resampling.LANCZOS)
    matte = Image.new('L', (160, 160))
    matte.paste(alpha, ((160-PORTRAIT_SPAN)//2, 3))
    empty = matte.resize((n, n), Image.Resampling.LANCZOS).point(lambda a: 255 if a < 8 else 0)
    ImageDraw.Draw(empty).rectangle((0, 0, n-1, n-1), outline=0, width=2)
    return empty


def weapon_transfer(give, compact):
    """The same diagonal gun on both keys. Only the arrow reverses."""
    gun = weapon_cut('tommy', 'lit')
    if gun is None:
        # Studio-free builds use the same side drawing as the list.
        import kit
        import pieces
        p = kit.Pic(400, 160, ss=1)
        pieces.side_view(p, 'tommy', 0, 0, 400, 160)
        gun = ImageOps.mirror(p.image())
    # Turn the full-size sitting before fitting it to the key. The barrel
    # points up and left, with the stock just inside the lower right bevel.
    gun = gun.rotate(-43, Image.Resampling.BICUBIC, expand=True)
    shot = ImageOps.contain(gun.crop(gun.getbbox()), (140, 140), Image.Resampling.LANCZOS)
    mark = Image.new('RGBA', (160, 160))
    mark.alpha_composite(print_cutout(shot, 160, 160), (-4, 3))
    # A slightly wider, higher arrow keeps the compact shaft two pixels tall.
    length, top, inset = (92, 31, 0) if compact else (84, 34, 3)
    right = 150 if give else 155
    mark.alpha_composite(transfer_arrow(give, length, inset), (right-length, top))
    return mark


def transfer_arrow(give, length, inset):
    """Red enamel pointing to the receiving page, shared by both lists."""
    arrow = Image.new('RGBA', (length, 40))
    d = ImageDraw.Draw(arrow)
    d.polygon([(0, 20), (35, inset), (35, 10), (length-1, 10), (length-1, 30),
               (35, 30), (35, 39-inset)], '#ad2917', '#722319', width=4)
    d.polygon([(7, 20), (31, 5+inset), (31, 15), (41, 15), (41, 25),
               (31, 25), (31, 35-inset)], '#ed2114')
    return arrow if give else ImageOps.mirror(arrow)


def button(name, w, h, state='n', circular=False):
    """Cut the same lit sitting into a socket, pressed rim or greyed-out cover."""
    name = str(ALIASES.get(name, name))
    transfer = name in TRANSFERS
    if name not in ART and name != 'boot' and not transfer:
        return None
    image = backdrop(160, 160, name, circular)
    image = Image.blend(image, Image.new('RGBA', image.size, (250, 244, 227)), .22)
    side = PORTRAIT_SPAN if name in ('hat', 'bare', 'uniform', 'trio') else 154
    pos = (160-side)//2 + (4 if state == 'p' else 0)
    if name == 'boot':
        shoe(image)
    elif transfer:
        # Pressing changes the rim, not the position of the drawing.
        image.alpha_composite(weapon_transfer(name == 'give_weapon', w < 30))
    else:
        place(image, name, pos, max(3, pos), side, 3)
    if state == 'b':
        image = Image.blend(ImageOps.grayscale(image).convert('RGBA'), Image.new('RGBA', image.size, (201,199,183)), .52)
    if name in ('car', 'truck'):
        # These reliefs already have soft edges and a shadow on their own keys.
        image = image.resize((w, h), Image.Resampling.BICUBIC)
    else:
        image = image.resize((w,h), Image.Resampling.LANCZOS).filter(ImageFilter.UnsharpMask(.8, 92, 3))
    draw = ImageDraw.Draw(image)
    highlight, shadow = ((108,15,17), (236,55,33)) if state == 'p' else ((251,242,209), (68,54,42))
    if circular:
        mask = Image.new('L', image.size)
        ImageDraw.Draw(mask).ellipse((0,0,w-1,h-1), fill=255)
        image.putalpha(mask)
        for j in range(2):
            box = (j,j,w-1-j,h-1-j)
            draw.arc(box, 135, 315, highlight if j else shadow)
            draw.arc(box, -45, 135, shadow if j else (181,153,94))
    else:
        draw.rectangle((0,0,w-1,h-1), outline=shadow)
        draw.line([(1,h-2),(1,1),(w-2,1)], highlight)
        draw.line([(1,h-2),(w-2,h-2),(w-2,1)], shadow)
    return image


def accounts(image):
    """An open, double-entry ledger and a gilt dollar punch on the desk."""
    d = ImageDraw.Draw(image)
    d.rectangle((142, 89, 420, 242), '#693425')
    for side in (-1, 1):
        def leaf(points):
            return [(281+side*x, y) for x, y in points]
        d.polygon(leaf([(0,109), (121,87), (133,220), (0,240)]), '#411716')
        d.polygon(leaf([(0,106), (110,80), (125,209), (0,231)]), '#c4934b')
        d.polygon(leaf([(0,108), (36,88), (111,74), (122,202), (36,217), (0,227)]), '#fff4cf')
        for y in range(134, 215, 16):
            d.line(leaf([(6,y), (111,y-21)]), '#8399ab', 3)
        for x in (51, 86):
            d.line(leaf([(x,114-x//5), (x+6,213-x//5)]), '#ad463b', 3)
        d.line(leaf([(6,122), (108,101)]), '#823320', 5)
    d.line((281,109,281,228), '#68311b', 7)
    d.line((286,111,286,223), '#e4ad68', 4)
    # One continuous S with a separate vertical, outlined before the gold goes on.
    path = [(277,38), (262,23), (227,23), (211,39), (211,55), (226,67),
            (264,75), (278,86), (278,101), (262,115), (226,115), (208,100)]
    for ink, width in [('#52230c', 24), ('#ffce45', 14)]:
        d.line([(x+23, y+15) for x,y in path], ink, width, joint='curve')
        d.line((267, 20, 267, 149), ink, width-4)
    d.line((248,37,283,37), '#fff3bf', 5)


def illustration(name, w, h, pressed, ground=None):
    """Little desk scenes for the eight wide tabs, not enlarged square buttons."""
    image = backdrop(418, 240, name) if ground is None else ground
    d = ImageDraw.Draw(image)
    if name == 'trio':
        for x in range(0, 418, 46):
            d.rectangle((x, 25+x%41, x+33, 236), '#a16143')
            for y in range(80, 142, 26):
                d.rectangle((x+10, y, x+19, y+14), '#d4be85')
        for subject, x, side, tilt in [('west',-13,210,-5), ('east',224,210,6), ('hat',75,262,0)]:
            place(image, subject, x, 14 if tilt else 1, side, 4, tilt)
    elif name == 'ledger':
        place(image, 'clerk', -29, 12, 239, 4, 4)
        accounts(image)
    elif name == 'scales':
        d.rectangle((190,25,420,220), '#353434')
        d.rectangle((216,36,404,211), '#775133')
        for x in (209,384):
            for j in range(5):
                d.rectangle((x+j*3,32,x+j*3+2,230), (93+j*27,76+j*22,59+j*18))
        for y in (28,193,206):
            d.rectangle((185,y,420,y+7), '#a8844c')
        place(image, 'counsel', -8, 10, 245, 5, 4)
        place(image, name, 184, 13, 215, 4)
        d.polygon([(82,235),(188,193),(279,228),(356,197),(395,246)], '#60391f')
        d.polygon([(108,235),(193,202),(277,231),(361,203),(388,230),(278,248)], '#f6e8c1')
        d.line((276,230,276,243), '#795f3d', 4)
    elif name == 'dove':
        if ground is None:
            place(image, 'west', -64, 26, 225, 4, -7)
            place(image, 'east', 260, 26, 225, 4, 7)
        # A white dove in profile between two negotiators, with a swept tail.
        d.polygon([(149,130),(113,48),(167,64),(217,124),(249,103),(248,144),
                   (198,174),(178,196),(116,190),(166,151)], '#694735')
        d.polygon([(166,147),(122,50),(182,83),(214,118),(247,103),(253,133),
                   (206,161),(161,164),(130,185),(118,165)], '#fff1c6')
        d.polygon([(189,135),(151,35),(215,78),(223,114)], '#fffceb')
        d.ellipse((230,83,277,130), '#fffceb')
        d.ellipse((257,96,266,105), '#211e21')
        d.polygon([(275,97),(303,109),(273,114)], '#f8b040')
        # Low, two-facet blade with a brass crossguard and wrapped grip.
        d.polygon([(164,176),(270,160),(342,167),(274,197),(166,218)], '#281d25')
        d.polygon([(173,183),(262,167),(323,169),(175,198)], '#fffbe3')
        d.polygon([(175,198),(323,169),(271,190),(176,209)], '#91aab9')
        d.line((97,208,171,195), '#211823', 30)
        d.line((97,208,171,195), '#bb3020', 17)
        for x, y in ((113,206),(130,203),(147,200)):
            d.line((x-4,y-9,x+4,y+9), '#4d241e', 6)
        for colour, width in (('#382118', 26), ('#ffc354', 15)):
            d.line((158,163,171,225), colour, width)
        d.ellipse((78,193,106,223), '#ffc354', '#382118', 5)
    elif name == 'chart':
        for y in range(35, 239, 31):
            d.line((0,y,420,y), '#697672', 4)
        for i in range(7):
            x, y = 24+i*54, (187,138,162,99,120,75,25)[i]
            d.rectangle((x,y,x+41,240), '#621e20')
            d.rectangle((x,y,x+29,240), '#b1272b')
            d.rectangle((x,y,x+7,240), '#e9664e')
            d.rectangle((x,y,x+40,y+6), '#ddbf73')
        d.line([(30,155),(133,64),(217,97),(354,26)], '#483533', 12, joint='curve')
        d.polygon([(310,22),(376,14),(354,70)], '#493325')
    elif name == 'files':
        # Open strongbox, hinged at the left. The register sheet is sliding
        # over the lower lip; its seal stays clear of the combination wheel.
        for inset, colour in enumerate(('#282936', '#d0c69e', '#696e73', '#202433', '#11121b')):
            k = 9*inset
            d.rounded_rectangle((148+k, 15+k, 398-k, 225-k), 16, colour)
        for row in (64, 86, 108):
            d.rectangle((205, row, 345, row+15), '#ab8046')
            d.rectangle((209, row, 337, row+6), '#f7d291')
        d.polygon([(14, 6), (173, 36), (173, 205), (14, 239)], '#262736')
        d.polygon([(24, 17), (162, 44), (162, 195), (24, 225)], '#afb4b1')
        d.polygon([(34, 32), (148, 52), (148, 187), (34, 209)], '#495260')
        for y in (54, 149):
            d.rounded_rectangle((154, y, 186, y+36), 6, '#cc9a54', '#30231e', 4)
        for r, colour in [(53, '#20212b'), (46, '#efc171'), (35, '#543c20'), (24, '#fff2be')]:
            d.ellipse((87-r, 120-r, 87+r, 120+r), colour)
        d.line((88, 116, 105, 80), '#231413', 10)
        d.polygon([(207, 68), (311, 48), (347, 72), (377, 216), (239, 246)], '#fff1ce')
        d.polygon([(311, 48), (347, 72), (317, 80)], '#b28655')
        for j in range(4):
            d.line((233+4*j, 103+21*j, 315+4*j, 86+21*j), '#6d5245', 7)
        d.ellipse((295, 158, 345, 208), '#b12c23', '#74201d', 4)
    elif name == 'gazette':
        # Offset sheets with a single heavy masthead and a small halftone.
        for x, tilt in [(30, 13), (159, -8)]:
            page = Image.new('RGBA', (218, 244), '#fff5cf')
            ink = ImageDraw.Draw(page)
            ink.rectangle((0,0,217,243), outline='#694735', width=6)
            ink.rectangle((14,22,203,54), '#503327')
            ink.line((14,66,203,66), '#a6472b', 6)
            for y in range(82,231,18):
                for col in (16,118):
                    ink.rectangle((col,y,col+81,y+6), '#786652')
            place(page, 'hat', 7, 68, 102)
            image.alpha_composite(page.rotate(tilt, Image.Resampling.BICUBIC, expand=True), (x,16))
    elif name == 'plan':
        # A street atlas on three folded panels. Keep the river continuous
        # across the creases; two narrow bridges carry the cross streets.
        d.rectangle((0,0,418,240), '#fff3d0')
        for i in range(9):
            for j in range(5):
                x, y = 8+46*i, 9+46*j
                park = (i, j) in ((1, 1), (6, 3), (7, 3))
                d.rectangle((x,y,x+34,y+34), '#839e6f' if park else '#bf8561', '#754e39', 4)
        river = [(262,0),(238,65),(173,115),(159,173),(82,240)]
        for width, colour in ((50,'#fff6d4'),(32,'#44748a')):
            d.line(river, colour, width, joint='curve')
        for x,y in ((234,49),(161,141)):
            d.rectangle((x-30,y-6,x+30,y+6), '#ecd198', '#593c2b', 3)
        for x in (140,278):
            d.line((x,0,x,240), '#8e6a4e', 5)
            d.line((x+6,0,x+6,240), '#fff9df', 5)
        d.polygon([(344,232),(410,166),(410,232)], '#5d4236')
        d.polygon([(344,232),(410,166),(350,173)], '#ffecc3', '#956b48', 5)
    # A warm bounce from the paper. Preserve the dark outlines; very hard
    # sharpening breaks the little faces and makes white haloes on the type.
    image = Image.blend(image, Image.new('RGBA', image.size, (255,215,147)), .075)
    image = ImageEnhance.Color(image).enhance(1.1)
    tile = image.resize((w,h), Image.Resampling.LANCZOS).filter(ImageFilter.UnsharpMask(.7, 76, 4))
    rim = ImageDraw.Draw(tile)
    rim.rectangle((0,0,w-1,h-1), outline='#39352c')
    rim.rectangle((1,1,w-2,h-2), outline='#ce4632' if pressed else '#ac9c73')
    rim.line([(2,h-3),(2,2),(w-3,2)], '#593f32' if pressed else '#fff5d7')
    return tile


def stamp(pic, name, x, y, size):
    """Print an unframed relief inside a larger card or control."""
    name = str(ALIASES.get(name, name))
    if name not in ART:
        return False
    side = max(1, round(size*pic.ss))
    tile = ART[name].resize((side,side), Image.Resampling.LANCZOS)
    left, top = round(x*pic.ss), round(y*pic.ss)
    x0, y0 = max(0, left), max(0, top)
    x1, y1 = min(pic.w*pic.ss, left+side), min(pic.h*pic.ss, top+side)
    if x1 <= x0 or y1 <= y0:
        return True
    data = np.asarray(tile.crop((x0-left, y0-top, x1-left, y1-top)), dtype=np.float32)/255
    alpha = data[...,3]
    rgb, coverage = pic.rgb[y0:y1,x0:x1], pic.a[y0:y1,x0:x1]
    rgb += (data[...,:3]-rgb)*alpha[...,None]
    coverage += (1-coverage)*alpha
    return True


if __name__ == '__main__':
    args, cache = sys.argv[1:], None
    if len(args) == 5 and args[3] == '--cache':
        sys.path.append(str(Path(__file__).resolve().parents[1]))
        import render_cache
        args, cache = args[:3], render_cache.Cache(args[4], args[0])
    if len(args) != 3:
        raise SystemExit(__doc__)
    generate(args[0], Path(args[1]), Path(args[2]), cache)
