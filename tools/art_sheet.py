#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Private contact sheet: every picture of an art pack beside the original it replaces.

    python tools/art_sheet.py <pack> <private-output-root> [--install <game dir>] [--commit <name>]

Writes <root>/<commit>/index.html with numbered PNG pages per group, and <root>/00-start-here.png (one page of
representative pairs). The commit name defaults to the folder that holds the pack. The install (`--install`, else
OPENGOC_GAME_DIR) must be a private copy; it is only read. The sheets show the original game's art, so the output
is refused inside a git work tree. Nothing from the install is stored in this file: banks, names and frame numbers
are read at run time.

Each item is `original 1x, 2x | new 1x, 2x`, nearest neighbour, on a checkerboard wherever the picture is see-through.
The pack side is read as the game reads it (palettes of art_catalog.Pack; people and vehicle pictures picked by the
rules of crates/game/src/street_draw.rs; docs/formats for the original banks).
"""
import argparse
import html
import os
import re
import struct
import sys
from collections import Counter
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT / 'tools') not in sys.path:
    sys.path.insert(0, str(ROOT / 'tools'))

import art_catalog as catalog  # noqa: E402  palettes and tile / damage / cut-out readers
import make_art_pack as generator  # noqa: E402  stand-in pictures
import make_placeholder_pack as placeholder  # noqa: E402
from blender.buildings import damage_layout  # noqa: E402
from blender.people import clothes, layout as people_layout  # noqa: E402
from ui_art import layout as ui  # noqa: E402
from ui_art.convert import read_bank  # noqa: E402
from xtx import decrypt  # noqa: E402

PAGE_W, PAGE_H = 2400, 4000
MARGIN, GAP, LABEL_H, HEAD_H = 14, 8, 15, 30
PAGE_BG, CELL_BG, CHECK_A, CHECK_B = (88, 88, 92), (102, 102, 106), (138, 138, 142), (168, 168, 172)
INK, DIM, WARN, RULE = (245, 245, 245), (200, 200, 204), (255, 196, 90), (235, 235, 120)

FONT = ImageFont.load_default(size=12)
FONT_BIG = ImageFont.load_default(size=20)

GROUPS = [
    ('menus', 'Menus and front end pages'),
    ('backgrounds', 'Desk and book backgrounds'),
    ('tabs', 'Organiser tabs'),
    ('icons', 'Icons and keys'),
    ('cursors', 'Cursors'),
    ('portraits', 'Portraits'),
    ('people', 'People'),
    ('motors', 'Vehicles and street objects'),
    ('street', 'Street buildings and shopfronts'),
    ('overhead', 'Overhead: City Plan and rooftop'),
    ('damage', 'Damage'),
    ('stills', 'Loading and prison stills'),
    ('fonts', 'Fonts'),
    ('other', 'Anything else'),
]

# Pack files that hold no picture.
DATA_SUFFIXES = {'.pal', '.tsv', '.txt', '.json', '.toml', '.md', '.sha256', '.raw', '.wav', '.mp3', ''}
ART_SUFFIXES = {'.spr', '.bmp', '.tyl', '.rgba', '.smk', '.png'}


# ---------------------------------------------------------------- binary readers of the original banks

class Cursor:
    def __init__(self, data):
        self.d, self.p = data, 0

    def take(self, n):
        out = self.d[self.p:self.p + n]
        if n < 0 or len(out) != n:
            raise ValueError(f'truncated at byte {self.p}')
        self.p += n
        return out

    def one(self, fmt):
        return struct.unpack('<' + fmt, self.take(struct.calcsize('<' + fmt)))[0]

    def u8(self):
        return self.one('B')

    def u16(self):
        return self.one('H')

    def u32(self):
        return self.one('I')

    def many(self, fmt, n):
        return list(struct.unpack(f'<{n}{fmt}', self.take(n * struct.calcsize(fmt))))

    def u32_list(self):
        return self.many('I', self.u32())

    def string(self):
        return self.take(self.u32()).split(b'\0')[0].decode('latin-1')

    def sprites(self, count):
        out = []
        for _ in range(count):
            w, h, x, y, fw, fh, _stale = struct.unpack('<6hI', self.take(16))
            out.append(((w, h, x, y, fw, fh), self.take(w * h)))
        return out

    def done(self):
        if self.p != len(self.d):
            raise ValueError(f'{len(self.d) - self.p} bytes left over')


def parse_people(data):
    """docs/formats/people.md."""
    c = Cursor(data)
    looks = [c.take(25) for _ in range(c.u16())]
    groups = []
    for _ in range(c.u16()):
        first = c.many('H', c.u32())
        groups.append((first, c.many('H', c.u32())))
    anims = []
    for _ in range(c.u8()):
        dirs = []
        for _ in range(c.u8()):
            frames = []
            for _ in range(c.u8()):
                n = c.u8()
                numbers = c.many('H', n)
                layers = c.take(n)
                c.u8()
                frames.append(list(zip(numbers, layers)))
            dirs.append(frames)
        anims.append(dirs)
    sprites = c.sprites(c.u32())
    bases = [c.many('I', c.u8()) for _ in range(25)]
    c.done()
    return {'looks': looks, 'groups': groups, 'anims': anims, 'sprites': sprites, 'bases': bases}


def person_layers(people, look, anim, direction, frame):
    """The sprite numbers of one original frame, back to front."""
    out = []
    for number, layer in people['anims'][anim][direction][frame]:
        variant = people['looks'][look][layer]
        if variant == 255 or variant >= len(people['bases'][layer]):
            continue
        i = people['bases'][layer][variant] + number
        if i < len(people['sprites']):
            out.append(i)
    return out


def parse_vehicles(data):
    """docs/formats/vehicles.md: (types, sprites); a type is (anims[dir][frame] = sprite list, door parts)."""
    c = Cursor(data)
    n_sprites = c.u32()

    def sprite_list():
        return c.many('H', c.u8())

    types = []
    for _ in range(c.u8()):
        anims = []
        for _ in range(c.u8()):
            dirs = []
            for _ in range(c.u8()):
                frames = []
                for _ in range(c.u8()):
                    frames.append(sprite_list())
                    c.u8()
                dirs.append(frames)
            anims.append(dirs)
        parts = []
        for _ in range(c.u8()):
            c.u8()
            dirs = []
            for _ in range(c.u8()):
                c.take(2)
                dirs.append([sprite_list() for _ in range(c.u8())])
            parts.append(dirs)
        types.append((anims, parts))
    sprites = c.sprites(n_sprites)
    c.done()
    return types, sprites


def parse_heads(data):
    """crates/formats/src/heads.rs: the portrait composition tables."""
    c = Cursor(data)
    files = [c.string() for _ in range(c.u32())]

    def layer():
        lengths = c.u32_list()
        sprites = [c.many('I', n) for n in lengths]
        return sprites, [c.many('I', n) for n in lengths]

    clothes = [(layer(), layer()) for _ in range(c.u32())]
    outfits = [[c.u32_list() for _ in range(c.u32())] for _ in range(c.u32())]
    parts = [(c.u32_list(), c.u32_list()) for _ in range(c.u32())]
    faces = []
    for _ in range(c.u32()):
        name = c.string()
        group = c.u32()
        n = c.u32()
        faces.append({'file': name, 'group': group, 'sprites': c.many('I', n), 'kinds': c.many('I', n),
                      'style': c.u16()})
    c.done()
    return {'files': files, 'clothes': clothes, 'outfits': outfits, 'parts': parts, 'faces': faces}


def act_picture(action, body, frame, frames):
    """(block, picture) of the five extra pose blocks for an action, as street_draw.rs act_picture draws it."""
    def staged(*stages):
        return stages[min(len(stages) - 1, frame * len(stages) // max(1, frames))]
    if body == 12 and action in (1, 3, 50):
        return 'burn', frame * 4 // max(1, frames) % 4
    if body == 12 and action == 23:
        return 'burnfall', 0 if frame < 2 else 1 if frame < 5 else 2 if frame < 8 else 3
    if action == 6:
        return staged(('sit', 2), ('sit', 0), ('sit', 0), ('sit', 1), ('sit', 3)) if body in (1, 2, 3) else None
    return {17: lambda: staged(('kneel', 0), ('kneel', 1), ('kneel', 2)),
            20: lambda: staged(('kneel', 0), ('kneel', 1), ('kneel', 2)),
            18: lambda: staged(('lie', 0), ('lie', 1), ('lie', 2)),
            19: lambda: staged(('lie', 3), ('lie', 1), ('lie', 0), ('kneel', 1), ('kneel', 0)),
            21: lambda: staged(('kneel', 2), ('kneel', 3)),
            22: lambda: ('lie', 2 + frame % 2),
            33: lambda: staged(('sit', 2), ('sit', 0)),
            34: lambda: ('sit', 0),
            35: lambda: staged(('sit', 0), ('sit', 1), ('sit', 2), ('sit', 3)),
            45: lambda: ('kneel', 2),
            48: lambda: staged(('lie', 2), ('lie', 1), ('lie', 0), ('kneel', 2))}.get(action, lambda: None)()


def gesture_picture(action, body, shooting, frame, frames):
    """The extended independent strips, as selected by street_draw::gesture_picture."""
    f = min(11, frame * 12 // max(1, frames))
    draw = 'unpack' if body in (1, 2, 3) else 'draw'
    if body == 12 and action in (1, 3, 23, 50):
        name = 'collapse' if action == 23 else 'blazing'
    elif action in (27, 32):
        return 'fall', 3
    elif action == 19:
        name, f = ('prone', 11 - f * 11 // 6) if f < 7 else ('lower', (11 - f) * 2)
    else:
        name = {4: 'smoke', 5: 'scan', 6: draw, 7: 'fire' if shooting else 'reach',
                8: 'fire' if shooting else 'guard', 9: 'swing', 10: draw, 11: 'throw',
                12: 'kick', 14: 'finish', 15: 'jab', 16: 'hook', 17: 'lower', 18: 'prone',
                20: 'lower', 33: 'squat', 34: 'squat', 35: 'squat', 36: 'point', 37: 'point',
                38: 'point', 39: 'right', 40: 'left', 41: 'right', 42: 'left', 43: 'right',
                44: 'left', 48: 'prone', 49: 'drag', 50: 'pursuit'}.get(action)
        if not name:
            return act_picture(action, body, frame, frames)
        if action in (10, 35, 38, 41, 42, 48):
            f = 11 - f
        elif action in (34, 37, 43, 44):
            f = 11
        elif shooting and action == 8:
            f = 0
    return name + str(f // 4), f % 4


def parse_actions(data):
    """The encrypted actions table: (action names, [(body set name, animation per action)])."""
    lines = decrypt(data).decode('latin-1').splitlines()
    names, rows = [], []
    for line in lines:
        cells = [c.strip() for c in line.split('\t')]
        if not names and cells and cells[0] == '#':
            names = [c for c in cells[1:]]
            continue
        numbers = []
        for cell in cells:
            if re.fullmatch(r'-?\d+', cell):
                numbers.append(int(cell))
            elif cell:
                break
        if len(numbers) >= 2:
            tail = [c for c in cells if c and c != '#' and not re.fullmatch(r'-?\d+', c)]
            rows.append((tail[0] if tail else f'set {len(rows)}', numbers))
    return names, rows


# ---------------------------------------------------------------- pictures

def picture(width, height, pixels, palette, key=True):
    """An RGBA picture of 8-bit pixels; index 0 is see-through."""
    if width <= 0 or height <= 0 or len(pixels) < width * height:
        return None
    index = np.frombuffer(pixels, np.uint8, width * height).reshape(height, width)
    out = np.empty((height, width, 4), np.uint8)
    out[..., :3] = palette[index]
    out[..., 3] = np.where(index == 0, 0, 255) if key else 255
    return Image.fromarray(out, 'RGBA')


def visible(image):
    """A picture with something in it."""
    return image is not None and image.getchannel('A').getbbox() is not None


def record_picture(records, i, palette):
    if records is None or i >= len(records):
        return None
    (w, h, *_), pixels = records[i]
    return picture(w, h, pixels, palette)


def layered(records, numbers, palette):
    """[(x, y, picture)] of the sprites `numbers`, placed as the street draws them: from the bottom centre of each
    sprite's own frame (street_draw.rs put), so banks with different frame sizes still line up."""
    out = []
    for i in numbers:
        image = record_picture(records, i, palette)
        if image is not None:
            w, _, x, y, frame_w, frame_h = records[i][0]
            out.append((x - ((frame_w or w) >> 1), y - frame_h, image))
    return out


