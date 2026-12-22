# SPDX-License-Identifier: GPL-3.0-or-later
"""Fit the Grease Pencil masters into the existing painted sockets.

The mixed pictures replace the loose PNGs, not the layout or the colour budget.
Keep the old palette samples for just the changed frames beside the previews.
"""
from pathlib import Path
import subprocess
import tempfile

from PIL import Image, ImageChops, ImageDraw, ImageOps

GROUPS = {'tabs': (8, (680, 392)), 'controls': (34, (320, 320)),
          'marks': (3, (320, 320)), 'attributes': (11, (320, 320)), 'profiles': (12, (272, 448)),
          'actions': (8, (320, 320)), 'avenue': (9, (320, 320)),
          'reports': (8, (320, 320)), 'tender': (7, (320, 320))}
masters = {}
references = {}
clip = None
_used = False


def load(folder):
    global clip
    clip = None
    masters.clear()
    references.clear()
    if folder is None:
        return
    root = Path(folder) / 'mixed'
    for group, (count, size) in GROUPS.items():
        names = [f'{group}-{i}' for i in range(count)]
        if not any(root.glob(group+'-*.png')):
            continue
        for name in names:
            path = root / (name+'.png')
            if not path.is_file():
                raise ValueError(f'Incomplete mixed set: missing {path}')
            with Image.open(path) as im:
                if im.mode != 'RGBA' or im.size != size or im.getchannel('A').getextrema()[0] == 0:
                    raise ValueError(f'Expected a full Grease Pencil drawing at {size}: {path}')
                paper = Image.new('RGB', size, '#c6bba8')
                paper.paste(im, mask=im.getchannel('A'))
                masters[name] = paper


def prepare(blender, banknotes):
    """Every new UI kit uses the mixed edition, even without a full studio.

    Bake missing inputs in private scratch space, never into a supplied studio.
    Old painted cells remain the alpha stencils and palette samples, not a
    second choice of artwork. A partial sitting is an error.
    """
    global clip
    expected = {f'{group}-{i}' for group, (count, _) in GROUPS.items() for i in range(count)}
    scripts = Path(__file__).resolve().parents[1] / 'blender'

    def shoot(tmp, script, *args):
        try:
            subprocess.run([blender, '-b', '--factory-startup', '-t', '2', '--python-exit-code', '1',
                            '-P', scripts / script, '--', tmp, *args], check=True)
        except FileNotFoundError as e:
            raise FileNotFoundError('UI art needs Blender 5.2: pass --blender or a complete --studio') from e

    if masters and expected != masters.keys():
        raise ValueError('Incomplete mixed studio: regenerate miniatures.py without a group filter')
    if not masters or banknotes is None:
        with tempfile.TemporaryDirectory() as tmp:
            if not masters:
                shoot(tmp, 'portraits/miniatures.py')
                load(tmp)
                if expected != masters.keys():
                    raise ValueError('Missing mixed masters after rendering')
            if banknotes is None:
                shoot(tmp, 'office/extension.py', 'tender')
                with Image.open(Path(tmp) / 'extension-tender.png') as photo:
                    banknotes = photo.convert('RGBA')
    if banknotes.size != (648, 660) or banknotes.getchannel('A').getextrema() != (0, 255):
        raise ValueError('Expected a transparent banknote clip')
    clip = banknotes


def insert(group, number, base, trim=0):
    global _used
    art = masters.get(f'{group}-{number}')
    if art is None:
        return base
    _used = True
    if trim:
        art = art.crop((trim, trim, art.width-trim, art.height-trim))
    tile = art.resize(base.size, Image.Resampling.LANCZOS)
    tile.putalpha(base.getchannel('A'))
    return tile


def profile(number, base):
    image = insert('profiles', number % 12, base)
    if image is not base and number >= 12:
        faded = ImageOps.colorize(image.convert('L'), '#675e50', '#d5c8b0')
        faded.putalpha(base.getchannel('A'))
        return faded
    return image


def control(name, base, state, circular=False):
    if not masters or 'controls-0' not in masters:
        return base
    number = {'boot': 22, 'pistol': 23, 'check': 24, 'cross': 25, 'left': 26, 'right': 27,
              'coin': 28, 'document': 29, 'priority': 30, 'privacy': 31, 'wait': 32, 'weekly': 33}.get(name)
    if number is None:
        return base
    image = insert('controls', number, base)
    if state == 'b':
        faded = ImageOps.colorize(image.convert('L'), '#766c58', '#ded7c4')
        faded.putalpha(base.getchannel('A'))
        return faded
    if state == 'p':
        ink = ImageDraw.Draw(image)
        border = ink.ellipse if circular else ink.rectangle
        border((1, 1, image.width-2, image.height-2), outline='#cf301e', width=2)
        image.putalpha(base.getchannel('A'))
    return image


def draw(name, recipe, *args):
    """A recipe can stamp multiple inserts on a rail. Check the assembled mask."""
    global _used, masters
    _used = False
    picture = recipe(*args)
    if _used:
        saved, masters = masters, {}
        try:
            old = recipe(*args)
        finally:
            masters = saved
        if picture.size != old.size or ImageChops.difference(picture.getchannel('A'), old.getchannel('A')).getbbox():
            raise ValueError(f'Mixed art changed the frame or mask: {name}')
        references[name] = old
    return picture


def amount(coverage, offer):
    """The banks have one transparent key, not a fractional alpha channel.
    Print partial strokes as intermediate shades of the brass or paper.
    """
    ink = Image.new('RGBA', coverage.size, '#fff0cc' if offer else '#98241c')
    ink = insert('tender', 5 if offer else 6, ink)
    ground = Image.new('RGBA', coverage.size, '#815833' if offer else '#eee2ca')
    image = Image.composite(ink, ground, coverage)
    image.putalpha(coverage.point(lambda a: 255 if a >= 36 else 0))
    return image


def chart(number, base, pressed):
    inset = 4 if pressed else 2
    area = (inset, inset, base.width-inset, base.height-inset)
    if 'reports-0' in masters:
        base.paste(insert('reports', number, base.crop(area)), area)
    return base


def action(number, base, dim=False, disabled=False):
    image = insert('actions', number, base)
    if image is base or not (dim or disabled):
        return image
    if disabled:
        image = ImageOps.colorize(image.convert('L'), '#62574a', '#dcd1ba')
    else:
        image = image.convert('RGB').point(lambda v: int(v*.69))
    image.putalpha(base.getchannel('A'))
    return image


def street_set(recipe):
    """City banks are drawn together, including embedded and overlaid marks."""
    global masters, _used
    _used = False
    pictures = recipe()
    if _used:
        saved, masters = masters, {}
        try:
            originals = recipe()
        finally:
            masters = saved
        for name, picture in pictures.items():
            old = originals[name]
            if picture.tobytes() != old.tobytes():
                if picture.size != old.size or picture.getchannel('A').tobytes() != old.getchannel('A').tobytes():
                    raise ValueError(f'Mixed city mask: {name}')
                references[name] = old
    return pictures


def save(out):
    manifest = out / 'mixed.txt'
    if not references:
        manifest.unlink(missing_ok=True)
        return
    for name, image in references.items():
        path = out / 'stock' / name
        path.parent.mkdir(parents=True, exist_ok=True)
        image.save(path)
    manifest.write_text(''.join(name+'\n' for name in sorted(references)), encoding='ascii')
