#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Private, browsable catalogue of the art pack: every picture group the game uses, as the pack replaces it.

    python tools/art_catalog.py <pack> <private-output-folder> [--install <game dir>]

Writes index.html, one page per area and an images/ (and sounds/) folder. The pictures and sounds are the
pack's own: nothing from the install is drawn or copied. The install (`--install`, else OPENGOC_GAME_DIR) is only
asked which files exist and how many frames its banks hold, so a group the pack does not cover can be marked
"no replacement yet". Descriptions come from the documents (docs/status/art-categories.md, art-audit.md,
sound-inventory.md, docs/design/asset-*.md); a group they do not describe says "not documented".

Keep the output private and outside the repository: it holds pack pictures and sounds.
"""
import argparse
import html
import io
import json
import os
import re
import shutil
import struct
import sys
import wave
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT / 'tools') not in sys.path:  # the tools' own modules, also under python -I
    sys.path.insert(0, str(ROOT / 'tools'))
CATEGORIES = ROOT / 'docs/status/art-categories.md'
SOUNDS_DOC = ROOT / 'docs/status/sound-inventory.md'

AREAS = [
    ('organiser', 'Organiser book'),
    ('menu', 'Main menu and full screens'),
    ('windows', 'Window controls and toolbar'),
    ('cursors', 'Cursors'),
    ('plan', 'Plan map (overhead blocks)'),
    ('rooftop', 'Rooftop / overhead view'),
    ('pieces', 'Street pieces (houses, shops, ground)'),
    ('street', 'Street objects and effects'),
    ('people', 'People'),
    ('motors', 'Cars, trams and trains'),
    ('portraits', 'Portraits'),
    ('fonts', 'Fonts'),
    ('slides', 'Overview slides (lessons)'),
    ('sounds', 'Sounds and music'),
    ('video', 'Video'),
    ('unused', 'Not loaded by OpenGOC'),
]
AREA_NAMES = dict(AREAS)

SAMPLE = 24          # frames in a group's strip; more go to a contact sheet
STRIP_W = 940        # strip width in pixels
BG = (38, 38, 42)

# What the test build turns on (tools/art_review.py FLAGS and TABS).
ON = ' (option of tools/make_art_pack.py; on in the test build, tools/art_review.py FLAGS)'
KIT_FLAG = {k: v + ON for k, v in {
    'ui': '--ui-pngs', 'portrait': '--portrait-pngs', 'people': '--people-pngs', 'vehicle': '--vehicle-pngs',
    'building': '--building-pngs', 'overhead': '--overhead-pngs', 'damage': '--damage-pngs',
    'cursor': '--cursor-pngs', 'sound': '--sound'}.items()}
TOOLS = {
    'ui': 'tools/ui_art/render.py (interface kit: kit.py, pieces.py, catalog.py; Blender studio inserts via '
          'tools/ui_art/enamel.py and tools/blender/office; Krita sheets in tools/ui_art/painted, see PROVENANCE.md), '
          'packed by tools/ui_art/convert.py',
    'type': 'tools/ui_art/window_type.py, press_type.py and typecase.py (packed by tools/ui_art/convert.py)',
    'cursor': 'tools/blender/loading/render.py (Blender) and tools/ui_art/cursors.py, packed by tools/ui_art/cursor_convert.py',
    'overhead': 'tools/blender/buildings/overhead.py (Blender), packed by tools/blender/buildings/overhead_convert.py',
    'symbols': 'tools/blender/vehicles/map_symbols.py (top-down vehicle renders and drawn enamel pins)',
    'landmarks': 'tools/blender/buildings/overhead.py, packed by tools/blender/buildings/landmark_convert.py',
    'building': 'tools/blender/buildings/render.py (Blender street modules), packed by tools/blender/buildings/convert.py',
    'damage': 'tools/blender/buildings/render.py --damage, packed by tools/blender/buildings/damage_convert.py',
    'people': 'tools/blender/people/render.py, chalk_pose.py and blood.py (Blender), packed by tools/blender/people/convert.py',
    'vehicle': 'tools/blender/vehicles/render.py (Blender; furniture.py, flock.py), packed by tools/blender/vehicles/convert.py',
    'portrait': 'tools/blender/portraits/render.py (Blender modular heads), packed by tools/blender/portraits/convert.py',
    'placeholder': 'tools/make_art_pack.py / tools/make_placeholder_pack.py (generated stand-in)',
    'sound': 'tools/sound_samples/bank.py and effects.py (synthesized in code; recordings in tools/sound_samples/third_party)',
    'music': 'tools/sound_samples/rag.py and songbook.py (composed and synthesized in code, encoded with FFmpeg)',
}
TAB_OPTIONS = {
    (0, 1): ('--tailored-trio B', 'tools/ui_art/tailors.py'),
    (0, 2): ('--tailored-accountant A', 'tools/ui_art/accountant.py'),
    (0, 3): ('--tailored-counsel P1', 'tools/ui_art/scales.py'),
    (0, 4): ('--tailored-rivals P1', 'tools/ui_art/truce.py'),
    (2, 1): ('--tailored-newspaper B', 'tools/ui_art/extra.py'),
    (2, 2): ('--tailored-stats A', 'tools/ui_art/stats.py'),
    (2, 3): ('--tailored-map', 'tools/ui_art/convert.py (map_tab)'),
    (2, 4): ('--tailored-options A', 'tools/ui_art/strongbox.py'),
}


# ---------------------------------------------------------------- readers

def read_jasc(path):
    words = Path(path).read_text(encoding='latin-1').split()
    n = int(words[2])
    v = np.array([int(x) for x in words[3:3 + 3 * n]], dtype=np.uint8).reshape(n, 3)
    out = np.zeros((256, 3), np.uint8)
    out[:n] = v
    return out


def bmp_palette(path):
    with Image.open(path) as im:
        p = im.getpalette() or []
    p = (p + [0] * 768)[:768]
    return np.array(p, dtype=np.uint8).reshape(256, 3)


def read_spr(path):
    """docs/formats/spr.md: u32 count; count x {i16 w, h, x, y, fw, fh; u32 offset}; 8-bit pixels."""
    d = Path(path).read_bytes()
    n = struct.unpack_from('<I', d)[0]
    out = []
    for i in range(n):
        w, h, x, y, fw, fh, off = struct.unpack_from('<6hI', d, 4 + 16 * i)
        w, h = max(w, 0), max(h, 0)
        out.append((w, h, d[off:off + w * h]))
    return out


def spr_count(path):
    try:
        return struct.unpack_from('<I', Path(path).read_bytes()[:4])[0]
    except (OSError, struct.error):
        return None


def read_tiles(path, size, counted):
    d = Path(path).read_bytes()
    n = size * size
    if counted:
        count = struct.unpack_from('<I', d)[0]
        d = d[4:4 + count * n]
    return [(size, size, d[i:i + n]) for i in range(0, len(d) - n + 1, n)]


def read_locations(path):
    d = Path(path).read_bytes()
    return [(32, 32, d[i:i + 1024]) for i in range(0, len(d) - 0x403, 0x404)]


def read_damage(path):
    """docs/formats/locations.md Damage.dat: skip the scripts, return the overlay sprites (all banks in order)."""
    d = Path(path).read_bytes()
    p = 0
    def take(fmt):
        nonlocal p
        v = struct.unpack_from(fmt, d, p)
        p += struct.calcsize(fmt)
        return v
    (n,) = take('<I')
    for _ in range(n):
        (m,) = take('<H')
        for _ in range(m):
            (k,) = take('<B')
            p += 4 * k + 2 * k + 2 * k + 1
        p += 2
    (banks,) = take('<B')
    out = []
    for _ in range(banks):
        (q,) = take('<B')
        for _ in range(q):
            w, h, x, y, fw, fh, extra = take('<6hI')
            w, h = max(w, 0), max(h, 0)
            out.append((w, h, d[p:p + w * h]))
            p += w * h
    return out


def read_cutouts(path):
    """Desk cutouts (docs/design/asset-pack-format.md): complete RGBA pictures concatenated
    top down at the sizes of tools/ui_art/layout.py, or the older single row of five or
    seven 208-square pictures."""
    raw = Path(path).read_bytes()
    from ui_art import layout
    # Earlier fitted sheets used smaller crops. Keep them readable in pack reviews.
    old_clutter = [(448, 456), (704, 536), (192, 192), (132, 192),
                   (268, 336), (500, 472), (332, 388)]
    old_extras = [(194, 268), (198, 198), (192, 198), (184, 184), (160, 170)]
    for sizes in (layout.DESK_PROPS, layout.DESK_CLUTTER, layout.DESK_EXTRAS, old_clutter, old_extras):
        if sum(w * h * 4 for w, h, *_ in sizes) == len(raw):
            out, at = [], 0
            for w, h, *_ in sizes:
                out.append(Image.frombytes('RGBA', (w, h), raw[at:at + w * h * 4]))
                at += w * h * 4
            return out
    for count in (5, 7):
        if len(raw) == count * 208 * 208 * 4:
            im = Image.frombytes('RGBA', (208 * count, 208), raw)
            return [im.crop((i * 208, 0, (i + 1) * 208, 208)) for i in range(count)]
    return []


def bank_count(kind, path):
    """Frame count of an install file, read from its header (no pixels)."""
    try:
        if kind == 'spr':
            return spr_count(path)
        size = os.path.getsize(path)
        if kind == 'loc':
            return size // 0x404
        if kind[0] == 'tyl':
            return size // (kind[1] ** 2)
        if kind[0] == 'tylc':
            return struct.unpack_from('<I', Path(path).read_bytes()[:4])[0]
    except (OSError, struct.error):
        return None
    return None


def find(root, rel):
    """Case-insensitive lookup of a game-relative path (the game's own lookup is case-insensitive)."""
    if root is None:
        return None
    p = Path(root)
    for part in rel.replace('\\', '/').split('/'):
        if not p.is_dir():
            return None
        exact = p / part
        if exact.exists():
            p = exact
            continue
        low = part.lower()
        hit = [c for c in p.iterdir() if c.name.lower() == low]
        if not hit:
            return None
        p = hit[0]
    return p


# ---------------------------------------------------------------- pictures

class Pack:
    def __init__(self, root):
        self.root = Path(root)
        self.cache = {}
        self.palettes = {}

    def path(self, rel):
        return find(self.root, rel)

    def palette(self, key):
        if key in self.palettes:
            return self.palettes[key]
        g = 'Graphics/'
        files = {'game': g + 'game.pal', 'cursor': g + 'cursor.pal', 'symbols': g + 'map-symbols.pal',
                 'map': g + 'Map Graphics/map.pal', 'street': g + 'Map Graphics/street.pal',
                 'portraits': g + 'Portraits/portraits.pal'}
        pal = None
        if key in files and self.path(files[key]):
            pal = read_jasc(self.path(files[key]))
        elif key in ('book800', 'book640') and self.path(f'{g}Interface/{key[4:]}/Newspaper.bmp'):
            pal = bmp_palette(self.path(f'{g}Interface/{key[4:]}/Newspaper.bmp'))
        elif key == 'menu' and self.path(g + 'Menu/Main Menu.bmp'):
            pal = bmp_palette(self.path(g + 'Menu/Main Menu.bmp'))
        if pal is None:
            # the game uses game.pal when a pack palette is missing
            pal = read_jasc(self.path(files['game'])) if key != 'game' and self.path(files['game']) else np.zeros((256, 3), np.uint8)
        self.palettes[key] = pal
        return pal

    def frames(self, rel, kind):
        key = (rel, str(kind))
        if key in self.cache:
            return self.cache[key]
        p = self.path(rel)
        out = None
        if p is not None:
            if kind == 'spr':
                out = read_spr(p)
            elif kind == 'loc':
                out = read_locations(p)
            elif kind == 'damage':
                out = read_damage(p)
            elif kind[0] in ('tyl', 'tylc'):
                out = read_tiles(p, kind[1], kind[0] == 'tylc')
            elif kind == 'bmp':
                with Image.open(p) as im:
                    out = [im.convert('RGBA')]
            elif kind == 'props':
                out = read_cutouts(p)
        self.cache[key] = out
        return out

    def image(self, frame, pal_key):
        if isinstance(frame, Image.Image):
            return frame
        w, h, pix = frame
        if w == 0 or h == 0 or len(pix) < w * h:
            return None
        pal = self.palette(pal_key)
        idx = np.frombuffer(pix[:w * h], np.uint8).reshape(h, w)
        rgba = np.zeros((h, w, 4), np.uint8)
        rgba[..., :3] = pal[idx]
        rgba[..., 3] = np.where(idx == 0, 0, 255)
        return Image.fromarray(rgba, 'RGBA')


def fit(im, max_w, max_h, tiny=40):
    w, h = im.size
    if max(w, h) <= 8:
        return im.resize((w * 4, h * 4), Image.NEAREST)
    if max(w, h) <= tiny:
        return im.resize((w * 2, h * 2), Image.NEAREST)
    s = min(1.0, max_w / w, max_h / h)
    if s < 1:
        return im.resize((max(1, round(w * s)), max(1, round(h * s))), Image.LANCZOS)
    return im


FONT = ImageFont.load_default()


def compose(items, width, max_w, max_h, bg, label=True, label_every=1):
    """items: [(index label, RGBA image)] laid out in rows; returns an RGB picture."""
    pad, lab = 6, (12 if label else 0)
    places, x, y, row_h = [], pad, pad, 0
    for n, (name, im) in enumerate(items):
        im = fit(im, max_w, max_h)
        w, h = im.size
        cell_w = max(w, int(FONT.getlength(str(name))) + 2 if label and n % label_every == 0 else 1)
        if x > pad and x + cell_w > width - pad:
            x, y, row_h = pad, y + row_h + lab + pad, 0
        places.append((x, y, name, im, label and n % label_every == 0))
        x += cell_w + pad
        row_h = max(row_h, h)
    total_h = y + row_h + lab + pad
    used_w = min(width, max((p[0] + max(p[3].size[0], int(FONT.getlength(str(p[2]))) + 2) for p in places), default=pad) + pad)
    out = Image.new('RGB', (used_w, max(total_h, 20)), bg)
    d = ImageDraw.Draw(out)
    ink = (20, 20, 20) if sum(bg) > 400 else (170, 170, 175)
    for x, y, name, im, show in places:
        out.paste(im, (x, y), im)
        if show:
            d.text((x, y + im.size[1] + 1), str(name), fill=ink, font=FONT)
    return out


def save_picture(im, path_stem):
    """PNG for small pixel art, JPEG when the PNG would be large (photographic renders)."""
    buf = io.BytesIO()
    im.save(buf, 'PNG', optimize=True)
    if buf.tell() <= 90_000:
        path = path_stem.with_suffix('.png')
        path.write_bytes(buf.getvalue())
        return path
    path = path_stem.with_suffix('.jpg')
    im.save(path, 'JPEG', quality=84, optimize=True)
    return path


# ---------------------------------------------------------------- documents

def md_rows(path):
    """Rows of every table: dicts of the header cells plus the h2 / h3 they sit under."""
    rows, h2, h3, header = [], None, None, None
    for line in Path(path).read_text(encoding='utf-8').splitlines():
        if line.startswith('## '):
            h2, h3, header = line[3:].strip(), None, None
        elif line.startswith('### '):
            h3, header = line[4:].strip(), None
        elif line.startswith('|'):
            cells = [c.strip() for c in line.strip().strip('|').split('|')]
            if header is None:
                header = cells
            elif not set(''.join(cells)) <= set('-: '):
                row = {k: v.replace('`', '').strip() for k, v in zip(header, cells)}
                row.update(h2=h2, h3=h3)
                rows.append(row)
        else:
            header = None
    return rows


def frames_of(spec):
    """'0-2,9' -> [0, 1, 2, 9]; '-' -> []; 'All' -> None."""
    spec = spec.strip()
    if spec in ('-', '—', ''):
        return []
    if spec.lower() == 'all':
        return None
    out = []
    for part in spec.split(','):
        part = part.strip()
        m = re.fullmatch(r'(\d+)\s*[-–]\s*(\d+)', part)
        if m:
            out += range(int(m.group(1)), int(m.group(2)) + 1)
        elif part.isdigit():
            out.append(int(part))
    return out


def plain(text):
    return re.sub(r'\[([^\]]+)\]\([^)]*\)', r'\1', text).replace('**', '')


# ---------------------------------------------------------------- groups

class Group:
    def __init__(self, area, title, files, frames_label, frames=None, **kw):
        self.area = area
        self.title = title                  # heading the group sits under
        self.files = files                  # [(pack path, kind, palette key, frames list or None, install path)]
        self.frames_label = frames_label
        self.frames = frames
        self.depiction = kw.get('depiction', 'not documented')
        self.where = kw.get('where', 'not documented')
        self.original_style = kw.get('original_style', '')
        self.full_pack = kw.get('full_pack', '')
        self.gap = kw.get('gap', '')
        self.method = kw.get('method', '')
        self.tool = kw.get('tool', '')
        self.option = kw.get('option', '')
        self.source = kw.get('source', 'docs/status/art-categories.md')
        self.bg = kw.get('bg', BG)
        self.status = None                  # 'replaced', 'partly', 'not', 'addition', 'unused'
        self.notes = []
        self.audio = kw.get('audio', [])    # [(label, pcm bytes or file path)]
        self.extra = kw.get('extra', '')
        self.anchor = ''
        self.types = None                   # vehicle / furniture types (VehicleAndStreetFurnitureSprites rows)
        self.file_no = None                 # organiser file number (tools/ui_art/layout.py)
        self.strip = self.sheet = None
        self.count = 0
        self.sampled = False
        self.audio_files = []


def tool_for(area, rel, full_pack):
    fp = full_pack.lower()
    base = Path(rel).name.lower()
    if 'install only' in fp:
        return '', '', 'none (install only)'
    if fp.startswith('stand-in'):
        return TOOLS['placeholder'], 'default (no option needed)', 'Generated stand-in'
    if area == 'fonts':
        return TOOLS['type'], KIT_FLAG['ui'], ''
    if area == 'cursors' or base == 'dots.spr':
        return TOOLS['cursor'], KIT_FLAG['cursor'], ''
    if base in ('headquarters.spr', 'medmap_vehicles.spr', 'map-traffic.spr'):
        return TOOLS['symbols'], KIT_FLAG['overhead'], ''
    if base.endswith('.tyl') and base != 'locations.tyl':
        return TOOLS['overhead'], KIT_FLAG['overhead'], ''
    if base == 'landmarks.spr':
        return TOOLS['landmarks'], KIT_FLAG['overhead'], ''
    if base == 'locations.tyl':
        return TOOLS['building'] + '; damaged and burnt cuts by ' + TOOLS['damage'], KIT_FLAG['building'] + ' and ' + KIT_FLAG['damage'], ''
    if base == 'damage.dat':
        return TOOLS['damage'], KIT_FLAG['damage'], ''
    if area == 'people' or base == 'shadow.spr':
        return TOOLS['people'], KIT_FLAG['people'], ''
    if area in ('motors', 'street') and 'vehicle' in base:
        return TOOLS['vehicle'], KIT_FLAG['vehicle'], ''
    if area == 'portraits':
        return TOOLS['portrait'], KIT_FLAG['portrait'], ''
    parts = ['tools/ui_art/render.py, packed by tools/ui_art/convert.py']
    if 'drawn kit' in fp or 'drawing' in fp:
        parts.append('code-drawn pieces: tools/ui_art/kit.py, pieces.py, catalog.py')
    if 'krita' in fp:
        parts.append('Krita sheets: tools/ui_art/painted (see PROVENANCE.md)')
    if 'blender' in fp or 'render' in fp:
        parts.append('Blender studio renders: tools/ui_art/enamel.py with tools/blender/office and tools/blender/portraits')
    return '; '.join(parts), KIT_FLAG['ui'], ''


def method_of(full_pack):
    if not full_pack:
        return 'not documented'
    head, _, rest = full_pack.partition('·')
    words = {'Blender': 'Blender render', 'Blender relief': 'Blender relief (shallow studio model on a kit button)',
             'Krita': 'Krita painting', 'Drawn kit': 'drawn kit (code-drawn papers, marks and masks)',
             'Drawn type': 'drawn type (generated glyphs)', 'Render + drawing': 'Blender render plus a drawn layer',
             'Stand-in': 'generic stand-in (placeholder, not finished art)', 'Install only': 'none'}
    parts = [words.get(p.strip(), p.strip()) for p in head.split('+')]
    return ' + '.join(parts) + (f' — {rest.strip()}' if rest.strip() else '')


def categories_groups(install):
    rows = md_rows(CATEGORIES)
    groups = []
    g = 'Graphics/'
    for r in rows:
        h2, h3 = r['h2'], r['h3']
        spec = r.get('Frames') or r.get('File') or r.get('File IDs') or r.get('Slide') or r.get('Type') or ''
        info = dict(depiction=plain(r.get('Depiction', 'not documented')), where=plain(r.get('Where', 'not documented')),
                    original_style=r.get('Original', ''), full_pack=plain(r.get('Full pack', '')), gap=r.get('Gap', ''))
        files, area, label, frames = [], None, spec, None
        if h2 == 'Front end':
            if h3 == 'Menu backgrounds':
                area, files = 'menu', [(g + spec, 'bmp', None, None, g + spec)]
            elif h3 in ('Menu/Menu Buttons.spr', 'Menu/Flags.spr'):
                area, frames = 'menu', frames_of(spec)
                files = [(g + h3, 'spr', 'menu', frames, g + h3)]
        elif h2 == 'Full screens, portraits and lessons':
            if h3 == 'Transitions':
                area = 'menu'
                files = [(g + f.strip(), 'bmp', None, None, g + f.strip()) for f in spec.split(',')]
            elif h3 == 'Book backgrounds':
                area = 'organiser'
                if 'and 640' in spec:
                    files = [(g + f'Interface/{res}/Newspaper.bmp', 'bmp', None, None, g + f'Interface/{res}/Newspaper.bmp') for res in ('800', '640')]
                else:
                    files = [(g + spec, 'bmp', None, None, g + spec)]
            elif h3.startswith('Portrait sets'):
                area = 'portraits'
                ids = frames_of(spec)
                files = [('portraits', 'portraits', 'portraits', ids, None)]
                label = f'file IDs {spec}'
            elif h3.startswith('Overview slides'):
                area = 'slides'
                files = [(None, 'bmp', None, frames_of(spec), 'Tutorials/BMP')]
                label = f'slides {spec}'
        elif h2 == 'Type':
            area, frames = 'fonts', frames_of(spec)
            files = [(g + h3, 'spr', 'game', frames, g + h3)]
        elif h2 == 'Window controls':
            frames = frames_of(spec)
            pointer = h3 == 'Sprites.spr' and frames and frames[0] >= 8
            area = 'cursors' if pointer else 'windows'
            files = [(g + h3, 'spr', 'cursor' if pointer else 'game', frames, g + h3)]
        elif h2 == 'Organiser':
            name = h3.split('·', 1)[1].strip()
            a, _, b = spec.partition('/')
            f800, f640 = frames_of(a), frames_of(b if b else a)
            area, frames = 'organiser', f800
            files = [(g + f'Interface/800/{name}', 'spr', 'book800', f800, g + f'Interface/800/{name}'),
                     (g + f'Interface/640/{name}', 'spr', 'book640', f640, g + f'Interface/640/{name}')]
            label = spec.replace(' / ', ' (800) / ') + (' (640)' if b else ' (both sizes)')
            info['file_no'] = int(h3.split('·')[0])
        elif h2 == 'Overhead maps':
            frames = frames_of(spec)
            kinds = {'Map Graphics/maptiles.tyl': (('tyl', 32), 'map', 'plan'),
                     'Map Graphics/EcoOverlay.tyl': (('tyl', 32), 'map', 'plan'),
                     'Map Graphics/lowborders.tyl': (('tylc', 32), 'map', 'plan'),
                     'Map Graphics/mediumroofs.tyl': (('tyl', 20), 'map', 'rooftop'),
                     'Map Graphics/medborders.tyl': (('tylc', 20), 'map', 'rooftop'),
                     'Headquarters.spr': ('spr', 'symbols', 'plan'), 'Dots.spr': ('spr', 'cursor', 'plan'),
                     'MEDMAP_VEHICLES.spr': ('spr', 'symbols', 'rooftop')}
            kind, pal, area = kinds[h3]
            files = [(g + h3, kind, pal, frames, g + h3)]
        elif h2 == 'Street':
            frames = frames_of(spec) if h3 != 'VehicleAndStreetFurnitureSprites.dat' else None
            if h3 == 'Map Graphics/locations.tyl':
                area, files = 'pieces', [(g + h3, 'loc', 'street', frames, g + h3)]
            elif h3 == 'Damage.dat':
                area, files = 'street', [(g + h3, 'damage', 'street', frames, g + h3)]
            elif h3 == 'shadow.spr':
                area, files = 'street', [(g + h3, 'spr', 'street', frames, g + h3)]
            elif h3 == 'PeopleSprites.dat':
                area, files = 'people', [(g + 'PlaceholderPeople.spr', 'spr', 'street', None, g + h3)]
                label = 'all (pack bank PlaceholderPeople.spr, pose blocks in Graphics/people-poses.txt)'
            elif h3 == 'VehicleAndStreetFurnitureSprites.dat':
                types = frames_of(spec)
                motors = set(types) & {6, 7, 8, 9, 13, 14, 15, 16, 17, 18}
                area = 'motors' if motors and len(motors) == len(types) else 'street'
                files = [(g + 'PlaceholderVehicles.spr', 'spr', 'street', None, g + h3)]
                info['types'] = types
                label = f'types {spec} (pack bank PlaceholderVehicles.spr)'
        if area is None:
            continue
        rel = files[0][0] or files[0][4]
        tool, option, override = tool_for(area, rel or '', info['full_pack'])
        method = override or method_of(info['full_pack'])
        title = h3 if h3 else h2
        grp = Group(area, title, files, label, frames, method=method, tool=tool, option=option,
                    **{k: v for k, v in info.items() if k not in ('file_no', 'types')})
        grp.types = info.get('types')
        grp.file_no = info.get('file_no')
        groups.append(grp)
    return groups


def tab_override(grp, pack):
    """The book tabs moved on after the 2026-12-18 review: the test build prints tailored illustrations."""
    if grp.area != 'organiser' or grp.file_no not in (0, 2) or not grp.frames:
        return
    tabs = [i for i in grp.frames if 0 <= i <= 4]
    if not tabs:
        return
    opts = [TAB_OPTIONS[(grp.file_no, i)] for i in sorted(set(tabs) | ({1, 2, 3, 4} if 0 in tabs else set())) if (grp.file_no, i) in TAB_OPTIONS]
    grp.method = ('code-drawn illustration printed into the tab (the strip and the selected tab); '
                  'the review table above it still says "' + grp.full_pack + '"')
    grp.tool = '; '.join(t for _, t in opts) + '; strip and frames by tools/ui_art/render.py and trio.py'
    grp.option = ', '.join(o for o, _ in opts) + ', --digitized-tabs medium (options; all on in the test build, tools/art_review.py TABS)'


# ---------------------------------------------------------------- status

def classify(grp, pack, install):
    fp = grp.full_pack.lower()
    if grp.status:
        return
    if 'install only' in fp:
        grp.status = 'not'
        grp.notes.append(f'The review lists the pack side as "{grp.full_pack}": the pack has nothing for this group, '
                         'so the game reads the original from the install (strict pack-only mode shows nothing).')
        return
    present, absent, short = [], [], []
    for rel, kind, pal, frames, inst in grp.files:
        if rel == 'portraits':
            ok = pack.path('Graphics/Portraits/portraits.pal') is not None
            (present if ok else absent).append('Graphics/Portraits (numeric sets)')
            continue
        if rel is None:
            absent.append(inst)
            continue
        p = pack.path(rel)
        if p is None:
            absent.append(rel)
            continue
        present.append(rel)
        if frames and kind not in ('bmp', 'props'):
            got = pack.frames(rel, kind) or []
            missing = [i for i in frames if i >= len(got)]
            if missing:
                short.append((rel, missing))
    if not present:
        grp.status = 'not'
        grp.notes.append('The pack has no ' + ', '.join(absent) + '; the game reads the original from the install.')
        return
    if absent:
        grp.status = 'partly'
        grp.notes.append('Still the original (not in the pack, falls back to the install): ' + ', '.join(absent) + '.')
    for rel, missing in short:
        grp.status = 'partly'
        grp.notes.append(f'{rel}: frames {span(missing)} are past the end of the pack bank (nothing is drawn for them).')
    if fp.startswith('stand-in') or ' stand-in' in fp:
        grp.status = 'partly'
        grp.notes.append(f'Frames {grp.frames_label}: the pack has only a generic stand-in here (placeholder, not '
                         'finished art). The original picture is not used either.')
    if grp.status is None:
        grp.status = 'replaced'


def span(nums):
    nums = sorted(set(nums))
    out, i = [], 0
    while i < len(nums):
        j = i
        while j + 1 < len(nums) and nums[j + 1] == nums[j] + 1:
            j += 1
        out.append(str(nums[i]) if i == j else f'{nums[i]}-{nums[j]}')
        i = j + 1
    return ','.join(out)


# ---------------------------------------------------------------- pictures of a group

def group_items(grp, pack):
    """[(label, RGBA image)] for every frame of the group in the pack (first file), and the total."""
    items = []
    files = [f for f in grp.files if f[3] != []][:1] or grp.files[:1]
    for rel, kind, pal, frames, inst in files:
        if rel == 'portraits':
            return portrait_items(grp, pack)
        if rel is None or pack.path(rel) is None:
            return []
        got = pack.frames(rel, kind) or []
        if kind == 'bmp':
            return [(Path(f[0]).name, (pack.frames(f[0], 'bmp') or [None])[0]) for f in grp.files if f[0] and pack.path(f[0])]
        if grp.types is not None:
            idx = vehicle_sprites(pack, grp.types)
        elif frames is None:
            idx = list(range(len(got)))
        else:
            idx = [i for i in frames if i < len(got)]
        for i in idx:
            if i < len(got):
                im = pack.image(got[i], pal)
                if im is not None:
                    items.append((i, im))
    return items


def vehicle_sprites(pack, types):
    """procedural-v1 vehicle layout (crates/formats/src/actor_desc.rs): type t uses sprites 16 t .. 16 t + 15; extra
    turntables from vehicle-variants.tsv (type, count, first sprite)."""
    out = []
    for t in types:
        out += range(16 * t, 16 * t + 16)
    p = pack.path('Graphics/vehicle-variants.tsv')
    if p:
        for line in p.read_text(encoding='ascii').splitlines():
            parts = line.split()
            if len(parts) == 3 and parts[0].isdigit() and int(parts[0]) in types:
                first, count = int(parts[2]), int(parts[1])
                out += range(first, first + 16 * count)
    return out


def portrait_items(grp, pack):
    items = []
    folder = pack.path('Graphics/Portraits/80')
    if folder is None or 'omitted' in grp.full_pack:
        return []
    names = sorted((p for p in folder.iterdir() if p.suffix == '.spr'),
                   key=lambda p: (p.stem.split('-')[0], int(p.stem.split('-')[1])))
    want = [p for p in names if p.stem.startswith('outfit' if 'Clothing' in grp.depiction else 'face')]
    if 'numeric' in grp.full_pack:
        want = want[:4]
    for p in want:
        frames = read_spr(p)
        for i, f in enumerate(frames):
            im = pack.image(f, 'portraits')
            if im is not None:
                items.append((f'{p.stem}:{i}', im))
    return items


def render_group(grp, pack, out, n):
    items = group_items(grp, pack)
    full = [(k, im) for k, im in items if im.getbbox() is not None]
    grp.empty = len(items) - len(full)
    items = full
    grp.count = len(items)
    grp.strip = grp.sheet = None
    if not items:
        return
    big = max(max(im.size) for _, im in items)
    max_h = 96 if big > 40 else 64
    if len(items) <= SAMPLE:
        shown = items
    else:
        step = len(items) / SAMPLE
        shown = [items[int(k * step)] for k in range(SAMPLE)]
        stride = -(-len(items) // 4000)
        sheet_items = items[::stride]
        grp.sheet_stride = stride
        every = 1 if len(sheet_items) <= 300 else 10
        sheet = compose(sheet_items, 2400, 96 if big > 96 else big + 1, 96, grp.bg, label=True, label_every=every)
        grp.sheet = save_picture(sheet, out / f'{n}-sheet')
    if any(isinstance(f, Image.Image) for f in [items[0][1]]) and max(items[0][1].size) > 300:
        strip = compose(shown, STRIP_W, 300, 220, grp.bg)
    else:
        strip = compose(shown, STRIP_W, 160, max_h, grp.bg)
    grp.strip = save_picture(strip, out / f'{n}-strip')
    grp.sampled = len(items) > SAMPLE


# ---------------------------------------------------------------- additions, unused, sounds

ADDITIONS = {
    'Graphics/Interface/800/Desk.bmp': ('organiser', 'Wide desk surface (1792 x 768) behind the organiser book on views wider than 1024 x 768; the book is drawn separately in the centre.', 'docs/design/asset-pack-format.md "Organiser writing surface"', 'Blender render (tools/ui_art/enamel.py desk surface)'),
    'Graphics/Interface/800/DeskProps.rgba': ('organiser', 'Desk objects beside the book on wide screens: coffee, pen, watch, notes, ashtray (cut-outs at the book\'s scale, no input regions).', 'docs/design/asset-pack-format.md "Organiser writing surface"', 'Blender render (tools/blender/office/desk_props.py)'),
    'Graphics/Interface/800/DeskExtras.rgba': ('organiser', 'Letters with reading glasses, desk extension, cigar in a brass dish, tumbler and money clip.', 'docs/design/asset-pack-format.md "Organiser writing surface"', 'Blender render (tools/blender/office/desk_extras.py)'),
    'Graphics/Interface/800/DeskClutter.rgba': ('organiser', 'Desk clutter drawn underneath the desk objects: folder with glasses, folded paper, matches, coins, drink, telephone, pad.', 'docs/design/asset-pack-format.md "Organiser writing surface"', 'Blender render (tools/blender/office/desk_props.py)'),
    'Graphics/Interface/800/MemberBoard.spr': ('organiser', 'The precomposed member list board of the Diplomacy page (stands in for ClipboardB #244 and its three icons).', 'tools/ui_art/convert.py member_board', 'drawn kit (tools/ui_art/convert.py)'),
    'Graphics/Interface/640/MemberBoard.spr': ('organiser', 'The precomposed member list board of the Diplomacy page, 640 book.', 'tools/ui_art/convert.py member_board', 'drawn kit (tools/ui_art/convert.py)'),
    'Graphics/Interface/800/DealerBar.spr': ('organiser', 'not documented (fitted from LieutenantsLeftScreen #97 and LieutenantsLeftScreen1 #27: the dealer price bar).', 'tools/ui_art/convert.py dealer_bar', 'drawn kit'),
    'Graphics/Interface/640/DealerBar.spr': ('organiser', 'not documented (640 dealer price bar).', 'tools/ui_art/convert.py dealer_bar', 'drawn kit'),
    'Graphics/Interface/800/JailShadow.spr': ('organiser', 'Shadow laid over a jailed person\'s portrait behind the bars (LieutenantsLeftScreen #28).', 'tools/ui_art/convert.py', 'drawn kit (card_art.shadow)'),
    'Graphics/Interface/640/JailShadow.spr': ('organiser', 'Jail shadow, 640 book.', 'tools/ui_art/convert.py', 'drawn kit'),
    'Graphics/Interface/800/StarOutline.spr': ('organiser', 'Empty rating star outline.', 'tools/ui_art/render.py', 'drawn kit'),
    'Graphics/Interface/640/StarOutline.spr': ('organiser', 'Empty rating star outline, 640 book.', 'tools/ui_art/render.py', 'drawn kit'),
    'Graphics/Interface/640/Font.spr': ('fonts', 'Compact organiser type for the 640 book (the original uses the 800 face at both sizes).', 'crates/game/src/org_art.rs COMPACT_TYPE', 'drawn type (tools/ui_art/typecase.py)'),
    'Graphics/Menu/KitCredits.bmp': ('menu', 'Rendered film notice for the credits (pack-only scene, no installed counterpart).', 'docs/status/art-categories.md "Remaining files"', 'Blender render (tools/ui_art/render.py)'),
    'Graphics/Menu/KitNetwork.bmp': ('menu', 'Rendered network notice (pack-only scene, no installed counterpart).', 'docs/status/art-categories.md "Remaining files"', 'Blender render (tools/ui_art/render.py)'),
    'Graphics/map-traffic.spr': ('rooftop', 'Extra rooftop traffic variants the pack can draw (not original frames).', 'docs/status/art-categories.md "Overhead maps"', 'Blender render (tools/blender/vehicles/map_symbols.py)'),
    'Graphics/Map Graphics/landmarks.spr': ('plan', 'Landmark stamps drawn on City Plan blocks (layout in landmarks.tsv).', 'docs/status/art-categories.md "Overhead maps"', 'Blender render (tools/blender/buildings/landmark_convert.py)'),
    'Graphics/Map Graphics/plan-courts.tyl': ('plan', 'Three alternative 24 x 24 inner plan tiles for block types 1, 2, 3, 15, 16, 17 and 18.', 'docs/design/asset-pack-format.md', 'Blender render (tools/blender/buildings/overhead.py)'),
}
ADD_KINDS = {'.bmp': 'bmp', '.rgba': 'props', '.spr': 'spr'}
ADD_PAL = {'map-traffic.spr': 'symbols', 'landmarks.spr': 'map'}

UNUSED = [
    ('Graphics/Menu/Single Player Details.bmp', 'Rendered desk with portrait opening. Unused front-end variant; no direct replacement.'),
    ('Graphics/Menu/multiplayer.bmp', 'Rendered desk with embedded connection form. Unused lobby page; no direct replacement.'),
    ('Graphics/6id.spr', 'Coloured brackets, rings and diamonds (0-29). No port loader or replacement.'),
    ('Graphics/Interface/640 (TextFont, TooltipFont, SP_* fonts)', 'The 640 duplicates of the type banks; the 800 sets supply the live type instead.'),
    ('Graphics/PeopleSprites2.dat - PeopleSprites4.dat', 'Low-memory actor alternatives, not selected by the port.'),
    ('Graphics/VehicleAndStreetFurnitureSprites2.dat', 'Low-memory prop and traffic alternative, not selected by the port.'),
]


def sound_rows():
    rows = []
    for r in md_rows(SOUNDS_DOC):
        key = r.get('Bank ID')
        if key:
            ids = []
            for part in re.split(r'[,/→ ]+', key):
                part = part.strip()
                m = re.fullmatch(r'([0-9A-Fa-f]{2})[–-]([0-9A-Fa-f]{2})', part)
                if m:
                    ids += range(int(m.group(1), 16), int(m.group(2), 16) + 1)
                elif re.fullmatch(r'[0-9A-Fa-f]{2}', part):
                    ids.append(int(part, 16))
            rows.append((r['h2'], key, ids, plain(r.get('Trigger') or r.get('Place and condition') or '')))
    return rows


def read_sound_bank(path):
    d = Path(path).read_bytes()
    count = struct.unpack_from('<I', d, 32)[0]
    out = {}
    for i in range(count):
        off, n, ident, flags, level, radius, *_ = struct.unpack_from('<9I', d, 52 + 36 * i)
        out[i] = d[off:off + n]
    return out


def write_wav(path, pcm, rate=22050):
    with wave.open(str(path), 'wb') as w:
        w.setparams((1, 2, rate, 0, 'NONE', ''))
        w.writeframes(pcm)


def waveform(pcm, path):
    x = np.frombuffer(pcm[:len(pcm) // 2 * 2], '<i2').astype(np.float32) / 32768
    w, h = 240, 36
    im = Image.new('RGB', (w, h), (30, 30, 34))
    d = ImageDraw.Draw(im)
    if len(x):
        cols = np.array_split(np.abs(x), w)
        for i, c in enumerate(cols):
            v = float(c.max()) if len(c) else 0
            d.line([(i, h / 2 - v * h / 2), (i, h / 2 + v * h / 2)], fill=(120, 190, 150))
    im.save(path)
    return path


def sound_method(slot):
    recorded = {2: 'CC0 recording (old car pulling away, craigsmith, Freesound 481679)',
                3: 'CC0 recording (truck in low gear, craigsmith, Freesound 487162)',
                4: 'CC BY 4.0 recording (1964 Chrysler horn honk, lonemonk, Freesound 217138)',
                5: 'CC0 recording (truck in low gear, craigsmith, Freesound 487162)',
                0x27: 'recording (explosion with debris, juskiddink, CC BY 4.0 by default; option --explosion a: CC0 florianreichelt)',
                0x28: 'the same explosion recording with an earlier fade',
                0x0A: 'CC BY 4.0 recording (rain on a driveway, Trashcan_Studios, Freesound 575465)',
                0x07: 'CC0 recording (sparrows chirping (street bed), Kimskell, Freesound 628953)',
                0x08: 'CC0 recording (an American robin singing (street bed), TRP, Freesound 616969)',
                0x09: 'CC0 recording (a northern cardinal singing (street bed), itinerantmonk108, Freesound 737543)',
                0x0B: 'CC0 recording (a distant dog bark (street bed), qubodup, Freesound 813116)',
                0x0C: 'CC BY 4.0 recording (an antique cash register ringing up a sale, shall555, Freesound 140222)',
                0x0D: 'CC BY 4.0 recording (a shop door opening with its bell, then closing, shall555, Freesound 72197)',
                0x16: 'CC0 recording (a roulette ball running round the wheel, f_ilippo, Freesound 59194)',
                0x17: 'CC BY 4.0 recording (a church bell tolling twice, freekit, Freesound 863045)',
                0x18: 'CC0 recording (one church bell strike, kgeshev, Freesound 378799)',
                0x19: 'CC0 recording (a platen letterpress running, simongray, Freesound 490547)',
                0x1A: 'CC0 recording (three gavel raps, Stefan021, Freesound 798872)',
                0x1C: 'CC0 recording (a hospital trolley rolling down a hallway, hja, Freesound 67287)',
                0x1D: 'CC0 recording (a ticker tape machine ticking, martinimeniscus, Freesound 199484)',
                0x1E: 'CC0 recording (liquid bubbling and boiling, plamdi1, Freesound 95052)',
                0x1F: 'CC0 recording (deep water bubbles, Kinoton, Freesound 395556)',
                0x20: 'CC0 recording (a newspaper press running, mr101986, Freesound 94713)',
                0x21: 'CC0 recording (a boxing bell rung once, TRP, Freesound 571096)',
                0x22: 'CC BY 4.0 recording (Morse code over radio static, ERH, Freesound 34418)',
                0x23: 'CC0 recording (an old hand bell rung, WebbFilmsUK, Freesound 200318)',
                0x24: 'CC BY 4.0 recording (chalk writing on a blackboard, newagesoup, Freesound 377836)',
                0x25: 'CC0 recording (honky-tonk saloon piano, vdublin, Freesound 428149)',
                0x46: 'CC0 recording (bed springs creaking, bmusic92, Freesound 251449)',
                0x47: 'CC0 recording (coins counted out by hand, jankisjes, Freesound 187148)',
                0x48: 'CC0 recording (dice shaken and thrown on a wooden table, AnikadeBeer_231312, Freesound 707911)',
                0x45: 'CC BY 4.0 recording (old police siren, CGEffex, Freesound 121902)',
                0x4A: 'CC0 recording (break-window, Kneeling, Freesound 448004)'}
    return recorded.get(slot, 'synthesized in code')


def sound_groups(pack, install, out):
    snd = out / 'sounds'
    snd.mkdir(parents=True, exist_ok=True)
    groups = []
    bank_path = pack.path('Sound/Sound.dat')
    bank = read_sound_bank(bank_path) if bank_path else {}
    taken = set()
    for h2, key, ids, text in sound_rows():
        audio = []
        for i in ids:
            if i in bank and len(bank[i]) > 2:
                audio.append((f'slot {i:02X}', bank[i], sound_method(i)))
        taken |= set(ids)
        grp = Group('sounds', f'Sound/Sound.dat — {h2.split(" — ")[0]}', [('Sound/Sound.dat', 'snd', None, None, 'Sound/Sound.dat')],
                    f'bank slots {key}', depiction=text, where=h2, source='docs/status/sound-inventory.md',
                    method='; '.join(sorted({m for *_, m in audio})) or 'not documented', tool=TOOLS['sound'], option=KIT_FLAG['sound'])
        grp.audio = audio
        grp.status = 'replaced' if bank else 'not'
        groups.append(grp)
    cries = [i for i in range(0x33, 0x3B)]
    grp = Group('sounds', 'Sound/Sound.dat — People', [('Sound/Sound.dat', 'snd', None, None, 'Sound/Sound.dat')],
                'bank slots 33-3A', depiction='Early dying cries, selected by sex and gated to fire once (queued kind 4 uses 33-38, kind 5 uses 39-3A). The pack uses cloth movement and falling objects, no voices.',
                where='People, footsteps and speech', source='docs/status/sound-inventory.md', method='synthesized in code (foley, no voices)', tool=TOOLS['sound'], option=KIT_FLAG['sound'])
    grp.audio = [(f'slot {i:02X}', bank[i], 'synthesized in code') for i in cries if i in bank and len(bank.get(i, b'')) > 2]
    grp.status = 'replaced' if bank else 'not'
    groups.append(grp)
    taken |= set(cries)
    rest = [i for i in sorted(bank) if i not in taken and len(bank[i]) > 2]
    if rest:
        grp = Group('sounds', 'Sound/Sound.dat — other slots', [('Sound/Sound.dat', 'snd', None, None, 'Sound/Sound.dat')],
                    'bank slots ' + ', '.join(f'{i:02X}' for i in rest), source='docs/status/sound-inventory.md',
                    method='synthesized in code', tool=TOOLS['sound'], option=KIT_FLAG['sound'])
        grp.audio = [(f'slot {i:02X}', bank[i], sound_method(i)) for i in rest]
        grp.status = 'replaced'
        groups.append(grp)
    # the three interface cues in the order the loader names them (make_placeholder_pack.raw_paths: click,
    # refused, alert), so no file name is spelled here
    from make_placeholder_pack import raw_paths
    interface, construction = raw_paths()
    texts = ['Menu button feedback and accepted interface presses.', 'Refused actions, including an invalid street target.',
             'The message log raises a beep.']
    for rel, text in zip(interface, texts):
        name = Path(rel).stem
        p = pack.path(rel)
        grp = Group('sounds', 'Interface clicks and alerts', [(rel, 'snd', None, None, rel)], rel,
                    depiction=text, where='Interface', source='docs/status/sound-inventory.md', method='synthesized in code', tool=TOOLS['sound'], option=KIT_FLAG['sound'])
        grp.audio = [(name, p.read_bytes(), 'synthesized in code')] if p else []
        grp.status = 'replaced' if p else 'not'
        groups.append(grp)
    p = pack.path('Sound/Test.wav')
    grp = Group('sounds', 'Interface clicks and alerts', [('Sound/Test.wav', 'snd', None, None, 'Sound/Test.wav')], 'Sound/Test.wav',
                depiction='Volume panel test sound (loops until switched off or the panel closes).', where='Organiser sound options',
                source='docs/status/sound-inventory.md', method='synthesized in code (till)', tool=TOOLS['sound'], option=KIT_FLAG['sound'])
    grp.audio = [('Test', p, 'synthesized')] if p else []
    grp.status = 'replaced' if p else 'not'
    groups.append(grp)
    tools = [Path(c).stem for c in construction]
    grp = Group('sounds', 'Ambience and construction', [(f'Sound/{t}.raw', 'snd', None, None, f'Sound/{t}.raw') for t in tools],
                'Sound/{' + ','.join(tools) + '}.raw',
                depiction='Construction noise played during loading (three channels per tool, random pan and level).', where='Loading screens',
                source='docs/status/sound-inventory.md', method='recordings: Jackhammer CC BY 3.0 (Tomlija), Hammering, Saw, Excavator CC BY 4.0 (InspectorJ, JoelAudio, newlocknew), Bulldozer CC0 (jasonlee3071)',
                tool='tools/sound_samples/third_party/construction (cut and credited in ATTRIBUTION.md)', option=KIT_FLAG['sound'])
    grp.audio = [(t, pack.path(f'Sound/{t}.raw').read_bytes(), 'recording') for t in tools if pack.path(f'Sound/{t}.raw')]
    grp.status = 'replaced' if len(grp.audio) == len(tools) else ('partly' if grp.audio else 'not')
    groups.append(grp)
    music = sorted((pack.path('Music') or Path('/nonexistent')).glob('*.mp3')) if pack.path('Music') else []
    grp = Group('sounds', 'Music', [('Music', 'snd', None, None, 'Music')], 'Music/0.mp3 - 7.mp3',
                depiction='Tracks 2-5 = files 1-4: four main pieces; tracks 6-7 = files 5-6: the alternate pieces with the ambient option; file 7: device smoke check; file 0 not in normal rotation.',
                where='City layer and organiser', source='docs/status/sound-inventory.md', method='composed and synthesized in code (no samples or soundfonts)',
                tool=TOOLS['music'], option=KIT_FLAG['sound'] + ' (with FFmpeg)')
    grp.audio = [(p.name, p, 'mp3') for p in music]
    grp.status = 'replaced' if music else 'not'
    groups.append(grp)
    samples = find(install, 'Samples')
    count = sum(1 for _ in samples.rglob('*.wav')) if samples else None
    for title, rel, text in [
            ('Street phrases', 'Samples/Male, Samples/Female', 'Spoken street phrases of the gangsters, police and citizens (74 stems in each voice folder) and the nine organiser error stems.'),
            ('Organiser outcomes', 'Samples/{Man,Woman}{Die,Assault,KillAssault}.wav', 'Execution, beating or fatal beating outcomes in the organiser.'),
            ('Tutorial narration', 'Tutorials (WAV beside each overview slide)', 'Narration of the overview slides.')]:
        grp = Group('sounds', title, [(None, 'snd', None, None, rel)], rel, depiction=text, where='Street, organiser and tutorials',
                    source='docs/status/sound-inventory.md', method='none')
        grp.status = 'not'
        grp.notes.append('The pack has no voices (see '
                         'docs/status/sound-inventory.md "Voice replacement proposal - no performances generated").'
                         + (f' Install files found under Samples: {count}.' if count and title != 'Tutorial narration' else ''))
        groups.append(grp)
    # audio files
    for n, grp in enumerate(groups):
        files = []
        for k, (label, data, how) in enumerate(grp.audio):
            stem = f'{n}-{k}'
            if isinstance(data, Path):
                dst = snd / f'{stem}{data.suffix}'
                shutil.copyfile(data, dst)
                wave_img = None
                if data.suffix == '.wav':
                    with wave.open(str(data)) as w:
                        frames = w.readframes(w.getnframes())
                    wave_img = waveform(frames, snd / f'{stem}.png')
            else:
                dst = snd / f'{stem}.wav'
                write_wav(dst, data)
                wave_img = waveform(data, snd / f'{stem}.png')
            files.append((label, dst, wave_img, how))
        grp.audio_files = files
    return groups


def video_group(install):
    grp = Group('video', 'Video/*.smk', [(None, 'smk', None, None, 'Video')], 'Video/City*.smk, Video/CUT/*.smk',
                depiction='Three loading movies and 17 opening, credits and outcome films.', where='Loading screens, opening, credits and endings',
                source='docs/status/art-categories.md "Remaining files and limits"; docs/design/asset-pack-format.md', method='none')
    grp.status = 'not'
    grp.notes.append('The pack has no videos. The game plays the original movies when the install has '
                     'them and skips them otherwise (the loading screens then show the pack\'s still pictures).')
    return grp


# ---------------------------------------------------------------- HTML

CSS = """
body{background:#17181b;color:#d9d9de;font:15px/1.45 system-ui,Segoe UI,sans-serif;margin:0}
main{max-width:1000px;margin:0 auto;padding:18px 22px 60px}
a{color:#8fb8ff}h1{font-size:24px;margin:8px 0 4px}h2{font-size:19px;margin:26px 0 8px;border-bottom:1px solid #333;padding-bottom:4px}
nav{font-size:13px;margin-bottom:10px}nav a{margin-right:10px}
.entry{background:#202226;border:1px solid #2e3036;border-radius:8px;padding:12px 14px;margin:14px 0}
.entry h3{margin:0 0 6px;font-size:16px}.meta{font-size:13.5px;color:#b9bac0}.meta b{color:#e2e2e6;font-weight:600}
.meta div{margin:2px 0}.strip{margin:8px 0 4px;max-width:100%}.strip img{max-width:100%;border-radius:4px}
.badge{display:inline-block;font-size:12px;font-weight:700;border-radius:10px;padding:1px 9px;margin-left:8px;vertical-align:2px}
.replaced{background:#1f4d33;color:#a6f0c3}.partly{background:#5a4a12;color:#ffe08a}.not{background:#5c1f22;color:#ffb3b3}
.addition{background:#21395c;color:#b5d1ff}.unused{background:#3a3a40;color:#c8c8cc}
.none{border:2px dashed #8c3a3e;color:#ffb3b3;border-radius:6px;padding:16px;margin:8px 0;font-weight:600;background:#2a1b1d}
.note{color:#ffd27a;font-size:13.5px;margin:4px 0}table{border-collapse:collapse;font-size:14px}
td,th{border-bottom:1px solid #2e3036;padding:4px 10px;text-align:left}.how{background:#202226;border-radius:8px;padding:10px 16px}
.audio{display:flex;flex-wrap:wrap;gap:8px 18px;margin:8px 0}.audio div{font-size:12.5px}.audio img{display:block}
audio{height:28px;width:240px}.small{font-size:12.5px;color:#9a9ba2}ul.miss{columns:2;font-size:13.5px}
"""

LABEL = {'replaced': 'Replaced', 'partly': 'Partly replaced', 'not': 'No replacement yet', 'addition': 'Pack addition',
         'unused': 'Not used'}


def esc(s):
    return html.escape(str(s))


def page(title, body, nav):
    return (f'<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width">'
            f'<title>{esc(title)}</title><style>{CSS}</style><main>{nav}<h1>{esc(title)}</h1>{body}</main></html>')


def nav_links(current=None):
    links = ['<a href="index.html">Index</a>'] + [f'<a href="{k}.html">{esc(v)}</a>' for k, v in AREAS if k != current]
    return '<nav>' + ''.join(links) + '</nav>'


def entry_title(grp):
    text = grp.depiction if grp.depiction != 'not documented' else ''
    if len(text) > 80:
        text = text[:78].rsplit(' ', 1)[0] + ' …'
    head = grp.frames_label if grp.area not in ('menu', 'sounds', 'unused', 'video') or grp.frames else Path(grp.title).name
    if grp.area in ('sounds', 'video', 'unused') or grp.status == 'addition':
        head = grp.frames_label if grp.frames_label not in ('—', 'all') else grp.title
    if grp.area == 'menu' and not grp.frames:
        head = grp.frames_label
    return f'{head} · {text}' if text else head


def entry_html(grp, page_dir):
    out = [f'<div class="entry" id="{grp.anchor}"><h3>{esc(entry_title(grp))}'
           f'<span class="badge {grp.status}">{LABEL[grp.status]}</span></h3>']
    if grp.status == 'not':
        out.append('<div class="none">No replacement yet: the game uses the original '
                   + ('recording' if grp.area == 'sounds' else 'video' if grp.area == 'video' else 'picture') +
                   '. (The original is not shown here.)</div>')
    elif getattr(grp, 'strip', None):
        rel = os.path.relpath(grp.strip, page_dir).replace('\\', '/')
        out.append(f'<div class="strip"><img loading="lazy" src="{esc(rel)}" alt="{esc(grp.title)}"></div>')
        if getattr(grp, 'sampled', False):
            line = f'Showing {SAMPLE} of {grp.count} frames, evenly spaced.'
            if grp.sheet:
                every = getattr(grp, 'sheet_stride', 1)
                what = 'Full contact sheet' if every == 1 else f'Contact sheet (one frame in {every})'
                line += f' <a href="{esc(os.path.relpath(grp.sheet, page_dir).replace(chr(92), "/"))}">{what}</a>.'
            out.append(f'<div class="small">{line}</div>')
    elif getattr(grp, 'audio_files', None):
        cells = []
        for label, path, img, how in grp.audio_files:
            src = os.path.relpath(path, page_dir).replace('\\', '/')
            pic = f'<img src="{esc(os.path.relpath(img, page_dir).replace(chr(92), "/"))}" alt="">' if img else ''
            cells.append(f'<div>{esc(label)} <span class="small">({esc(how)})</span>{pic}'
                         f'<audio controls preload="none" src="{esc(src)}"></audio></div>')
        out.append('<div class="audio">' + ''.join(cells) + '</div>')
    elif grp.status in ('replaced', 'partly', 'addition'):
        out.append('<div class="small">No picture to show (the pack draws nothing here on purpose, or the frames are empty).</div>')
    if getattr(grp, 'empty', 0):
        out.append(f'<div class="small">{grp.empty} empty (fully transparent) frames are not shown.</div>')
    for n in grp.notes:
        out.append(f'<div class="note">{esc(n)}</div>')
    files = ', '.join(sorted({f[0] or f[4] for f in grp.files if (f[0] or f[4]) and f[0] != 'portraits'})) or 'Graphics/Portraits/80 and 64 (face-*.spr, outfit-*.spr)'
    meta = [('File', files), ('Frames' if grp.area != 'sounds' else 'Slots / files', grp.frames_label), ('What it shows', grp.depiction), ('Where in the game', grp.where)]
    if grp.original_style:
        meta.append(('Original style (from the review)', grp.original_style))
    meta += [('Made by', grp.method or 'not documented'), ('Tool', grp.tool or '—'), ('Option', grp.option or '—')]
    if grp.extra and grp.status != 'not':
        meta.append(('Frames per file', grp.extra.replace('Frames per file: ', '')))
    if grp.gap and grp.gap not in ('—', '-'):
        meta.append(('Open method gap (art-categories.md rank)', grp.gap))
    meta.append(('Source of the description', grp.source))
    out.append('<div class="meta">' + ''.join(f'<div><b>{esc(k)}:</b> {esc(v)}</div>' for k, v in meta) + '</div></div>')
    return ''.join(out)


def write_site(groups, out, pack_root, install):
    counted = [g for g in groups if g.status in ('replaced', 'partly', 'not')]
    totals = {s: sum(1 for g in counted if g.status == s) for s in ('replaced', 'partly', 'not')}
    by_area = {k: [g for g in groups if g.area == k] for k, _ in AREAS}
    for k, _ in AREAS:
        for i, g in enumerate(by_area[k]):
            g.anchor = f'{k}-{i}'
    sizes = {}
    for k, name in AREAS:
        gs = by_area[k]
        if not gs:
            continue
        c = {s: sum(1 for g in gs if g.status == s) for s in LABEL}
        summary = ', '.join(f'{c[s]} {LABEL[s].lower()}' for s in LABEL if c[s])
        body = [f'<p class="small">{len(gs)} groups: {esc(summary)}.</p>']
        current = None
        for g in gs:
            head = g.title.split(' — ')[0] if g.area == 'sounds' else g.title
            if head != current:
                current = head
                body.append(f'<h2>{esc(head)}</h2>')
            body.append(entry_html(g, out))
        (out / f'{k}.html').write_text(page(name, ''.join(body), nav_links(k)), encoding='utf-8')
        size = (out / f'{k}.html').stat().st_size
        for g in gs:
            for p in (getattr(g, 'strip', None),):
                if p:
                    size += p.stat().st_size
            for _, path, img, _ in getattr(g, 'audio_files', []):
                size += img.stat().st_size if img else 0
        sizes[k] = size
    rows = []
    for k, name in AREAS:
        gs = by_area[k]
        if not gs:
            continue
        c = {s: sum(1 for g in gs if g.status == s) for s in LABEL}
        rows.append(f'<tr><td><a href="{k}.html">{esc(name)}</a></td><td>{len(gs)}</td>'
                    + ''.join(f'<td>{c[s] or ""}</td>' for s in ('replaced', 'partly', 'not', 'addition', 'unused')) + '</tr>')
    missing = []
    for k, name in AREAS:
        gs = [g for g in by_area[k] if g.status == 'not']
        if gs:
            missing.append(f'<h3>{esc(name)}</h3><ul class="miss">' + ''.join(
                f'<li><a href="{k}.html#{g.anchor}">{esc(entry_title(g))}</a></li>' for g in gs) + '</ul>')
    partly = []
    for k, name in AREAS:
        gs = [g for g in by_area[k] if g.status == 'partly']
        if gs:
            partly.append(f'<h3>{esc(name)}</h3><ul class="miss">' + ''.join(
                f'<li><a href="{k}.html#{g.anchor}">{esc(g.title)}: {esc(entry_title(g))}</a></li>' for g in gs) + '</ul>')
    dump = [{'area': g.area, 'title': g.title, 'frames': g.frames_label, 'status': g.status, 'notes': g.notes,
             'method': g.method, 'strip': str(g.strip or '')} for g in groups]
    (out / 'catalog.json').write_text(json.dumps(dump, indent=1), encoding='utf-8')
    how = f"""<div class="how"><p><b>How to read this catalogue.</b> Every entry is one group of pictures (or sounds) that
the game uses, as the art pack replaces it. The pictures are the <b>pack's own</b>, taken from the pack files; the
original game's pictures are never shown. Each entry gives the file and frames, what it shows and where it appears
(from the project documents; "not documented" where they say nothing), how the replacement was made and by which tool,
and whether it needs a build option.</p>
<p>The badge says how far the group is replaced: <span class="badge replaced">Replaced</span> the pack covers it;
<span class="badge partly">Partly replaced</span> part of it is still the original, or the pack has only a generic stand-in
(the note says which frames); <span class="badge not">No replacement yet</span> the game still uses the original picture or
recording. <span class="badge addition">Pack addition</span> marks pack art with no original counterpart and
<span class="badge unused">Not used</span> original files OpenGOC never loads; neither is counted below.</p>
<p>Groups follow <i>docs/status/art-categories.md</i> (one row per visually distinct group, the review of 2026-12-18), with
newer changes noted where known (the book tabs). Organiser entries show the 800 book (the 640 book where a group exists only there); the frames line gives both runs.
Small sprites are shown at 2x; large pictures are reduced. Big groups show an even sample with a link to the full sheet.
Colours are drawn with the palette the game uses for that file (book, map, street, symbol, cursor or portrait palette).</p>
<p class="small">Pack: {esc(pack_root)}. Install consulted for file names and frame counts only: {esc(install or 'none')}.</p></div>"""
    body = (how + f'<h2>Counts</h2><p><b>{len(counted)}</b> groups of original assets: <span class="badge replaced">{totals["replaced"]} replaced</span>'
            f'<span class="badge partly">{totals["partly"]} partly</span><span class="badge not">{totals["not"]} not replaced</span>'
            f' &nbsp; plus {sum(1 for g in groups if g.status == "addition")} pack additions and {sum(1 for g in groups if g.status == "unused")} unused files.</p>'
            '<table><tr><th>Area</th><th>Groups</th><th>Replaced</th><th>Partly</th><th>Not replaced</th><th>Additions</th><th>Unused</th></tr>'
            + ''.join(rows) + '</table>'
            + '<h2>No replacement yet</h2><p class="small">The game still uses the original picture or recording for these.</p>' + ''.join(missing)
            + '<h2>Partly replaced</h2>' + ''.join(partly))
    (out / 'index.html').write_text(page('OpenGOC art pack catalogue', body, ''), encoding='utf-8')
    return totals, len(counted), sizes


# ---------------------------------------------------------------- main

def build(pack_root, out, install):
    out.mkdir(parents=True, exist_ok=True)
    for sub in ('images', 'sounds'):
        if (out / sub).is_dir():
            shutil.rmtree(out / sub)
    images = out / 'images'
    images.mkdir()
    pack = Pack(pack_root)
    groups = categories_groups(install)
    for g in groups:
        tab_override(g, pack)
        classify(g, pack, install)
    referenced = set()
    for g in groups:
        for rel, *_ in g.files:
            if rel and rel != 'portraits':
                referenced.add(rel.lower())
    for rel, (area, text, src, how) in ADDITIONS.items():
        p = pack.path(rel)
        if p is None:
            continue
        kind = ('tyl', 24) if rel.endswith('.tyl') else ADD_KINDS.get(p.suffix.lower(), 'spr')
        pal = ADD_PAL.get(p.name, 'book640' if '/640/' in rel else 'book800' if '/Interface/' in rel else 'game')
        grp = Group(area, Path(rel).name, [(rel, kind, pal, None, None)], 'all', depiction=text,
                    where=AREA_NAMES[area], method=how, tool=how, option=KIT_FLAG['overhead'] if area in ('plan', 'rooftop') else KIT_FLAG['ui'], source=src or 'not documented')
        grp.status = 'addition'
        groups.append(grp)
    # street piece alternatives appended after the original 3,103 records
    loc = 'Graphics/Map Graphics/locations.tyl'
    if pack.path(loc):
        n = len(pack.frames(loc, 'loc'))
        inst = find(install, loc)
        base = bank_count('loc', inst) if inst else 3103
        if n > base:
            grp = Group('pieces', 'locations.tyl — appended alternatives', [(loc, 'loc', 'street', list(range(base, n)), None)],
                        f'{base}-{n - 1}', depiction='Alternative street pieces (wall styles, roof caps, shop fronts) chosen through street-variants.tsv.',
                        where='Street', method='Blender render', tool=TOOLS['building'], option=KIT_FLAG['building'],
                        source='docs/design/asset-pack-format.md "Street piece shapes"')
            grp.status = 'addition'
            groups.append(grp)
    for rel, text in UNUSED:
        grp = Group('unused', rel, [(None, '', None, None, rel)], '—', depiction=text, where='not loaded by OpenGOC',
                    source='docs/status/art-categories.md "Remaining files and limits"', method='none')
        grp.status = 'unused'
        groups.append(grp)
    groups.append(video_group(install))
    groups += sound_groups(pack, install, out)
    # install frame counts (names and counts only)
    for g in groups:
        counts = []
        for rel, kind, pal, frames, inst in g.files:
            if not rel or rel == 'portraits' or not inst or 'Placeholder' in rel:
                continue
            if not (kind in ('spr', 'loc') or isinstance(kind, tuple)):
                continue
            ip, pp = find(install, inst), pack.path(rel)
            if ip is not None and pp is not None:
                a, b = bank_count(kind, ip), len(pack.frames(rel, kind) or [])
                counts.append(f'{Path(rel).name} ({rel.split("/")[-2]}) {b} in the pack, {a} in the install')
        if counts:
            g.extra = 'Frames per file: ' + '; '.join(counts) + '.'
            if any(c.split(' in the pack')[0].split()[-1] != c.split(', ')[-1].split()[0] for c in counts):
                g.extra += ' A longer pack bank holds padding or added variants.'
    order = {k: i for i, (k, _) in enumerate(AREAS)}
    groups.sort(key=lambda g: order[g.area])
    for n, g in enumerate(groups):
        if g.status in ('replaced', 'partly', 'addition') and g.area not in ('sounds',):
            render_group(g, pack, images, n)
    return write_site(groups, out, pack_root, install)


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument('pack', type=Path)
    a.add_argument('out', type=Path, help='private folder outside the repository')
    a.add_argument('--install', type=Path, default=os.environ.get('OPENGOC_GAME_DIR'),
                   help='game folder, read for file names and frame counts only')
    o = a.parse_args()
    out = o.out.resolve()
    if out.is_relative_to(ROOT):
        a.error('write the catalogue outside the repository: it holds pack pictures')
    totals, groups, sizes = build(o.pack.resolve(), out, o.install)
    print(f'{groups} groups: {totals["replaced"]} replaced, {totals["partly"]} partly, {totals["not"]} not replaced -> {out / "index.html"}')
    for k, s in sizes.items():
        print(f'  {k}.html with pictures: {s / 1e6:.1f} MB')


if __name__ == '__main__':
    main()