def shared_canvas(*stacks):
    """Compose several layer stacks on one common cropped canvas, so size and position stay comparable."""
    boxes = []
    for stack in stacks:
        for x, y, image in stack or []:
            box = image.getchannel('A').getbbox()
            if box:
                boxes.append((x + box[0], y + box[1], x + box[2], y + box[3]))
    if not boxes:
        return [None] * len(stacks)
    left, top = min(b[0] for b in boxes), min(b[1] for b in boxes)
    size = (max(b[2] for b in boxes) - left, max(b[3] for b in boxes) - top)
    out = []
    for stack in stacks:
        if not stack:
            out.append(None)
            continue
        canvas = Image.new('RGBA', size)
        for x, y, image in stack:
            layer = Image.new('RGBA', size)
            layer.paste(image, (x - left, y - top))
            canvas.alpha_composite(layer)
        out.append(canvas)
    return out


def is_stand_in(records, i):
    """The generated numbered square (tools/make_placeholder_pack.py)."""
    spec, pixels = records[i]
    return spec[:2] == (32, 32) and pixels == placeholder.tile(i)


def span(numbers):
    return catalog.span(numbers) if numbers else ''


# ---------------------------------------------------------------- the sheet model

class Item:
    def __init__(self, label, old, new, tag='', lone=False):
        self.label, self.old, self.new, self.tag = label, old, new, tag
        self.lone = lone  # only the new picture is meant to be shown (no original can exist)


class Section:
    def __init__(self, group, title, note=''):
        self.group, self.title, self.note, self.items = group, title, note, []

    def add(self, label, old, new, tag='', lone=False):
        if visible(old) or visible(new):
            self.items.append(Item(label, old, new, tag, lone))
            return True
        return False


class Sheet:
    """Reads both sides and collects the sections, the gaps and what each pack file contributed."""

    def __init__(self, pack, install):
        self.root, self.install = Path(pack), Path(install)
        self.pack = catalog.Pack(self.root)
        self.sections = []
        self.gaps = []        # (what, why): art the pack does not replace
        self.extras = []      # (what, why): pack art with no original counterpart
        self.notes = []       # things the reader should know about how pairs were made
        self.shown = Counter()  # pack file -> items
        self.claimed = set()  # pack files, lower case
        self.used = set()     # install files, lower case
        self.cache = {}

    # -------- plumbing

    def section(self, group, title, note=''):
        s = Section(group, title, note)
        self.sections.append(s)
        return s

    def gap(self, what, why):
        self.gaps.append((what, why))

    def extra(self, what, why):
        self.extras.append((what, why))

    def new_path(self, rel):
        p = self.pack.path(rel)
        if p is not None:
            self.claimed.add(rel.lower())
        return p

    def old_path(self, rel):
        p = catalog.find(self.install, rel)
        if p is not None:
            self.used.add(p.relative_to(self.install).as_posix().lower())
        return p

    def cached(self, key, make):
        if key not in self.cache:
            self.cache[key] = make()
        return self.cache[key]

    def new_bank(self, rel):
        def load():
            p = self.new_path(rel)
            return read_bank(p.read_bytes()) if p else None
        return self.cached(('new', rel), load)

    def old_bank(self, rel):
        def load():
            p = self.old_path(rel)
            return read_bank(p.read_bytes()) if p else None
        return self.cached(('old', rel), load)

    def old_palette(self, key):
        def load():
            if key == 'game':
                p = self.old_path('Graphics/game.pal')
                return catalog.read_jasc(p) if p else np.zeros((256, 3), np.uint8)
            rel = {'book800': 'Graphics/Interface/800/Newspaper.bmp', 'book640': 'Graphics/Interface/640/Newspaper.bmp',
                   'menu': 'Graphics/Menu/Main Menu.bmp', 'faces': 'Graphics/Menu/Change Details.bmp'}[key]
            p = catalog.find(self.install, rel)
            return catalog.bmp_palette(p) if p else self.old_palette('game')
        return self.cached(('oldpal', key), load)

    def new_palette(self, key):
        return self.pack.palette(key)

    def bitmap(self, path):
        with Image.open(path) as im:
            return im.convert('RGBA')

    # -------- generic banks

    def bank_frames(self, section, rel, name, new_key, old_key, frames=None, original=None):
        """Pair frame i of the pack bank `rel` with frame i of the install bank. Returns the items added."""
        new, old = self.new_bank(rel), self.old_bank(original or rel)
        npal, opal = self.new_palette(new_key), self.old_palette(old_key)
        count = max(len(new or []), len(old or []))
        wanted = [i for i in (range(count) if frames is None else frames) if i < count]
        stand_ins, padding, missing, blank = [], [], [], []
        added = 0
        for i in wanted:
            a = record_picture(old, i, opal)
            b = record_picture(new, i, npal)
            stand = new is not None and i < len(new) and is_stand_in(new, i)
            in_original = old is not None and i < len(old)
            if stand and not in_original:
                padding.append(i)
                continue
            if stand and visible(a):
                stand_ins.append(i)
            elif visible(a) and not visible(b):
                (missing if new is None or i >= len(new) else blank).append(i)
            tag = 'STAND-IN' if stand else ('new is empty' if visible(a) and not visible(b) else '')
            if section.add(f'{name} #{i}', a, b, tag, lone=old is None):
                added += 1
                if b is not None:
                    self.shown[rel] += 1
        if new is None:
            self.gap(rel, 'not in the pack: the original shows')
        else:
            if stand_ins:
                self.gap(f'{rel} frames {span(stand_ins)}', 'the pack has only a numbered stand-in square')
            if missing:
                self.gap(f'{rel} frames {span(missing)}', 'past the end of the pack bank: nothing is drawn')
            if blank:
                self.gap(f'{rel} frames {span(blank)}', 'the pack frame is empty where the original has a picture')
            if old is None:
                if added:
                    self.extra(rel, f'{added} pictures: the install has no such bank')
            else:
                beyond = [i for i in wanted if i >= len(old) and i not in padding and visible(record_picture(new, i, npal))]
                if beyond:
                    self.extra(f'{rel} frames {span(beyond)}', 'past the end of the original bank')
        return added

    # -------- groups

    def menus(self):
        s = self.section('menus', 'Menu backgrounds (Graphics/Menu/*.bmp)')
        new = {p.name.lower(): p.name for p in sorted((self.root / 'Graphics/Menu').glob('*.bmp'))}
        folder = catalog.find(self.install, 'Graphics/Menu')
        old = {p.name.lower(): p.name for p in sorted(folder.glob('*')) if p.suffix.lower() == '.bmp'} if folder else {}
        for low in sorted(new.keys() | old.keys()):
            name = new.get(low) or old[low]
            rel = 'Graphics/Menu/' + name
            a = self.old_path(rel) if low in old else None
            b = self.new_path(rel) if low in new else None
            s.add(name, self.bitmap(a) if a else None, self.bitmap(b) if b else None, lone=a is None)
            if b:
                self.shown[rel] += 1
            if a is None:
                self.extra(rel, 'a pack-only page')
            elif b is None:
                self.gap(rel, 'not in the pack: the original shows')
        for file in ('Menu Buttons.spr', ui.FLAGS_FILE):
            s = self.section('menus', f'Graphics/Menu/{file}')
            self.bank_frames(s, f'Graphics/Menu/{file}', Path(file).stem, 'menu', 'menu')

    def stills(self):
        s = self.section('stills', 'Loading and prison stills')
        for subject in ('Loading', 'Prison'):
            for width in (640, 800, 1024):
                rel = f'Graphics/{subject}{width}.bmp'
                a, b = self.old_path(rel), self.new_path(rel)
                s.add(f'{subject}{width}.bmp', self.bitmap(a) if a else None, self.bitmap(b) if b else None, lone=a is None)
                if b:
                    self.shown[rel] += 1
                elif a:
                    self.gap(rel, 'not in the pack: the original shows')

    def organiser(self):
        s = self.section('backgrounds', 'Book and desk bitmaps')
        for res, name in (('800', 'Newspaper.bmp'), ('640', 'Newspaper.bmp'), ('800', 'Newspaper1024.bmp')):
            rel = f'Graphics/Interface/{res}/{name}'
            a, b = self.old_path(rel), self.new_path(rel)
            s.add(f'{res}/{name}', self.bitmap(a) if a else None, self.bitmap(b) if b else None, lone=a is None)
            if b:
                self.shown[rel] += 1
            elif a:
                self.gap(rel, 'not in the pack: the original shows')
        for name in ('Desk.bmp', 'DeskProps.rgba', 'DeskClutter.rgba', 'DeskExtras.rgba'):
            rel = f'Graphics/Interface/800/{name}'
            p = self.new_path(rel)
            if not p:
                continue
            frames = [self.bitmap(p)] if name.endswith('.bmp') else catalog.read_cutouts(p)
            for i, image in enumerate(frames):
                s.add(f'800/{name} #{i}', None, image, lone=True)
                self.shown[rel] += 1
            self.extra(rel, f'desk pictures for wide screens: {len(frames)}')

        additions = ('MemberBoard.spr', 'DealerBar.spr', 'StarOutline.spr', 'JailShadow.spr')
        tab_frames = {0, 1, 2, 3, 4, 121, 122, 123, 124}
        backgrounds = self.section('backgrounds', 'Book pages and full-spread sprites')
        for res in ui.SETS:
            key = 'book' + res
            for number, file in enumerate(ui.FILE_NAMES):
                rel = f'Graphics/Interface/{res}/{file}'
                new, old = self.new_bank(rel), self.old_bank(rel)
                if new is None and old is None:
                    continue
                short = f'{Path(file).stem} {res} b{number:02}'
                count = max(len(new or []), len(old or []))

                def large(i):
                    for bank in (old, new):
                        if bank and i < len(bank):
                            w, h = bank[i][0][:2]
                            if w >= 250 and h >= 200:
                                return True
                    return False

                tabs = [i for i in range(count) if number in (0, 2) and i in tab_frames]
                big = [i for i in range(count) if i not in tabs and large(i)]
                rest = [i for i in range(count) if i not in tabs and i not in big]
                if tabs:
                    s = self.section('tabs', f'{rel} (bank {number:02})')
                    self.bank_frames(s, rel, short, key, key, tabs)
                if big:
                    self.bank_frames(backgrounds, rel, short, key, key, big)
                s = self.section('icons', f'{rel} (bank {number:02})')
                self.bank_frames(s, rel, short, key, key, rest)
            s = self.section('icons', f'Graphics/Interface/{res}: pack-only organiser pictures')
            for file in additions:
                rel = f'Graphics/Interface/{res}/{file}'
                bank = self.new_bank(rel)
                if bank is None:
                    continue
                for i, ((w, h, *_), pixels) in enumerate(bank):
                    if file == 'JailShadow.spr':  # a greyscale shade map, not palette indices
                        image = picture(w, h, pixels, np.repeat(np.arange(256, dtype=np.uint8)[:, None], 3, 1))
                    else:
                        image = picture(w, h, pixels, self.new_palette(key))
                    s.add(f'{Path(file).stem} {res} #{i}', None, image, lone=True)
                    self.shown[rel] += 1
                self.extra(rel, 'added by the pack')

    def interface(self):
        frame = [*range(0, 8), 16, 17, 18]
        pointers = [*range(8, 16), *range(19, 37)]
        s = self.section('cursors', 'Graphics/Sprites.spr: pointers')
        self.bank_frames(s, 'Graphics/Sprites.spr', 'Sprites', 'cursor', 'game', pointers)
        s = self.section('icons', 'Graphics/Sprites.spr: window frame pieces')
        sprites = self.new_bank('Graphics/Sprites.spr') or []
        self.bank_frames(s, 'Graphics/Sprites.spr', 'Sprites', 'game', 'game',
                         frame + [i for i in range(37, len(sprites))])
        for file in ('WindowIcons.spr', 'BuildingWindow.spr', 'Buttons.spr', 'Clock.spr', 'ClockButtons.spr',
                     'MessageButtons.spr', 'TagButtons.spr', 'Arrows.spr'):
            rel = 'Graphics/' + file
            s = self.section('icons', rel)
            self.bank_frames(s, rel, Path(file).stem, 'game', 'game')

    # -------- portraits

    def portraits(self):
        p = catalog.find(self.install, 'Graphics/Interface/800/Heads.dat')
        if p is None or self.pack.path('Graphics/Portraits/portraits.pal') is None:
            self.gap('Portraits', 'the pack has no portrait set (or the install has no Heads.dat): the originals show')
            return
        self.claimed.add('graphics/portraits/portraits.pal')
        heads = parse_heads(p.read_bytes())
        npal = self.new_palette('portraits')
        names = [('face', i, f['file']) for i, f in enumerate(heads['faces'])]
        names += [('outfit', i, name) for i, name in enumerate(heads['files'])]
        sides = [('80', 'Graphics/Interface/800/Faces/', 'book800', 'cards and organiser'),
                 ('64', 'Graphics/Interface/640/Faces/', 'book640', '640 x 480 cards')]
        clear, clear_files = 0, set()
        for size, folder, old_key, where in sides:
            for kind in ('face', 'outfit'):
                s = self.section('portraits', f'Portraits/{size}/{kind}-N.spr against {folder}*.spr ({where})',
                                 'faces: head, hair, eyes, nose, mouth layers and the white ground'
                                 if kind == 'face' else 'clothes and hats')
                for this, number, original in names:
                    if this != kind:
                        continue
                    rel = f'Graphics/Portraits/{size}/{kind}-{number}.spr'
                    new = self.new_bank(rel)
                    old = self.old_bank(folder + original)
                    if new is None:
                        if old and any(visible(record_picture(old, i, self.old_palette(old_key))) for i in range(len(old))):
                            self.gap(f'{folder}{original}', f'no {rel} in the pack')
                        continue
                    old = old or []
                    empty = []
                    for i in range(max(len(new), len(old))):
                        a = record_picture(old, i, self.old_palette(old_key))
                        b = record_picture(new, i, npal) if i < len(new) else None
                        if visible(a) and not visible(b):
                            empty.append(i)
                        if s.add(f'{kind}-{number} {Path(original).stem} {size} #{i}', a, b):
                            self.shown[rel] += 1
                    clear += len(empty)
                    if empty:
                        clear_files.add(rel)
        if clear:
            self.gap(f'{clear} portrait layer pictures in {len(clear_files)} pack files',
                     'left clear where the original layer draws: the pack builds clothes and hats differently '
                     '(some choices are bareheaded or one complete coat); judge these on the composed portraits')
        self.composed(heads, npal)
        self.front_end_portraits(npal)

    def whole_portrait(self, heads, number, clothes, size, old_folder, old_key, npal):
        """(original, new) portrait put together as the game does (crates/game/src/portrait.rs build_parts),
        with a fixed pick where the game draws a random one."""
        face = heads['faces'][number]

        def build(head, garment, palette):
            """`head` is the face's bank, `garment(i)` the bank of clothes file i."""
            parts, ids = [], face['sprites']

            def put(bank, i):
                if bank is not None and i < len(bank):
                    spec, pixels = bank[i]
                    image = picture(spec[0], spec[1], pixels, palette)
                    if image is not None:
                        parts.append((spec[2], spec[3], image))

            put(head, ids[0])
            picks = [number % len(part) if part else 0 for part in heads['clothes'][clothes][0][0]]
            for layer in (0, 1):
                if layer == 1:
                    put(head, ids[1])
                    # hair, eyes, nose, mouth: (first sprite, how many)
                    for base, kinds in ((4, 4), (3, 3), (2, 2), (5, 5)):
                        put(head, ids[base] + number % max(1, face['kinds'][kinds]))
                sprites, which = heads['clothes'][clothes][layer]
                for i, pick in enumerate(picks):
                    if i < len(sprites) and pick < len(sprites[i]):
                        put(garment(which[i][pick]), sprites[i][pick])
            if not parts:
                return None
            canvas = Image.new('RGBA', (size, size))
            for x, y, image in parts:
                layer_image = Image.new('RGBA', (size, size))
                layer_image.paste(image, (x, y))
                canvas.alpha_composite(layer_image)
            return canvas

        old = build(self.old_bank(old_folder + face['file']),
                    lambda k: self.old_bank(old_folder + heads['files'][k]), self.old_palette(old_key))
        new = build(self.new_bank(f'Graphics/Portraits/{size}/face-{number}.spr'),
                    lambda k: self.new_bank(f'Graphics/Portraits/{size}/outfit-{k}.spr'), npal)
        return old, new

    def composed(self, heads, npal):
        for size, folder, old_key in ((80, 'Graphics/Interface/800/Faces/', 'book800'),
                                      (64, 'Graphics/Interface/640/Faces/', 'book640')):
            s = self.section('portraits', f'Composed portraits, {size} px: every face in several of its outfit slots',
                             'the game picks parts at random; here each face takes a fixed pick')
            for number, face in enumerate(heads['faces']):
                if face['group'] >= len(heads['outfits']):
                    continue
                sets = heads['outfits'][face['group']]
                for slot, role in ((0, 'team boss'), (1, 'hood'), (6, 'resident'), (4, 'police')):
                    if slot < len(sets) and sets[slot]:
                        clothes = sets[slot][number % len(sets[slot])]
                        s.add(f'face {number} {role} {size}',
                              *self.whole_portrait(heads, number, clothes, size, folder, old_key, npal))

    def front_end_portraits(self, npal):
        """The leader portraits of the front end: its own tables and faces (64 px, outfit slot 3)."""
        p = self.old_path('Graphics/Menu/Heads.dat')
        folder = catalog.find(self.install, 'Graphics/Menu/Faces')
        if p is None or folder is None:
            return
        heads = parse_heads(p.read_bytes())
        s = self.section('portraits', 'Front end portraits (Graphics/Menu/Faces), composed: the leader outfits',
                         'the front end has its own colours; only the layers it can draw are meaningful, so whole faces')
        for number, face in enumerate(heads['faces']):
            sets = heads['outfits'][face['group']] if face['group'] < len(heads['outfits']) else []
            if len(sets) > 3:
                for k, clothes in enumerate(dict.fromkeys(sets[3])):
                    s.add(f'front face {number} outfit {k}',
                          *self.whole_portrait(heads, number, clothes, 64, 'Graphics/Menu/Faces/', 'faces', npal))
        self.used.update(f.relative_to(self.install).as_posix().lower() for f in folder.iterdir() if f.is_file())

    # -------- people

    def people(self):
        new = self.new_bank('Graphics/PlaceholderPeople.spr')
        path = self.old_path('Graphics/PeopleSprites.dat')
        if new is None or path is None:
            if new is None:
                self.gap('Graphics/PeopleSprites.dat', 'the pack has no people: the originals show')
            return
        people = parse_people(path.read_bytes())
        table = self.old_path('Graphics/Actions.xtx')
        actions, sets = parse_actions(table.read_bytes()) if table else ([], [])
        poses_file = self.pack.path('Graphics/people-poses.txt')
        poses = poses_file.read_text(encoding='ascii').split() if poses_file else []
        if not poses or len(new) % (len(poses) * 128):
            s = self.section('people', 'Graphics/PlaceholderPeople.spr (unrecognised layout: pictures in bank order)')
            self.bank_frames(s, 'Graphics/PlaceholderPeople.spr', 'PlaceholderPeople', 'street', 'game')
            self.notes.append('The pack people layout was not recognised: people are not paired.')
            return
        rounds = len(new) // (len(poses) * 128)
        opal, npal = self.old_palette('game'), self.new_palette('street')
        heads_path = catalog.find(self.install, 'Graphics/Interface/800/Heads.dat')
        heads = parse_heads(heads_path.read_bytes()) if heads_path else None
        male, female = [], []
        if heads:
            styles = [{heads['faces'][f]['style'] for pair in heads['parts'] for f in pair[sex]
                       if f < len(heads['faces'])} for sex in (0, 1)]
            for i, (looks, _) in enumerate(people['groups']):
                (female if i in styles[1] and i not in styles[0] else male).append(looks)
        male = male or [g[0] for g in people['groups']]
        female = female or male
        officers = [g[1][0] for g in people['groups'] if g[1]] or male[0][:1]

        def interleave(groups):
            longest = max(len(g) for g in groups)
            return [g[i] for i in range(longest) for g in groups if i < len(g)]

        men, women = interleave(male), interleave(female)
        # model order of the pack bank: suit, officer, coat, dress (tools/blender/people/layout.py)
        models = ('suit', 'officer', 'coat', 'dress')
        looks_of = {'suit': men[0::2], 'officer': officers, 'coat': men[1::2] or men, 'dress': women}

        def original_look(model, r):
            if rounds == people_layout.VARIANTS and len(people['looks']) >= 1632:
                return clothes.original(model, r) * 4  # the look this round follows, empty-handed
            choices = looks_of[model]
            return min(choices[r % len(choices)] * 4, len(people['looks']) - 1)

        def new_picture(pose, r, m, direction, frame):
            block = poses.index(pose) if pose in poses else 0
            return ((block * rounds + r) * 4 + m) * 32 + direction * 4 + frame % 4

        def bleeding(action, r, m, direction, frame, old_frame):
            """A fallen body with its blood, as the game draws it (street_draw.rs: blood_pictures)."""
            body = [new_picture('fall', r, m, direction, frame)]
            if 'pool' not in poses:
                return body
            if action == 13:
                return [new_picture('pool', r, m, direction, min(old_frame // 2, 3)), *body,
                        new_picture('chest', r, m, direction, frame)]
            kind = {24: 'graze', 25: 'chest', 26: 'head', 29: 'graze', 30: 'chest', 31: 'head'}.get(action)
            return body + ([new_picture(kind, r, m, direction, frame)] if kind else [])

        def pair(look, anim, direction, frame, index):
            old = None
            dirs = people['anims'][anim] if anim is not None and anim < len(people['anims']) else []
            if dirs:
                d = dirs[direction % len(dirs)]
                if d:
                    old = layered(people['sprites'],
                                  person_layers(people, look, anim, direction % len(dirs), min(frame, len(d) - 1)), opal)
            return shared_canvas(old, layered(new, index if isinstance(index, list) else [index], npal))

        def anim_of(body, action):
            if body < len(sets) and action < len(sets[body][1]) and sets[body][1][action] != -1:
                return sets[body][1][action]
            return next((row[action] for _, row in sets if action < len(row) and row[action] != -1), None)

        def frames_in(anim):
            return len(people['anims'][anim][0]) if anim is not None and anim < len(people['anims']) else 0

        # body set rows: 0 standard; 9 a single pistol (the shooting picture); actions: 0 walk, 1 run, 2 stand,
        # 7 use (shooting), 13 death (docs/formats and crates/sim/src/behaviour.rs)
        gun = 9 if len(sets) > 9 else 0
        standard = [('walk', 0, 0, 0), ('stand', 0, 2, 0), ('run', 0, 1, 0), ('shoot', gun, 7, -1), ('fall', 0, 13, -2)]
        self.notes.append('People: the original builds hundreds of looks from layers and many action animations; the '
                          'pack has a fixed set of outfits per pose. Each outfit stands beside the '
                          'original look it follows (tools/blender/people/clothes.py).')
        for m, model in enumerate(models):
            s = self.section('people', f'People by action: {model} (plain outfit), 8 directions',
                             f'original look {original_look(model, 0)}; one frame per action and direction')
            for pose, body, action, which in standard:
                anim = anim_of(body, action)
                n = frames_in(anim)
                for direction in range(8):
                    last = n - 2 if 'outline' in poses else n - 1
                    old_frame = 0 if which == 0 else (last if which == -2 else n // 2)
                    new_frame = {0: 0, -1: 2, -2: 3}[which]
                    a, b = pair(original_look(model, 0), anim, direction, max(0, old_frame),
                                bleeding(13, 0, m, direction, new_frame, old_frame) if pose == 'fall'
                                else new_picture(pose, 0, m, direction, new_frame))
                    s.add(f'{model} {pose} dir {direction} (orig {n} frames)', a, b)
                if pose == 'fall' and 'outline' in poses:
                    # The last frame of the original death is the chalk outline; the one before it still has the body.
                    for direction in range(8):
                        a, b = pair(original_look(model, 0), anim, direction, max(0, n - 1),
                                    new_picture('outline', 0, m, direction, 0))
                        s.add(f'{model} outline dir {direction} (orig frame {n - 1} of {n})', a, b)

        for pose, action, blocks in (('walk', 0, ('walk', 'walk1', 'walk2')), ('run', 1, ('run', 'run1', 'run2'))):
            if not all(b in poses for b in blocks):
                continue
            anim = anim_of(0, action)
            n = frames_in(anim)
            for m, model in enumerate(models):
                s = self.section('people', f'People {pose} cycle: {model}, all 12 pictures, directions 0 and 2',
                                 f'the original cycle has {n} frames')
                for direction in (0, 2):
                    for frame in range(max(12, n)):
                        a, b = pair(original_look(model, 0), anim, direction, frame % max(1, n),
                                    new_picture(blocks[frame % 12 % 3], 0, m, direction, frame % 12 // 3))
                        s.add(f'{model} {pose} dir {direction} frame {frame}', a, b)

        users = {}
        for body, (set_name, row) in enumerate(sets):
            for action, anim in enumerate(row):
                if anim >= 0:
                    name = actions[action] if action < len(actions) and actions[action] else f'action {action}'
                    users.setdefault(anim, []).append((body, set_name, action, name))
        s = self.section('people', f'Every original people animation ({len(people["anims"])}), 8 directions, middle frame',
                         'new = what the game draws from the pack for that action')
        total_frames = 0
        for anim, dirs in enumerate(people['anims']):
            total_frames += sum(len(d) for d in dirs)
            uses = users.get(anim, [])
            body, set_name, action, name = uses[0] if uses else (0, 'no table entry', 2, '')
            shooting = action in (7, 8) and body in (1, 2, 3, 9, 10)
            if action in (46, 47) and 'outline' in poses:
                pose = 'outline'
            elif action == 13 or 23 <= action <= 26 or 28 <= action <= 31:
                pose = 'fall'
            elif action in (1, 3):
                pose = 'run'
            elif action == 0:
                pose = 'walk'
            elif shooting:
                pose = 'shoot'
            else:
                pose = 'stand'
            more = f' +{len(uses) - 1}' if len(uses) > 1 else ''
            for direction, frames in enumerate(dirs):
                if not frames:
                    continue
                frame = len(frames) // 2
                new_frame, block = frame % 4, pose
                acted = act_picture(action, body, frame, len(frames)) if 'sit' in poses else None
                if 'smoke0' in poses:
                    acted = gesture_picture(action, body, shooting, frame, len(frames))
                if action == 13:
                    new_frame = 3
                elif pose in ('walk', 'run') and f'{pose}1' in poses:
                    block = (pose, pose + '1', pose + '2')[frame % 3]
                    new_frame = frame // 3 % 4
                elif pose == 'shoot' and action == 8:
                    new_frame = 0
                elif pose == 'stand':
                    new_frame = 0
                turned = direction % 8
                # The two falls and their outlines, and the picture of a stage (street_draw.rs: fall_direction, fall_picture)
                if 23 <= action <= 26 or action == 46:
                    turned = turned | 1 if body == 12 else turned & 6
                elif 28 <= action <= 31 or action == 47:
                    turned |= 1
                if pose == 'fall' and action != 13:
                    new_frame = 0 if frame < 2 else 1 if frame < 5 else 2 if frame < 8 else 3
                if acted:
                    (pose, new_frame), block = acted, acted[0]
                    # lying is drawn in the odd directions, like the falls (street_draw.rs: lies)
                    if action in (18, 19, 22, 48):
                        turned |= 1
                a, b = pair(original_look('suit', 0), anim, direction, frame,
                            bleeding(action, 0, 0, turned, new_frame, frame) if block == 'fall' and body != 12
                            else new_picture(block, 0, 0, turned, new_frame))
                s.add(f'anim {anim} {set_name}: {name}{more} d{direction} ({len(frames)}f) > {pose}', a, b)
        self.notes.append(f'The original has {len(people["anims"])} people animations, {total_frames} animation frames '
                          f'and {len(people["sprites"])} layer sprites; the pack has {len(new)} pictures in '
                          f'{len(poses)} poses x {rounds} rounds x 4 outfits x 8 directions x 4 pictures.')

        for pose in poses:
            if pose in people_layout.BLOOD:
                continue  # drawn over and under the falls above
            base = pose.rstrip('12')
            action = {'walk': 0, 'stand': 2, 'run': 1, 'shoot': 7, 'fall': 13, 'outline': 13}.get(base, 2)
            anim = anim_of(gun if base == 'shoot' else 0, action)
            n = frames_in(anim)
            body = n - 2 if 'outline' in poses else n - 1
            frame = {'fall': max(0, body), 'outline': max(0, n - 1), 'shoot': n // 2}.get(base, {'': 0, '1': 1, '2': 2}[pose[len(base):]])
            s = self.section('people', f'Every outfit variant: {pose} ({rounds * 4} outfits x 8 directions)',
                             'first of 4 pictures (fall: last), each beside the look it follows')
            for r in range(rounds):
                for m, model in enumerate(models):
                    for direction in range(8):
                        a, b = pair(original_look(model, r), anim, direction, min(frame, max(0, n - 1)),
                                    bleeding(13, r, m, direction, 3, body) if base == 'fall'
                                    else new_picture(pose, r, m, direction, 0))
                        s.add(f'{model}{r or ""} {pose} d{direction}', a, b)
        self.shown['Graphics/PlaceholderPeople.spr'] += len(new)

    # -------- vehicles and street objects

    def vehicles(self):
        rel = 'Graphics/PlaceholderVehicles.spr'
        new = self.new_bank(rel)
        source = 'Graphics/VehicleAndStreetFurnitureSprites.dat'
        path = self.old_path(source)
        if new is None or path is None:
            if new is None:
                self.gap(source, 'the pack has no vehicles or street objects: the originals show')
            return
        types, sprites = parse_vehicles(path.read_bytes())
        opal, npal = self.old_palette('game'), self.new_palette('street')

        def rows(name):
            p = self.pack.path('Graphics/' + name)
            if not p:
                return []
            self.claimed.add(('graphics/' + name))
            return [[int(v) for v in line.split()] for line in p.read_text(encoding='ascii').splitlines() if line.strip()]

        variants = {r[0]: (r[1], r[2]) for r in rows('vehicle-variants.tsv') if len(r) == 3}
        shadows = {r[0]: r[1] for r in rows('vehicle-shadows.tsv') if len(r) == 2}
        effects = {}
        for r in rows('street-effects.tsv'):
            if len(r) == 5:
                effects.setdefault(r[0], []).append(r[2:])

        def stand_in(t, d):
            spec, pixels = new[t * 16 + d]
            return spec == (32, 32, 0, 0, 32, 32) and pixels == generator.vehicle(t, d)

        def old_stack(t, anim, direction, frame=0):
            anims = types[t][0]
            if anim >= len(anims) or not anims[anim]:
                return []
            dirs = anims[anim]
            if direction >= len(dirs) or not dirs[direction]:
                return []
            return layered(sprites, dirs[direction][min(frame, len(dirs[direction]) - 1)], opal)

        counted = set()
        stand_types = []
        doors = 0
        for t, (anims, parts) in enumerate(types):
            if t * 16 + 15 >= len(new) or not anims:
                self.gap(f'street object type {t}', 'no pictures in the pack bank')
                continue
            doors += len(parts)
            directions = len(anims[0])
            if t in effects:
                # Its own table (effects.py): every direction and frame against the original's.
                s = self.section('motors', f'Type {t}: {len(anims)} animations, every picture', '')
                counted.update(range(t * 16, t * 16 + 16))
                for anim, (dirs, frames, first) in enumerate(effects[t]):
                    counted.update(range(first, first + dirs * frames))
                    for d in range(dirs):
                        for f in range(frames):
                            a, b = shared_canvas(old_stack(t, anim, d, f), layered(new, [first + d * frames + f], npal))
                            if visible(a) or visible(b):  # many flashes have dark frames
                                s.add(f'type {t} anim {anim} dir {d} frame {f}', a, b)
                continue
            stand = all(stand_in(t, d) for d in range(16))
            if stand:
                stand_types.append(t)
            s = self.section('motors', f'Type {t}: {directions} original directions, {len(anims)} animations',
                             'the pack has only a generic stand-in square' if stand else '')
            seen = set()
            tag = 'STAND-IN' if stand else ''
            for d in range(max(16, directions)):
                index = t * 16 + d if d < 16 else None
                key = (new[index][0], new[index][1]) if index is not None else None
                old = old_stack(t, 0, d) if d < directions else []
                if not old and key in seen:
                    continue
                seen.add(key)
                counted.add(index)
                a, b = shared_canvas(old, layered(new, [index], npal) if index is not None else [])
                frames = len(anims[0][d]) if d < directions else 0
                s.add(f'type {t} dir {d}' + (f' ({frames}f)' if frames > 1 else ''), a, b, tag)
            count, first = variants.get(t, (0, 0))
            for k in range(count):
                seen = set()
                for d in range(16):
                    index = first + 16 * k + d
                    if index >= len(new):
                        break
                    counted.add(index)
                    if (new[index][0], new[index][1]) in seen:
                        continue
                    seen.add((new[index][0], new[index][1]))
                    old = old_stack(t, 0, d if d < directions else 0)
                    a, b = shared_canvas(old, layered(new, [index], npal))
                    s.add(f'type {t} variant {k + 1} dir {d}', a, b)
            if t in shadows:
                seen = set()
                for d in range(16):
                    index = shadows[t] + d
                    if index >= len(new):
                        break
                    counted.add(index)
                    old = old_stack(t, 1, d)
                    if not old and (new[index][0], new[index][1]) in seen:
                        continue
                    seen.add((new[index][0], new[index][1]))
                    a, b = shared_canvas(old, layered(new, [index], npal))
                    s.add(f'type {t} shadow dir {d}', a, b)
            for anim in range(1, len(anims)):
                if anim == 1 and t in shadows:
                    continue
                if not anims[anim] or not anims[anim][0]:
                    continue
                n = len(anims[anim][0])
                index = t * 16
                a, b = shared_canvas(old_stack(t, anim, 0, n // 2), layered(new, [index], npal))
                s.add(f'type {t} anim {anim} ({len(anims[anim])}d {n}f)', a, b, tag)
        self.shown[rel] += len(counted - {None})
        if stand_types:
            self.gap(f'street object types {span(stand_types)} ({rel})', 'only a generic stand-in square is drawn')
        if doors:
            self.gap(f'vehicle door and light parts ({doors} parts in {source})', 'the port does not draw them yet')
        unused = [i for i in range(len(new)) if i not in counted]
        leftover = [i for i in unused if not (i < 1024 and new[i][1] == generator.vehicle(i // 16, i % 16))]
        self.notes.append(f'Vehicle bank: {len(new)} pack pictures; {len(unused) - len(leftover)} are generic filler for '
                          f'types the original does not have, {len(leftover)} repeat or unused pictures are not shown.')

    # -------- street pieces, shopfronts, damaged cuts

    def street(self):
        rel = 'Graphics/Map Graphics/locations.tyl'
        p, q = self.new_path(rel), self.old_path(rel)
        if p is None:
            self.gap(rel, 'not in the pack: the original shows')
            return
        data, original = p.read_bytes(), q.read_bytes() if q else b''
        npal, opal = self.new_palette('street'), self.old_palette('game')
        total, base = len(data) // 0x404, len(original) // 0x404
        classes = generator.street_classes()
        fillers = {k: generator.street_tile(k) for k in set(classes.values()) | {'other'}}

        def pixels(d, i):
            return d[i * 0x404:i * 0x404 + 1024]

        def stand_in(i):
            return pixels(data, i) == fillers[classes.get(i, 'other')] or pixels(data, i) == placeholder.tile(i)

        damaged = {piece for name in damage_layout.CUTS for piece, _, _ in damage_layout.cells(name)}
        shown = set()

        plain = self.section('street', f'{rel}: ordinary pieces (original ids 1-{base - 1})')
        burnt = self.section('damage', f'{rel}: damaged and burnt street pieces')
        stand_ids, empty_ids = [], []
        for i in range(total if not base else min(base, total)):
            a = picture(32, 32, pixels(original, i), opal) if i < base else None
            b = picture(32, 32, pixels(data, i), npal)
            stand = stand_in(i)
            if stand and visible(a):
                stand_ids.append(i)
            elif visible(a) and not visible(b):
                empty_ids.append(i)
            if stand and not visible(a):
                continue
            (burnt if i in damaged else plain).add(f'piece {i}', a, b, 'STAND-IN' if stand else '')
            shown.add(i)
        if base > total:
            self.gap(f'{rel} pieces {total}-{base - 1}', 'past the end of the pack bank')
        if stand_ids:
            self.gap(f'{rel} pieces {span(stand_ids)}', 'only a generic stand-in tile')
        if empty_ids:
            self.gap(f'{rel} pieces {span(empty_ids)}', 'the pack piece is empty where the original draws')

        def table(name):
            path = self.pack.path('Graphics/Map Graphics/' + name)
            if not path:
                return []
            self.claimed.add(('graphics/map graphics/' + name).lower())
            return [line.split('\t') for line in path.read_text(encoding='utf-8').splitlines()
                    if line.strip() and not line.startswith('#')]

        groups = {}  # base piece -> [(variant id, what)]
        for row in table('street-variants.tsv'):
            ids = [int(v) for v in row if v.isdigit()]
            first = next((i for i in ids if i < base), ids[0] if ids else None)
            for i in ids:
                if i >= base:
                    groups.setdefault(first, []).append((i, ''))
        shop_rows = table('shopfront-variants.tsv')
        if not shop_rows:
            self.notes.append('This pack has no shopfront table: ground floors by trade do not exist as a set; '
                              'shop windows are among the street pieces and their variants.')
        trades = {}
        for row in shop_rows:
            if row[0] == 'category':
                trades.setdefault(row[2], []).append(row[1])
        shops = {}
        for row in shop_rows:
            if row[0] == 'shop':
                trade = '/'.join(trades.get(row[1], [row[1]]))
                shops.setdefault(int(row[2]), []).extend((int(i), trade) for i in row[3:])

        taken = set(shown)
        unique_total, listed = 0, set()
        for title, source, group in (('street variants: further pictures of the same piece', groups, 'street'),
                                     ('shopfronts: ground floors by trade', shops, 'street'),
                                     ('variants of damaged pieces', None, 'damage')):
            s = self.section(group, f'{rel}: {title}',
                             'the base original once, then its new pictures; a picture already shown is not repeated')
            if source is None:
                source = {k: v for k, v in groups.items() if k in damaged}
            for k in sorted(source):
                if group == 'street' and source is groups and k in damaged:
                    continue
                pictures = []
                for i, what in source[k]:
                    if i >= total:
                        continue
                    taken.add(i)
                    key = pixels(data, i)
                    if (key, what) in listed or (not what and key in listed):
                        continue
                    listed.update((key, (key, what)))
                    b = picture(32, 32, key, npal)
                    if visible(b) and not stand_in(i):
                        pictures.append((i, what, b))
                if not pictures:
                    continue
                if k < base:
                    s.add(f'base {k} original', picture(32, 32, pixels(original, k), opal), picture(32, 32, pixels(data, k), npal))
                for i, what, b in pictures:
                    s.add(f'{k} > {i} {what}'.strip(), None, b, lone=True)
                unique_total += len(pictures)

        orphans = self.section('street', f'{rel}: pack pieces that no variant table names')
        filler, repeats = 0, 0
        for i in range(base, total):
            if i in taken:
                continue
            key = pixels(data, i)
            if stand_in(i) or not any(key):
                filler += 1
                continue
            if key in listed:
                repeats += 1
                continue
            listed.add(key)
            orphans.add(f'piece {i}', None, picture(32, 32, key, npal), lone=True)
        self.shown[rel] += total
        if total > base:
            self.extra(f'{rel} pieces {base}-{total - 1}',
                       f'{total - base} pieces added by the pack; {unique_total} different variant and shopfront pictures '
                       f'and {len(orphans.items)} unnamed ones are shown; the others are filler, empty or repeat a '
                       'picture already shown')

    # -------- overhead maps

    def tiles(self, path, size, counted):
        if path is None:
            return None
        return [((size, size), t[2]) for t in catalog.read_tiles(path, size, counted)]

    def overhead(self):
        folder = 'Graphics/Map Graphics/'
        npal, opal = self.new_palette('map'), self.old_palette('game')
        design = {}
        path = self.pack.path(folder + 'roof-variants.tsv')
        if path:
            self.claimed.add((folder + 'roof-variants.tsv').lower())
            for line in path.read_text(encoding='ascii').splitlines():
                ids = [int(v) for v in line.split()]
                for v in ids[1:]:
                    design[2 * v], design[2 * v + 1] = 2 * ids[0], 2 * ids[0] + 1
        for file, size, counted, filler in (('maptiles.tyl', 32, False, generator.plan_tile),
                                            ('EcoOverlay.tyl', 32, False, generator.plan_tile),
                                            ('lowborders.tyl', 32, True, generator.patterned_tile),
                                            ('mediumroofs.tyl', 20, False, lambda i: generator.roof_tile(i // 2)),
                                            ('medborders.tyl', 20, True, lambda i: generator.patterned_tile(i, 20))):
            rel = folder + file
            new = self.tiles(self.new_path(rel), size, counted)
            old = self.tiles(self.old_path(rel), size, counted)
            if new is None:
                if old is not None:
                    self.gap(rel, 'not in the pack: the original shows')
                continue
            s = self.section('overhead', rel)
            stands, filled, extra = [], 0, []
            base = len(old or [])
            for i in range(max(len(new), base)):
                a = picture(size, size, old[i][1], opal) if i < base else None
                b = picture(size, size, new[i][1], npal) if i < len(new) else None
                stand = i < len(new) and (new[i][1] == filler(i) or new[i][1] == placeholder.tile(i)[:size * size])
                if stand and i >= base:
                    filled += 1
                    continue
                if stand and visible(a):
                    stands.append(i)
                if i >= base:
                    if not visible(b):
                        continue
                    extra.append(i)
                    origin = design.get(i)
                    if origin is not None and origin < base:
                        s.add(f'{file[:-4]} #{i} (variant of #{origin})', picture(size, size, old[origin][1], opal), b)
                    else:
                        s.add(f'{file[:-4]} #{i}', None, b, lone=True)
                else:
                    s.add(f'{file[:-4]} #{i}', a, b, 'STAND-IN' if stand else '')
                self.shown[rel] += 1
            if stands:
                self.gap(f'{rel} tiles {span(stands)}', 'only a generic stand-in tile')
            if extra:
                self.extra(f'{rel} tiles {span(extra)}', 'added by the pack (variants)')
        for file, key in (('Headquarters.spr', 'symbols'), ('Dots.spr', 'cursor'), ('MEDMAP_VEHICLES.spr', 'symbols'),
                          ('map-traffic.spr', 'symbols')):
            s = self.section('overhead', 'Graphics/' + file)
            self.bank_frames(s, 'Graphics/' + file, Path(file).stem, key, 'game')

        rel = folder + 'landmarks.spr'
        bank = self.new_bank(rel)
        index = self.pack.path(folder + 'landmarks.tsv')
        if bank and index:
            self.claimed.add((folder + 'landmarks.tsv').lower())
            s = self.section('overhead', f'{rel}: landmark buildings (roof view) and City Plan stamps')
            done = set()
            for line in index.read_text(encoding='ascii').splitlines():
                if line.startswith('#') or not line.strip():
                    continue
                family, key, turn, first = (int(v) for v in line.split())
                joined = Image.new('RGBA', (60, 60))
                for slot in range(9):
                    tile = record_picture(bank, first + slot, npal)
                    if tile is not None:
                        joined.paste(tile, (20 * (slot % 3), 20 * (slot // 3)))
                    done.add(first + slot)
                s.add(f'landmark {family}/{key} turn {turn} roof', None, joined, lone=True)
                s.add(f'landmark {family}/{key} turn {turn} plan', None, record_picture(bank, first + 9, npal), lone=True)
                done.add(first + 9)
            for i in range(len(bank)):
                if i not in done:
                    s.add(f'landmarks #{i}', None, record_picture(bank, i, npal), lone=True)
            self.shown[rel] += len(bank)
            self.extra(rel, f'{len(bank)} landmark pictures added by the pack')
        rel = folder + 'plan-courts.tyl'
        courts = self.tiles(self.new_path(rel), 24, False)
        if courts:
            s = self.section('overhead', f'{rel}: inner City Plan tiles added by the pack')
            for i, (_, pix) in enumerate(courts):
                s.add(f'plan-courts #{i}', None, picture(24, 24, pix, npal), lone=True)
                self.shown[rel] += 1
            self.extra(rel, f'{len(courts)} inner plan tiles')

    def damage(self):
        rel = 'Graphics/Damage.dat'
        p, q = self.new_path(rel), self.old_path(rel)
        if p is None:
            if q:
                self.gap(rel, 'not in the pack: the original shows')
            return
        s = self.section('damage', f'{rel}: fire, blast and smoke overlays')
        new = catalog.read_damage(p)
        old = catalog.read_damage(q) if q else []
        npal, opal = self.new_palette('street'), self.old_palette('game')
        for i in range(max(len(new), len(old))):
            a = picture(*old[i][:2], old[i][2], opal) if i < len(old) else None
            b = picture(*new[i][:2], new[i][2], npal) if i < len(new) else None
            if s.add(f'Damage.dat overlay #{i}', a, b):
                self.shown[rel] += 1

    # -------- fonts

    def fonts(self):
        banks = [('Graphics/TextFont.spr', 'game'), ('Graphics/TooltipFont.spr', 'game')]
        banks += [(f'Graphics/Interface/800/{n}', 'book800')
                  for n in ('Font.spr', 'SP_TITLE_FONT.spr', 'SP_HEADLINE_FONT.spr', 'SP_LEADER_FONT.spr')]
        banks.append(('Graphics/Interface/640/Font.spr', 'book640'))
        ink = np.full((256, 3), 16, np.uint8)
        for rel, key in banks:
            new, old = self.new_bank(rel), self.old_bank(rel)
            if new is None:
                if old is not None:
                    self.gap(rel, 'not in the pack: the original shows')
                continue
            # One-ink banks take the colour from the text record; the others carry their own shading.
            shaded = len({v for _, px in (old or new) for v in set(px) if v}) > 3
            npal = self.new_palette(key) if shaded else ink
            opal = self.old_palette(key) if shaded else ink
            s = self.section('fonts', f'{rel} ({"own shading, page colours" if shaded else "glyph shapes in one ink"})',
                             'sample lines are set width + 1 apart, a space 4')
            name = rel.removeprefix('Graphics/').removesuffix('.spr')

            def line(bank, text, palette):
                if not bank:
                    return None
                stack, x = [], 0
                for ch in text:
                    i = ord(ch)
                    if ch == ' ' or i >= len(bank):
                        x += 4
                        continue
                    (w, _h, _x, oy, _fw, _), _pix = bank[i]
                    image = record_picture(bank, i, palette)
                    if image is not None:
                        stack.append((x, max(0, oy), image))
                    x += w + 1
                if not stack:
                    return None
                canvas = Image.new('RGBA', (x,
                                            max(b + im.height for _, b, im in stack)))
                for a, b, image in stack:
                    layer = Image.new('RGBA', canvas.size)
                    layer.paste(image, (a, b))
                    canvas.alpha_composite(layer)
                return canvas

            for n, text in enumerate(('The Quick Brown Fox Jumps Over', 'the lazy dog. 0123456789 $%&?!')):
                s.add(f'{name} sample {n + 1}', line(old, text, opal), line(new, text, npal))
            for i in range(max(len(new), len(old or []))):
                label = f'#{i}' + (f' {chr(i)}' if 32 < i < 127 else '')
                if s.add(f'{name} {label}', record_picture(old, i, opal), record_picture(new, i, npal)):
                    self.shown[rel] += 1
        folder = catalog.find(self.install, 'Graphics/Interface/640')
        unused = [p.name for p in folder.iterdir() if p.suffix.lower() == '.spr'
                  and 'font' in p.name.lower() and p.name.lower() != 'font.spr'] if folder else []
        if unused:
            self.gap('Graphics/Interface/640/' + ', '.join(sorted(unused)),
                     'no 640 copies in the pack: the port draws the 800 faces at both sizes')

    # -------- the rest, and the two coverage walks

    def other(self):
        s = self.section('other', 'Graphics/shadow.spr: the shadow under every person')
        self.bank_frames(s, 'Graphics/shadow.spr', 'shadow', 'street', 'game')
        for path in sorted(self.root.rglob('*')):
            if not path.is_file() or path.suffix.lower() not in ART_SUFFIXES:
                continue
            rel = path.relative_to(self.root).as_posix()
            if rel.lower() in self.claimed:
                continue
            s = self.section('other', f'{rel} (no special handling)')
            if path.suffix.lower() == '.spr':
                self.bank_frames(s, rel, path.stem, 'game', 'game')
            elif path.suffix.lower() in ('.bmp', '.png'):
                original = self.old_path(rel)
                s.add(rel, self.bitmap(original) if original else None, self.bitmap(self.new_path(rel)), lone=original is None)
                self.shown[rel] += 1
                if original is None:
                    self.extra(rel, 'no original file')
            else:
                self.notes.append(f'UNHANDLED pack art file (not on the sheet): {rel}')

    def originals_without_replacement(self):
        """Every picture file of the install that no pair used."""
        why = [(r'peoplesprites\d', 'low-memory variants the port never loads'),
               (r'furniture\w*2\.dat', 'low-memory variant the port never loads'),
               (r'6id\.spr', 'not loaded by the port'),
               (r'menu/(single player details|multiplayer)', 'unused front end page'),
               (r'/faces/', 'portrait file the tables never name'),
               (r'tutorials/', 'tutorial overview slide: the original shows'),
               (r'\.smk$', 'film: the pack has none, the original plays'),
               (r'/640/.*font', None)]
        found = {}
        for path in sorted(self.install.rglob('*')):
            if not path.is_file():
                continue
            rel = path.relative_to(self.install).as_posix()
            low = rel.lower()
            art = (low.startswith('graphics/') and (path.suffix.lower() in ('.spr', '.bmp', '.tyl')
                   or re.search(r'(sprites\d?|damage)\.dat$', low))) or low.endswith('.smk') \
                or (low.startswith('tutorials/') and low.endswith('.bmp'))
            if not art or low in self.used:
                continue
            reason = next((r for pattern, r in why if re.search(pattern, low)), 'no replacement in the pack')
            if reason is None:
                continue
            found.setdefault((path.parent.relative_to(self.install).as_posix(), reason), []).append(path.name)
        for (folder, reason), names in found.items():
            listed = ', '.join(names) if len(names) <= 8 else f'{len(names)} files ({", ".join(names[:4])}, ...)'
            self.gap(f'{folder}/{listed}', reason)

    def build(self):
        self.notes.append('Frames that are empty on both sides are left out. So are the numbered squares that pad '
                          'pack banks past the end of the original ones (no original, never a real picture).')
        self.menus()
        self.organiser()
        self.interface()
        self.portraits()
        self.people()
        self.vehicles()
        self.street()
        self.overhead()
        self.damage()
        self.stills()
        self.fonts()
        self.other()
        self.originals_without_replacement()
        return self


# ---------------------------------------------------------------- pages

def checker(size, cell=8):
    w, h = size
    y, x = np.indices((h, w))
    out = np.where((((x // cell) + (y // cell)) % 2 == 0)[..., None], np.array(CHECK_A, np.uint8), np.array(CHECK_B, np.uint8))
    return Image.fromarray(out.astype(np.uint8), 'RGB')


def on_checker(image, scale):
    big = image if scale == 1 else image.resize((image.width * scale, image.height * scale), Image.Resampling.NEAREST)
    out = checker(big.size)
    out.paste(big, (0, 0), big)
    return out


def text_width(text, font=FONT):
    return int(font.getlength(text)) + 1


NONE_W, NONE_H = 36, 16
SEPARATOR = 13


def plan_cell(item):
    """Size of an item's cell and where its pictures go: [(x, y, image or None, scale)], separator x or None."""
    label = item.label + (f'  [{item.tag}]' if item.tag else '')

    def size(image, scale):
        return (image.width * scale, image.height * scale) if image is not None else (NONE_W, NONE_H)

    sides = [item.new] if item.lone else [item.old, item.new]

    def side(image, x, y):
        out = [(x, y, image, 1)]
        w, h = size(image, 1)
        if image is None:
            return out, w, h
        w2, h2 = size(image, 2)
        out.append((x + w + 4, y, image, 2))
        return out, w + 4 + w2, max(h, h2)

    places, x, height, rule = [], 0, 0, None
    for n, image in enumerate(sides):
        if n:
            rule = x + SEPARATOR // 2
            x += SEPARATOR
        part, w, h = side(image, x, LABEL_H)
        places += part
        x += w
        height = max(height, h)
    if x > PAGE_W - 2 * MARGIN:
        # too wide for one row: original and new side by side at 1x, then again at 2x below
        places, y, rule, x = [], LABEL_H, None, 0
        for scale in (1, 2):
            sizes = [size(image, scale) for image in sides]
            left = sizes[0][0]
            places.append((0, y, sides[0], scale))
            if len(sides) == 2:
                places.append((left + SEPARATOR, y, sides[1], scale))
                rule = max(rule or 0, left + SEPARATOR // 2)
                x = max(x, left + SEPARATOR + sizes[1][0])
            else:
                x = max(x, left)
            y += max(h for _, h in sizes) + GAP
        height = y - LABEL_H - GAP
        rule = None
    return max(x, text_width(label)), LABEL_H + height, places, rule


def paginate(sections):
    """Flow the sections' cells into pages: [(width, height, [(kind, x, y, payload)])]."""
    pages, current, y, width = [], [], HEAD_H, PAGE_W

    def close():
        nonlocal current, y, width
        if current:
            pages.append((width, y - 2 * GAP + MARGIN, current))  # y is two gaps past the last row
        current, y, width = [], HEAD_H, PAGE_W

    for section in sections:
        if not section.items:
            continue
        rows, x = [[]], MARGIN
        for item in section.items:
            cell = plan_cell(item)
            w = cell[0] + 8
            if rows[-1] and x + w > PAGE_W - MARGIN:
                rows.append([])
                x = MARGIN
            rows[-1].append((x, item, cell))
            x += w + GAP
        head = 26 + (16 if section.note else 0)
        for n, row in enumerate(rows):
            row_h = max(cell[1] + 8 for _, _, cell in row)
            if y + (head if n == 0 else 0) + row_h + MARGIN > PAGE_H and current:
                close()
                if n:
                    current.append(('head', MARGIN, y, (section.title + ' (continued)', section.note)))
                    y += head
            if n == 0:
                current.append(('head', MARGIN, y, (section.title, section.note)))
                y += head
            for x, item, cell in row:
                current.append(('item', x, y, (item, cell)))
                width = max(width, x + cell[0] + 8 + MARGIN)
            y += row_h + GAP
        y += GAP
    close()
    return pages


def draw_page(page, title):
    width, height, entries = page
    out = Image.new('RGB', (width, height), PAGE_BG)
    d = ImageDraw.Draw(out)
    d.text((MARGIN, 5), title, fill=INK, font=FONT_BIG)
    for kind, x, y, payload in entries:
        if kind == 'head':
            section, note = payload
            d.line([(MARGIN, y + 2), (width - MARGIN, y + 2)], fill=DIM)
            d.text((x, y + 5), section, fill=INK, font=FONT_BIG)
            if note:
                d.text((x, y + 27), note, fill=DIM, font=FONT)
            continue
        item, (w, h, places, rule) = payload
        d.rectangle([x, y, x + w + 7, y + h + 7], fill=CELL_BG)
        label = item.label + (f'  [{item.tag}]' if item.tag else '')
        d.text((x + 4, y + 2), label, fill=WARN if item.tag else INK, font=FONT)
        for px, py, image, scale in places:
            left, top = x + 4 + px, y + 4 + py
            if image is None:
                d.rectangle([left, top, left + NONE_W - 1, top + NONE_H - 1], outline=DIM)
                d.text((left + 4, top + 1), 'none', fill=DIM, font=FONT)
            else:
                out.paste(on_checker(image, scale), (left, top))
        if rule is not None:
            d.line([(x + 4 + rule, y + 4 + LABEL_H), (x + 4 + rule, y + h + 3)], fill=RULE, width=1)
    return out


def write_pages(sheet, out):
    result = {}
    for number, (key, title) in enumerate(GROUPS, 1):
        sections = [s for s in sheet.sections if s.group == key]
        pages = paginate(sections)
        items = sum(len(s.items) for s in sections)
        names = []
        for n, page in enumerate(pages, 1):
            name = f'{number:02}-{key}-{n:03}.png'
            draw_page(page, f'{title} - page {n} of {len(pages)} - left of the yellow line: original, right: new; 1x then 2x'
                      ).save(out / name, compress_level=6)
            names.append((name, sorted({p[0] for k, _, _, p in page[2] if k == 'head'})))
        result[key] = (items, names)
        print(f'{title}: {items} items, {len(pages)} pages', flush=True)
    return result


def write_index(sheet, pages, out, commit, manifest):
    esc = html.escape
    parts = ['<!doctype html><html lang="en"><meta charset="utf-8"><title>Art sheet ', esc(commit), '</title>',
             '<style>body{font:15px/1.45 system-ui,Segoe UI,sans-serif;background:#2a2a2e;color:#eee;max-width:1100px;'
             'margin:auto;padding:20px}a{color:#9cc4ff}table{border-collapse:collapse}td,th{border-bottom:1px solid #444;'
             'padding:3px 10px;text-align:left;vertical-align:top}.small{color:#bbb;font-size:13px}</style>',
             f'<h1>Every picture of the art pack beside the original - build {esc(commit)}</h1>',
             '<p><b>Private: these pages show the original game\'s art. Do not share or commit them.</b></p>',
             '<p>Each item: original at 1x and 2x, a yellow line, then the new picture at 1x and 2x. A checkerboard means '
             'see-through. <b>STAND-IN</b> marks a generic placeholder. ']
    overview = out.parent / '00-start-here.png'
    parts.append(f'<a href="../{overview.name}">One-page overview</a>.</p>')
    parts.append('<h2>Contents</h2><table><tr><th>Group</th><th>Items</th><th>Pages</th></tr>')
    for key, title in GROUPS:
        items, names = pages[key]
        links = ' '.join(f'<a href="{esc(n)}" title="{esc("; ".join(t))}">{i}</a>' for i, (n, t) in enumerate(names, 1))
        parts.append(f'<tr><td><a href="#{key}">{esc(title)}</a></td><td>{items}</td><td>{links or "none"}</td></tr>')
    parts.append(f'<tr><th>Total</th><th>{sum(i for i, _ in pages.values())}</th>'
                 f'<th>{sum(len(n) for _, n in pages.values())} pages</th></tr></table>')
    parts.append('<p><a href="#gaps">Not replaced yet</a> | <a href="#extras">No original counterpart</a> | '
                 '<a href="#files">Pack files</a></p>')
    if sheet.notes:
        parts.append('<h2>Notes</h2><ul>' + ''.join(f'<li>{esc(n)}</li>' for n in sheet.notes) + '</ul>')
    for key, title in GROUPS:
        _, names = pages[key]
        if not names:
            continue
        parts.append(f'<h2 id="{key}">{esc(title)}</h2><ul>')
        for name, sections in names:
            parts.append(f'<li><a href="{esc(name)}">{esc(name)}</a> <span class="small">{esc("; ".join(sections))}</span></li>')
        parts.append('</ul>')

    def table(anchor, heading, rows):
        parts.append(f'<h2 id="{anchor}">{heading} ({len(rows)} entries)</h2><table><tr><th>What</th><th>Why</th></tr>')
        parts.extend(f'<tr><td>{esc(a)}</td><td>{esc(b)}</td></tr>' for a, b in rows)
        parts.append('</table>')

    table('gaps', 'Art the pack does not replace yet', sheet.gaps)
    table('extras', 'Pack art with no original counterpart', sheet.extras)
    files = sorted(p.relative_to(sheet.root).as_posix() for p in sheet.root.rglob('*') if p.is_file())
    art = [f for f in files if Path(f).suffix.lower() in ART_SUFFIXES or f.lower() in sheet.claimed
           and Path(f).suffix.lower() == '.dat']
    rest = Counter(Path(f).suffix.lower() or '(none)' for f in files if f not in art)
    parts.append(f'<h2 id="files">Pack files</h2><p>Manifest: {esc(str(manifest.get("id", "?")))}, categories '
                 f'{esc(", ".join(map(str, manifest.get("categories", []))))}. {len(files)} files: {len(art)} picture files '
                 f'listed below; the rest (sound, music, palettes, tables, text) are '
                 f'{esc(", ".join(f"{n} {k}" for k, n in sorted(rest.items())))}.</p>'
                 '<table><tr><th>Picture file</th><th>Pictures used</th></tr>')
    parts.extend(f'<tr><td>{esc(f)}</td><td>{sheet.shown.get(f, 0)}</td></tr>' for f in art)
    parts.append('</table></html>')
    (out / 'index.html').write_text(''.join(parts), encoding='utf-8')
    return art


# ---------------------------------------------------------------- overview

def representative(sections, count):
    """A few pairs spread over a group: over its sections, and over the fuller pictures inside each."""
    def fullness(i):
        return int((np.asarray(i.new.getchannel('A')) > 0).sum())

    pools = []
    for s in sections:
        pairs = [i for i in s.items if not i.tag and visible(i.old) and visible(i.new)]
        if len(pairs) > 8:  # drop the nearly blank half; pictures of equal size all stay
            middle = sorted(map(fullness, pairs))[len(pairs) // 2]
            pairs = [i for i in pairs if fullness(i) >= middle]
        if pairs:
            pools.append(pairs)
    if not pools:
        pools = [[i for i in s.items if visible(i.new)] for s in sections]
        pools = [p for p in pools if p]
    if not pools:
        return []
    if len(pools) >= count:
        pools = [pools[k * len(pools) // count] for k in range(count)]
    # deal the places round the pools, then spread each pool's share over its length
    share = [0] * len(pools)
    for n in range(min(count, sum(len(p) for p in pools))):
        k = n % len(pools)
        while share[k] >= len(pools[k]):
            k = (k + 1) % len(pools)
        share[k] += 1
    return [pool[(2 * k + 1) * len(pool) // (2 * n)] for pool, n in zip(pools, share) for k in range(n)]


def thumbnail(image, box_w, box_h):
    if image is None:
        out = Image.new('RGB', (NONE_W, NONE_H), CELL_BG)
        ImageDraw.Draw(out).text((4, 1), 'none', fill=DIM, font=FONT)
        return out
    scale = min(box_w / image.width, box_h / image.height)
    if scale >= 2:
        return on_checker(image, min(int(scale), 4))
    if scale >= 1:
        return on_checker(image, 1)
    size = (max(1, round(image.width * scale)), max(1, round(image.height * scale)))
    small = image.resize(size, Image.Resampling.LANCZOS)
    out = checker(size)
    out.paste(small, (0, 0), small)
    return out


def write_overview(sheet, path, commit):
    rows = []
    for key, title in GROUPS:
        sections = [s for s in sheet.sections if s.group == key]
        if key == 'portraits':  # whole faces say more than single layers
            sections = [s for s in sections if 'omposed' in s.title] or sections
        large = key in ('menus', 'backgrounds', 'stills')
        items = representative(sections, 4 if large else 8)
        if not items:
            continue
        box = (280, 210) if large else (130, 120)
        cells = []
        for item in items:
            a, b = thumbnail(item.old, *box), thumbnail(item.new, *box)
            cells.append((item.label, a, b, max(a.width + b.width + SEPARATOR, 40), max(a.height, b.height)))
        lines, x = [[]], 0
        for cell in cells:
            if lines[-1] and x + cell[3] + 12 > PAGE_W - 2 * MARGIN:
                lines.append([])
                x = 0
            lines[-1].append(cell)
            x += cell[3] + 12
        rows.append((title, lines))
    height = 50 + sum(30 + sum(max(c[4] for c in line) + LABEL_H + 14 for line in lines) for _, lines in rows) + MARGIN
    out = Image.new('RGB', (PAGE_W, height), PAGE_BG)
    d = ImageDraw.Draw(out)
    d.text((MARGIN, 12), f'Build {commit}: a few pictures of every group. In each pair: original on the left of the yellow '
                         'line, new on the right. Full pages: see index.html.', fill=INK, font=FONT_BIG)
    y = 50
    for title, lines in rows:
        d.line([(MARGIN, y), (PAGE_W - MARGIN, y)], fill=DIM)
        d.text((MARGIN, y + 5), title, fill=INK, font=FONT_BIG)
        y += 30
        for line in lines:
            x, h = MARGIN, max(c[4] for c in line)
            for label, a, b, w, _ in line:
                room = max(w, 40)
                text = label
                while text and text_width(text) > room:
                    text = text[:-1]
                d.text((x, y), text, fill=DIM, font=FONT)
                out.paste(a, (x, y + LABEL_H))
                d.line([(x + a.width + 6, y + LABEL_H), (x + a.width + 6, y + LABEL_H + h - 1)], fill=RULE, width=1)
                out.paste(b, (x + a.width + SEPARATOR, y + LABEL_H))
                x += w + 12
            y += h + LABEL_H + 14
    out.save(path, compress_level=6)


# ---------------------------------------------------------------- main

def read_manifest(path):
    """The id and categories lines. Not a TOML parse: credit text with quotes makes some manifests invalid TOML."""
    text = path.read_text(encoding='utf-8', errors='replace')
    name = re.search(r'(?m)^id\s*=\s*"([^"]*)"', text)
    listed = re.search(r'(?m)^categories\s*=\s*\[([^\]]*)\]', text)
    return {'id': name.group(1) if name else '?',
            'categories': re.findall(r'"([^"]*)"', listed.group(1)) if listed else []}


def inside_repository(path):
    path = Path(path).resolve()
    return any((p / '.git').exists() for p in (path, *path.parents))


def generate(pack, root, install, commit):
    pack, root, install = Path(pack).resolve(), Path(root).resolve(), Path(install).resolve()
    out = root / commit
    if inside_repository(out):
        raise SystemExit('The sheet shows the original art: choose a folder outside every git work tree.')
    for source in (pack, install):
        if out == source or source in out.parents:
            raise SystemExit('Keep the sheet outside the pack and the install.')
    if not (pack / 'manifest.toml').is_file():
        raise SystemExit(f'{pack} has no manifest.toml: not an art pack')
    if not (install / 'Graphics').is_dir() and catalog.find(install, 'Graphics') is None:
        raise SystemExit(f'{install} has no Graphics folder: not a game copy')
    manifest = read_manifest(pack / 'manifest.toml')
    out.mkdir(parents=True, exist_ok=True)
    for old in out.glob('[0-9][0-9]-*.png'):
        old.unlink()
    sheet = Sheet(pack, install).build()
    pages = write_pages(sheet, out)
    write_overview(sheet, root / '00-start-here.png', commit)
    write_index(sheet, pages, out, commit, manifest)
    print(out / 'index.html')
    return sheet, pages


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('pack', type=Path)
    parser.add_argument('output', type=Path, help='private folder outside every repository')
    parser.add_argument('--install', type=Path, default=os.environ.get('OPENGOC_GAME_DIR'))
    parser.add_argument('--commit', help='name of the build (default: the folder holding the pack)')
    args = parser.parse_args()
    if args.install is None:
        parser.error('give --install or set OPENGOC_GAME_DIR to a private copy of the game')
    commit = args.commit or args.pack.resolve().parent.name
    generate(args.pack, args.output, args.install, commit)


if __name__ == '__main__':
    main()
