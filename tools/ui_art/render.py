#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Draw the interface kit's pictures into a folder of RGBA PNGs (no game data is read).

    python tools/ui_art/render.py <png-directory> [--studio <enamel-directory>] [--blender <executable>]

Then: python tools/make_art_pack.py <pack> --ui-pngs <png-directory>. The folder also gets kit-sheet.png and
icon-sheet.png, which show the shared pieces; the pack builder does not read them.
"""
import math
import pathlib
from string import digits
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageEnhance, ImageOps

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
sys.path.insert(1, str(pathlib.Path(__file__).resolve().parents[1]))
from blender.portraits.convert import backdrop  # noqa: E402
import broadsheet  # noqa: E402
import card_art  # noqa: E402
import catalog  # noqa: E402
import city  # noqa: E402
import clippings  # noqa: E402
import decisions  # noqa: E402
import edges  # noqa: E402
import enamel  # noqa: E402
import fittings  # noqa: E402
import paintings  # noqa: E402
import mixed  # noqa: E402
import sound_marks  # noqa: E402
from corners import soften  # noqa: E402
import kit  # noqa: E402
import layout  # noqa: E402
import pieces  # noqa: E402
import tabletop  # noqa: E402
import stationery  # noqa: E402
import skills  # noqa: E402

BINDING = ((125, 27, 26), (47, 9, 13))


# The organiser ------------------------------------------------------------------------------------------------------

def book(res):
    """Inset oxblood cover on a shaded leather surround, with fanned page edges."""
    w, h = layout.BOOK[res]
    k = layout.SCALE[res]
    p = kit.Pic(w, h, kit.leather(w, h, 11, (108, 84, 48), (32, 23, 14)))
    x0, y0, x1, y1 = (v * k for v in layout.PAGES)
    xr = layout.RIGHT_PAGE * k
    # Keep the cover below the index. A narrow turn-in should show
    # around the paper, not a bright frame around the screen.
    edge = p.rect(5*k, 18*k, w-5*k, h-12*k, 7*k)
    p.shadow(edge, 0, 3*k, 6*k, .8)
    p.paint(edge, kit.leather(w, h, 12, (158, 26, 20), (48, 6, 13)))
    p.bevel(edge, 5*k, .56)
    seam = p.rect(10*k, 24*k, w-10*k, h-17*k, 6*k)
    p.paint(seam - p.shrink(seam, k), (202, 118, 61), .5)
    block = p.rect(x0 - 2*k, y0, x1 + 6*k, y1 + 4*k, 2*k)
    p.shadow(block, -5*k, 4*k, 13*k, .66)
    for j in range(6):
        dx = (23-4*j)*k
        leaf = p.rect(x0-dx, y0+dx/6, x1+dx, y1-dx/6, 2*k)
        p.paint(leaf, (132+17*j, 119+17*j, 91+16*j))
        p.bevel(leaf, 1.4*k, .34)
    # Light falls from the right, leaving the roster edge in shade.
    shade = np.linspace(1, 0, w*p.ss, dtype=np.float32)[None, :]
    p.tone(p.full() * shade**3, -.67)
    # stacked page edges
    p.paint(block, kit.paper(w, h, 13, kit.PAPER_SHADE, (186, 172, 140)))
    for j in range(6):
        p.paint(p.rect(x1 + j * 1.5 * k, y0 + 3 * k, x1 + j * 1.5 * k + 0.6 * k, y1 + 6 * k), (160, 146, 116), 0.6)
        p.paint(p.rect(x0 + 3 * k, y1 + j * 1.3 * k, x1 + 6 * k, y1 + j * 1.3 * k + 0.6 * k), (160, 146, 116), 0.6)
    pages = p.rect(x0, y0, x1, y1, 2 * k)
    # The uncovered stock doubles as newsprint on the front page and behind Resources.
    p.paint(pages, kit.paper(w, h, 14, broadsheet.STOCK, (167,159,142)))
    # the gutter between the pages
    xs = (np.arange(w * p.ss, dtype=np.float32) / p.ss)[None, :]
    gut = np.exp(-((xs - (xr - 6 * k)) / (10 * k)) ** 2) * np.ones((h * p.ss, 1), np.float32)
    p.tone(gut * pages, -0.06)
    image = p.image()
    broadsheet.book_columns(image, k)
    return image


def desk(surface, book_image):
    """Legacy composite. As in org_art, fit only the leather between trim and book shadow."""
    w, h = layout.DESK
    def cuts(width):
        left = (width - book_image.width) // 2 - 32
        return (0, 40, left, width-left, width-40, width)

    src, dst = cuts(surface.width), cuts(w)
    out = Image.new('RGBA', (w, h))
    for i, (a, b) in enumerate(zip(src, src[1:])):
        strip = surface.crop((a, 0, b, h))
        out.paste(strip.resize((dst[i+1]-dst[i], h), Image.Resampling.LANCZOS), (dst[i], 0))
    out.paste(book_image, layout.DESK_AT)
    return out


def ring_rows(k):
    return [round(y*k) for y in (30, 262, 495)]


def rings(p, x, k):
    """Use one pitch for both leaves, even if their cells differ in height."""
    metal = kit.brushed(p.w, p.h, 31, kit.BRASS_LIGHT, (133, 99, 46), (45, 36, 25))
    for y in ring_rows(k):
        for dy in (-7*k, 7*k):
            cy = y+dy
            body = p.rect(x-27*k, cy-4*k, x+23*k, cy+4*k, 4*k)
            p.shadow(body, k, 3*k, 2*k, .65)
            p.paint(body, metal)
            p.bevel(body, 2*k, .7)
            p.paint(p.rect(x-23*k, cy-2*k, x+18*k, cy-k), kit.BRASS_LIGHT, .68)


def ring_pair(k):
    """Look straight down on two half-tori. Light the wire across its section
    and along the arch, so the window reflection rolls away towards the holes.
    """
    w, h = round(36*k), round(16*k)
    p = kit.Pic(2*w, 2*h)
    # The large binding leans into the left leaf. The compact arch
    # straddles its join instead; its gutter is already offset to the left.
    x = (np.arange(2*w*p.ss) + .5 - w*p.ss) / (p.ss*k) + (6 if k == 1 else 0)
    y = (np.arange(2*h*p.ss)[:, None] + .5 - h*p.ss) / (p.ss*k)
    for cy in (-7, 7):
        # Set the punch just outside the bend. The lower cut edge catches
        # the light; a crescent of the dark hole stays visible beyond the wire.
        edge = abs(x) - 23
        d = np.hypot(edge, y-cy)
        p.paint(d < 6.1, kit.IVORY)
        p.paint(np.hypot(edge, y-cy+.6) < 5.65, (116, 88, 53))
        p.paint(d < 5.15, (34, 19, 14))
        # The crown projects a little towards the top of the sheet.
        bend = 21
        arch = np.maximum(0, 1-(x/bend)**2)
        v = (y-cy + 1.2*arch) / 3.4
        p.paint((abs(x) < bend) & (abs(v) <= 1.12), (58, 44, 22), .9)
        radius = bend + 3.4*np.sqrt(np.maximum(0, 1-v*v))
        u = x/radius
        nz = np.sqrt(np.maximum(0, (1-u*u)*(1-v*v)))
        # Reflections from the tall window, a side light and the warm paper below.
        window = np.exp(-((u+.38)/.31)**2 - ((v+.35)/.43)**2)
        side = np.exp(-((u-.6)/.13)**2 - ((v+.26)/.55)**2)
        shine = np.exp(-((v+.44)/.22)**2) * nz
        bounce = np.exp(-((v-.71)/.14)**2) * nz
        tone = .12 + .42*nz - .12*v + .36*shine + .48*window + .66*side + .31*bounce
        tone -= .20*np.exp(-((v-.34)/.20)**2)
        tone -= .38*(abs(x) < .54)*nz
        ramp = [(56, 43, 18), (116, 92, 36), (194, 160, 74), (243, 222, 148), (255, 254, 232)]
        metal = np.stack([np.interp(tone, [0, .28, .54, .85, 1.14], c) for c in zip(*ramp)], axis=-1)
        p.paint((abs(v) < 1) & (abs(u) < 1), metal/255)
    return p.image()


def bind_page(stock, res, file):
    """Print the same relief across both leaves. Retain the page mask and
    shadow, and let the original underpainting choose the shared palette.
    """
    k = layout.SCALE[res]
    pair = ring_pair(k)
    x = layout.GUTTER[res] if file == 1 else 0
    page = stock.copy()
    for y in ring_rows(k):
        page.paste(pair, (x-pair.width//2, y-pair.height//2), pair)
    page.putalpha(stock.getchannel('A'))
    return page


def page_left(res):
    w, h, _, _ = layout.SPRITES[res][1, 0]
    k = layout.SCALE[res]
    g = layout.GUTTER[res]
    p = kit.Pic(w, h)
    sheet = p.rect(0, 0, g - 6 * k, h)
    p.paint(sheet, kit.stock(w, h, 41, (239, 232, 208)))
    xs = (np.arange(w * p.ss, dtype=np.float32) / p.ss)[None, :]
    p.tone(sheet * np.clip(1 - (g - 6 * k - xs) / (40 * k), 0, 1) ** 2 * np.ones((h * p.ss, 1), np.float32), -0.34)
    spine = p.rect(g - 16*k, 0, g + 4*k, h)
    p.paint(spine, kit.leather(w, h, 42, (171, 35, 24), (66, 9, 14)))
    p.bevel(spine, 4*k, .58)
    p.paint(p.rect(g-10*k, 0, g-9*k, h), (222, 113, 58), .56)
    rings(p, g, k)
    # the sheet's top edge catches the light
    p.paint(p.rect(0, 0, g - 6 * k, 1), kit.IVORY, 0.8)
    return p.image(threshold=0.5)


def page_right(res):
    w, h, _, _ = layout.SPRITES[res][3, 0]
    k = layout.SCALE[res]
    p = kit.Pic(w, h)
    sheet = p.rect(0, 0, w, h)
    p.paint(sheet, kit.stock(w, h, 51, (227,221,194)))
    xs = (np.arange(w * p.ss, dtype=np.float32) / p.ss)[None, :]
    p.tone(np.clip(1 - xs / (44 * k), 0, 1) ** 2 * np.ones((h * p.ss, 1), np.float32), -0.3)
    p.paint(p.rect(0, 0, 2*k, h), BINDING[1], .85)
    rings(p, 0, k)
    # Close Page supplies the fold on pages which can be turned.
    return p.image(threshold=0.5)


def strip(res, file):
    """A row of four index tabs on the cover's top edge (none pressed)."""
    w, h, _, _ = layout.SPRITES[res][file, 0]
    row = Image.new('RGBA', (w, h))
    y = layout.TAB_Y[res]
    for i in range(len(layout.TAB_ICONS[file])):
        tw, th, ox, _ = layout.SPRITES[res][file, i + 1]
        x = layout.TAB_X[res][i] + ox
        row.paste(paintings.tab(res, 2*file+i, tw-2, th-3, False), (x+1, y+3))
    return row


def tab_pressed(res, file, i):
    """The selected tab covers its resting tile in the strip exactly.

    The original's pressed sprite only recolours the rim and brightens the
    picture; its outline matches the resting tab's. Keep the strip's (1, 3)
    inset so the selection no longer grows three pixels upwards.
    """
    w, h, _, _ = layout.SPRITES[res][file, i]
    tile = Image.new('RGBA', (w, h))
    tile.paste(paintings.tab(res, 2*file+i-1, w-2, h-3, True), (1, 3))
    return tile


def help_button(res, pressed):
    """A cast brass hook and separate round stop. Keep the whole button box."""
    w, h, _, _ = layout.SPRITES[res][2, 122 if pressed else 121]
    k = layout.SCALE[res]
    p = kit.Pic(w, h, ss=6)
    # The compact newspaper covers the bottom seven rows of this frame.
    # Round off the shoulder before bringing the stroke down to the stop.
    path = [(15, 13), (16, 10), (18, 7.5), (21, 6), (25, 5.5),
            (29, 5.8), (32, 7), (34.5, 9.5), (35.5, 13), (35, 16),
            (33, 18.5), (30, 20.5), (27, 22.5), (25, 24.5), (24, 27.5)]
    shift = .85 if pressed else 0

    def metal(extra):
        hook = p.stroke([(x*k, (y+shift)*k) for x, y in path], (6+2*extra)*k)
        dot = p.circle(24*k, (39.5+shift)*k, (3.5+extra)*k)
        return np.maximum(hook, dot)

    rim = metal(1.4)
    shadow = kit.shifted(rim, round(k*p.ss), round((.8 if pressed else 1.3)*k*p.ss))
    p.paint(kit.box_blur(shadow, .65*k*p.ss), (58, 29, 19), .7)
    p.paint(rim, (77, 42, 23))
    p.paint(metal(.65), (190, 121, 48))
    face = metal(0)
    light = (255, 255, 241) if pressed else (249, 211, 131)
    centre = (255, 242, 190) if pressed else (226, 169, 83)
    shade = (255, 198, 100) if pressed else (151, 83, 28)
    p.paint(face, kit.brushed(w, h, 86, light, centre, shade))
    p.bevel(face, 2.4*k, .48)
    p.tone(p.circle(23*k, (38.5+shift)*k, 1.7*k), .7)
    return p.image(threshold=.39)


def help_stock(res, pressed):
    """The former plate still contributes the same colours to the shared book palette."""
    w, h, _, _ = layout.SPRITES[res][2, 122 if pressed else 121]
    k = layout.SCALE[res]
    p = kit.Pic(w, h)
    body = p.rect(0, 0, w, h, 6 * k)
    p.paint(body, kit.leather(w, h, 81, *BINDING))
    inner = kit.brass_frame(p, 0, 0, w, h, 3 * k, 82, 6 * k)
    if pressed:
        p.tone(body, -0.2)
        p.bevel(1 - inner, 2 * k, 0.5, inside=inner)
    image = p.image(threshold=0.5)
    art = paintings.cell('buttons', res, int(pressed))
    image.paste(art, ((w-art.width)//2, 3))
    return image


def streets_button(res, pressed, size=None):
    w, h = size or layout.SPRITES[res][2, 124 if pressed else 123][:2]
    if 'insert-corner_office' in enamel.ART:
        source = enamel.ART['insert-corner_lit' if pressed else 'insert-corner_office']
        # Keep the same silhouette when the lights come on.
        button = Image.new('RGBA', (w, h))
        if res == '640':
            # The compact building stands on the foot of its cell, 37 rows tall, where the original's does on its
            # screens (rows 12..49 of a 41 x 53 cell). Higher up it met the last key of the map strip above it.
            shot = ImageOps.contain(source.crop(source.getbbox()), (w-4, 37), Image.Resampling.LANCZOS)
            button.paste(shot, ((w-shot.width)//2, h-4-shot.height))
            return button
        shot = ImageOps.contain(source.crop(source.getbbox()), (w-4, h-4), Image.Resampling.LANCZOS)
        button.paste(shot, ((w-shot.width)//2, (h-shot.height)//2))
        return button
    # The common record at +0x15E reuses the up sprite for its third state.
    image = paintings.cell('buttons', res, 2 + int(pressed))
    if image.size[0] == w and image.size[1] > h:
        # the compact streets frame keeps only the cell's foot, where the building stands
        image = image.crop((0, image.height - h, w, image.height))
    if image.size != (w, h):
        raise ValueError('Wrong size for the start-of-week button')
    return mixed.action(7, image, dim=pressed)


CARS = {'sedan': (58, 60, 62), 'coupe': (196, 184, 150), 'delivery': (110, 84, 50)}


def side_portrait(name, image, *, rail=False):
    """Change only the cloth; retain the old print for palette training."""
    mixed.references[name] = image.copy()
    # Resting faces are on one long rail; pressed ones have their own frames.
    slots = pieces.rail_slots(*image.size, 30) if rail else [(0, 0, *image.size)]
    for x, y, w, h in slots:
        rim, left, n = pieces.side_socket(w, h)
        image.paste(backdrop(n).convert('RGBA'), (x+left, y+int(rim)), enamel.hat_ground(n))


# The bank's statement and slips, the options board and its slider rail are printed on khaki card, not ivory.
KHAKI = {22: (15, 26, 27, 32, 33, 46)}


def khaki(image, dark=(74, 72, 40), light=(222, 216, 166)):
    """Reprint a picture's shading on olive-khaki stock (alpha unchanged)."""
    rgb = np.asarray(image.convert('RGB'), np.float32) / 255
    lum = np.clip((rgb @ np.array([.3, .59, .11], np.float32) - .25) / .72, 0, 1)[..., None]
    out = np.array(dark, np.float32) * (1 - lum) + np.array(light, np.float32) * lum
    # keep strong inks (red marks, dark rules) close to their own hue
    sat = (rgb.max(axis=2) - rgb.min(axis=2))[..., None]
    out = out * (1 - np.clip(sat * 2.5 - .5, 0, 1)) + rgb * 255 * np.clip(sat * 2.5 - .5, 0, 1)
    result = Image.fromarray(np.uint8(np.clip(out, 0, 255)), 'RGB').convert('RGBA')
    result.putalpha(image.getchannel('A'))
    return result


def handover(w, h, seed, subject, direction):
    """A pistol or a car laid over a black ring on speckled stone, a red arrow through both: hand over (right)
    or take back (left)."""
    p = kit.Pic(w, h)
    p.paint(p.full(), kit.stock(w, h, seed, (220, 204, 178), (150, 132, 108)))
    cx, cy, r = w/2, h*.5, h*.47
    p.paint(p.circle(cx, cy, r), (234, 224, 200))
    p.paint(p.ring(cx, cy, r, r*.78), (30, 26, 24))
    sign = -1 if direction == 'left' else 1
    tip, base = cx + sign*w*.48, cx + sign*w*.30
    arrow = np.clip(p.rect(min(cx - sign*w*.32, base), cy - h*.11, max(cx - sign*w*.32, base), cy + h*.11)
                    + p.poly([(tip, cy), (base, cy - h*.25), (base, cy + h*.25)]), 0, 1)
    p.paint(arrow, (204, 32, 26))
    p.bevel(arrow, 1.2, .5)
    image = p.image()
    art = enamel.ART.get('pistol' if subject == 'pistol' else 'showroom-badge')
    if art is not None:
        art = art.crop(art.getbbox())
        if subject == 'pistol':
            art = art.rotate(-38, Image.Resampling.BICUBIC, expand=True)
            box = (round(w*.62), round(h*1.05))
        else:
            # the olive-drab saloon of the lawyer's list
            rgb = np.asarray(art, np.float32)
            rgb[..., :3] *= np.array([.86, .92, .52], np.float32)
            art = Image.fromarray(np.uint8(np.clip(rgb, 0, 255)), 'RGBA')
            box = (round(w*.66), round(h*.80))
        art = ImageOps.contain(art.crop(art.getbbox()), box, Image.Resampling.LANCZOS)
        shade = Image.new('RGBA', art.size, (20, 14, 10, 0))
        shade.putalpha(art.getchannel('A').point(lambda a: a*100//255))
        x, y = (w - art.width)//2, (h - art.height)//2 + (round(h*.08) if subject == 'pistol' else 0)
        image.alpha_composite(shade, (x+1, y+1))
        image.alpha_composite(art, (x, y))
    image.putalpha(255)
    return image


def alertkey(w, h, seed, pressed):
    """A round key on speckled stone: a white exclamation mark over a red turn-around arrow that ends in an
    orange head; pressed, a red ring runs round the rim."""
    p = kit.Pic(w, h)
    p.paint(p.full(), kit.stock(w, h, seed, (220, 204, 178), (150, 132, 108)))
    p.bevel(p.full(), 1.5, .45)
    cx, cy, r = w/2, h/2, w*.44
    face = p.circle(cx, cy, r)
    p.shadow(face, 1, 1, 1.5, .4)
    p.paint(face, kit.stock(w, h, seed + 1, (214, 200, 176), (170, 154, 128)))
    p.paint(p.ring(cx, cy, r, r - max(1.5, w*.07)), (34, 40, 30))
    a, width = w*.29, max(2.5, w*.12)
    box = (cx - a, cy - a, cx + a, cy + a)
    p.paint(p.arc(*box, 300, 60, width), (196, 30, 24))
    p.paint(p.arc(*box, 60, 140, width), (226, 92, 28))
    p.paint(p.arc(*box, 190, 245, width), (196, 30, 24))
    ang = math.radians(150)
    hx, hy = cx + a*math.cos(ang), cy + a*math.sin(ang)
    head = p.poly([(hx - w*.17, hy + h*.01), (hx + w*.05, hy - h*.12), (hx + w*.06, hy + h*.13)])
    p.paint(head, (240, 128, 32))
    p.bevel(head, 1, .4)
    bar = p.rect(cx - w*.06, h*.10, cx + w*.06, h*.46, w*.03)
    dot = p.rect(cx - w*.075, h*.51, cx + w*.075, h*.64)
    for m in (bar, dot):
        p.paint(np.clip(box_grow(m, p, 1.2), 0, 1), (20, 18, 16))
    p.paint(bar, (250, 248, 240))
    p.paint(dot, (250, 248, 240))
    p.paint(dot * p.rect(cx - w*.03, h*.545, cx + w*.03, h*.605), (20, 18, 16))
    if pressed:
        p.paint(p.ring(cx, cy, r + w*.02, r - w*.05), (226, 20, 16))
    image = p.image()
    image.putalpha(255)
    return image


def box_grow(mask, p, px):
    """The mask grown by about px output pixels."""
    b = kit.box_blur(mask, px * p.ss)
    return np.clip(b * 4, 0, 1)


def page_sprite(res, file, index, w, h, portraits=None):
    """One catalog sprite at its exact size (the same recipe in both sets)."""
    enamel.BAIZE = file == 4
    try:
        image = _page_sprite(res, file, index, w, h, portraits)
    finally:
        enamel.BAIZE = False
    i800 = layout.index_800(res, file, index)
    if i800 in KHAKI.get(file, ()):
        image = khaki(image)
    if (file, i800) == (22, 33):
        image = sound_marks.rail_marks(image, 22033)
    return image


def _page_sprite(res, file, index, w, h, portraits=None):
    with edges.on(edges.ground(res, file, index)):
        return _recipe(res, file, index, w, h, portraits)


def _recipe(res, file, index, w, h, portraits):
    e = catalog.entry(file, layout.index_800(res, file, index), w, h, res)
    kind, args = e[0], e[1:]
    seed = 1000 * file + layout.index_800(res, file, index)
    P = pieces
    def key(width, height, number, *subject):
        # The two-pixel rim takes up more of a compact key. Lift the
        # small rail and its pressed inserts together, leaving alpha intact.
        tile = P.tile(width, height, number, *subject)
        if file == 4 and res == '640':
            return ImageEnhance.Brightness(tile).enhance(1.15)
        return tile

    if kind == 'tile':
        if 41 <= seed <= 60 or 9002 <= seed <= 9021 or 13002 <= seed <= 13013:
            return P.strip_tile(w, h, seed, *args)
        face = key(w, h, seed, *args)
        if file == 20 and args[0] in ('trend', 'chart', 'compare'):
            return mixed.chart({'trend': 5, 'chart': 6, 'compare': 7}[args[0]], face, args[1] == 'p')
        if 6 <= seed <= 11:
            return mixed.control(args[0], face, args[1])
        return face
    if kind == 'resource':
        return P.resource_button(w, *args)
    if kind == 'offer-choice':
        return paintings.informant(w, h, res, *args)
    if kind == 'graph':
        return paintings.key(args[0], w, h, args[1])
    if kind == 'round':
        if 35 <= seed <= 40 or seed in (99, 100):
            return P.strip_button(w, h, seed, *args)
        face = P.round_button(w, h, seed, catalog.CARD_STOCK.get(args[0], args[0]), args[1])
        if file in (0, 2, 7, 9, 13, 16):
            return mixed.control(args[0], face, args[1], circular=True)
        return face
    if kind == 'maprail':
        # Centres from the spread's tool groups (pages.rs); the pressed sprite covers its own socket.
        # Each key sits on a stone tab of the cover; the tabs meet, and the red binding shows along their outer edge.
        lips, scale = kit.Pic(w, h), layout.SCALE[res]
        seats = [layout.map_socket(res, w, j) for j in range(len(args[0]))]
        for x, y, side in seats:
            top, foot = y-3.6*scale, y+side+3.6*scale
            lips.paint(lips.rect(-9, top, w, foot+.6, 8*scale), kit.flat(w, h, (112, 24, 20)))
            lip = lips.rect(-9, top, w-1.8*scale, foot, 8*scale)
            lips.paint(lip, kit.stock(w, h, seed, (188, 177, 156), (150, 139, 120)))
            lips.bevel(lip, 2.4*scale, .6)
        row = lips.image(threshold=.5)
        for j, name in enumerate(args[0]):
            x, y, side = seats[j]
            mark = key(side,side,seed+j,name)
            row.paste(mark, (x,y),mark)
        return row
    if kind == 'skillrail':
        return skills.rail(w, h)
    if kind == 'skillcut':
        return skills.tile(args[0], w, pressed=True)
    if kind == 'stack':
        return P.stack(w, h, seed, *args)
    if kind == 'rail':
        return P.rail(w, h, seed)
    if kind == 'sidetab':
        return P.side_tab(w, h, seed, *args)
    if kind == 'paper':
        return P.paper(w, h, seed, *args)
    if kind == 'pad':
        if args == ('file',) and 'insert-deck' in enamel.ART:
            deck = enamel.ART['insert-deck'].resize((w, h), Image.Resampling.LANCZOS)
            enamel.place(deck, 'scales', int(.70*w), int(.58*h), int(.19*h))
            return edges.key(deck)
        return stationery.pad(w, h, seed, *args)
    if kind == 'clipping':
        return clippings.page(args[0], w, h, seed, res)
    if kind == 'merchandise':
        return stationery.merchandise(w, h, *args)
    if kind == 'photo':
        return P.photo(w, h, seed, *args)
    if kind == 'clip':
        return P.clip_sprite(w, h, seed)
    if kind == 'slabdigit':
        # a numeral cut in a small stone slab
        p = kit.Pic(w, h)
        p.paint(p.full(), kit.stock(w, h, seed, (214, 204, 180), (160, 148, 124)))
        p.bevel(p.full(), 1, .4)
        slab = p.image()
        slab.alpha_composite(P.digit(w, h, seed, args[0], 'gold'))
        slab.putalpha(255)
        return slab
    if kind == 'spare':
        # A spare cell the pages never show: a flat fill, as in the original set.
        return Image.new('RGBA', (w, h), (250, 160, 0, 255))
    if kind == 'clear':
        # Keep the frame and hit box without painting over the underlying page.
        return Image.new('RGBA', (w, h))
    if kind == 'tax':
        return P.tax_paper(w, h, seed, *args)
    if kind == 'close':
        return P.round_button(w, h, seed, 'cross')
    if kind == 'curl':
        return P.curl(w, h, seed, *args)
    if kind == 'selection':
        return P.selection(w, h, seed)
    if kind == 'outline':
        return P.outline(w, h, seed)
    if kind == 'panel':
        if (file, index) == (1, 27):
            return P.clip_back(w, h, seed)
        return P.panel(w, h, seed)
    if kind == 'tender':
        # The window bank stays compact at both resolutions (0x4765C0).
        return paintings.tender(w, h, '640' if file == 27 else res, *args,
                                studio=enamel.ART.get('extension-tender', mixed.clip))
    if kind == 'filters':
        return P.filters(w, h, seed, *args)
    if kind == 'clasp':
        return P.clasp(w, h, seed)
    if kind == 'board':
        return P.clipboard(w, h, seed)
    if kind == 'card':
        return P.card(w, h, seed, *args)
    if kind == 'star':
        return P.star(w, h, seed, *args)
    if kind == 'pie':
        return paintings.gauge(w, h, *args)
    if kind == 'bar':
        return P.bar(w, h, seed, *args)
    if kind == 'digit':
        return P.digit(w, h, seed, *args)
    if kind == 'casekey':
        out = Image.new('RGBA', (w, h))
        if args[1] != 'b':
            side = min(w-4, h-4, 22)
            mark = P.arrow(side, side, seed, *args)
            out.paste(mark, (1, (h-side)//2))
        return out
    if kind == 'arrow':
        if seed in (18023, 18026):
            return Image.new('RGBA', (w, h))
        return P.arrow(w, h, seed, *args)
    if kind == 'number':
        return P.number_badge(w, h, seed, *args)
    if kind == 'scene':
        if (file, index) == (25, 2) and 'insert-informant' in enamel.ART:
            scene = enamel.ART['insert-informant'].resize((w, h), Image.Resampling.LANCZOS)
            # Feather the right edge into the stationery, not the live controls.
            edge = Image.linear_gradient('L').rotate(90).resize((w, h))
            edge = edge.point(lambda v: max(0, v-208)*5)
            return Image.composite(Image.new('RGBA', (w, h), kit.CARD), scene, edge)
        if args == ('house',) and 'insert-vacant' in enamel.ART:
            return enamel.ART['insert-vacant'].resize((w, h), Image.Resampling.LANCZOS)
        if args == ('jail',):
            return card_art.bars(w, h, portraits)
        if args == ('city',):
            if 'book-city' in enamel.ART:
                return enamel.ART['book-city'].resize((w, h), Image.Resampling.LANCZOS)
            city = kit.Pic(480,240)
            skyline(city, seed, 214)
            return city.image().resize((w,h), Image.Resampling.BOX)
        return P.scene(w, h, seed, *args)
    if kind == 'plate':
        return P.plate(w, h, seed, kit.IVORY, *args)
    if kind == 'scrap':
        return P.paper(w, h, seed, tone=(214, 150, 140) if args else kit.PAPER)
    if kind == 'side':
        picture = enamel.weapon(w, h, *args)
        if picture is not None:
            return picture
        if args[0] == 'twins':
            pistol = pieces_side('pistol')
            pair = Image.new('RGBA', (w, h))
            half = pistol.resize((w//2, h), Image.Resampling.NEAREST)
            pair.paste(half, (0, 0))
            pair.paste(half.transpose(Image.Transpose.FLIP_LEFT_RIGHT), (w-half.width, 0))
            return pair
    if kind in ('side', 'car'):
        if kind == 'car':
            photo = enamel.vehicle(*args, w, h, market=16058 <= seed <= 16066)
            if photo is not None:
                return photo
        p = kit.Pic(w, h)
        shape = {'delivery': 'truck', 'coupe': 'sedan'}.get(args[0], args[0])
        P.side_view(p, shape, 1, 1, w - 2, h - 2, kit.INK, CARS.get(args[0]))
        return p.image(threshold=0.5)
    if kind == 'ledger':
        sheet = P.ledger(w,h,seed)
        if seed == 15001:
            # Punch the paper, revealing the actual rings on the right leaf.
            # The small ledger starts below its header, inset from the binding.
            dx, dy = (-7,-40) if res == '640' else (1,1)
            k = layout.SCALE[res]
            draw = ImageDraw.Draw(sheet)
            for i, row in enumerate(ring_rows(k)):
                # Leave a little paper under the first heading beside the top pair.
                end = dx + (19 if i == 0 else 24)*k
                for y in (row+dy-7*k, row+dy+7*k):
                    draw.rounded_rectangle((dx-10,y-4*k,end,y+6*k), 4*k, fill=(0,0,0,0))
        return sheet
    if kind == 'news':
        return broadsheet.piece(w, h, index, portraits)
    if kind == 'spread':
        return P.spread(w, h, seed, *args)
    if kind == 'marker':
        colour = P.GANG[args[0]] if args[0] is not None else (154, 164, 172)
        return card_art.marker(w, h, colour, above=index == 16)
    if kind == 'streets':
        return streets_button(res, args[0], (w, h))
    if kind == 'handover':
        return handover(w, h, seed, *args)
    if kind == 'backarrow':
        return P.back_arrow(w, h, seed, *args)
    if kind == 'alertkey':
        return alertkey(w, h, seed, *args)
    if kind == 'sound':
        name, state = args
        if state == 'grip':
            return sound_marks.grip(w, h, name, seed)
        return sound_marks.key(w, h, name, state == 'off', seed)
    if kind == 'flagcloth':
        return P.furled_flag(w, h, seed, args[0] % 2 == 0, faded=args[0] > 2)
    raise ValueError(f'no recipe {kind}')


def flag_sprite(index, w, h):
    """Leave the portrait frame visible between the folded ribbons, including the wider right sprites."""
    colour, rest = (index // 2) % 4, index // 8
    right = index % 2 == 1
    cloth = pieces.flag(42, h, 500 + index, pieces.GANG[colour], rest == 1, right)
    image = Image.new('RGBA', (w, h))
    image.paste(cloth, (5 if right else 1, 0))
    return image


# The front end -------------------------------------------------------------------------------------------------------

def skyline(p, seed, base_y, dim=1.0):
    """A night sky with deco searchlights and a stepped skyline; returns nothing."""
    w, h = p.w, p.h
    ys = (np.arange(h * p.ss, dtype=np.float32) / p.ss)[:, None] * np.ones((1, w * p.ss), np.float32)
    t = np.clip(ys / base_y, 0, 1)
    sky = (np.array(kit.NIGHT, np.float32) * (1 - t[..., None]) + np.array((58, 74, 78), np.float32) * t[..., None]) / 255
    p.rgb[:] = sky * dim
    p.a[:] = 1
    xs = (np.arange(w * p.ss, dtype=np.float32) / p.ss)[None, :]
    ang = np.arctan2(ys - base_y, xs - w / 2)
    rays = (np.floor((ang + math.pi) / (math.pi / 18)) % 2 == 0) & (ys < base_y)
    p.tone(rays * 0.06 * dim, 1.0)
    for sx, tilt in ((90, 0.42), (560, -0.36)):
        beam = np.abs((xs - sx) - (ys - h) * tilt) < (h - ys) * 0.05 + 2
        p.tone(kit.box_blur(beam.astype(np.float32), 6 * p.ss) * (ys < base_y + 40) * 0.13 * dim, 1.0)
    rng = seed
    x = -10.0
    k = 0
    blocks = ([], [])
    spires = []
    windows = []
    def rand():
        nonlocal rng
        rng = (rng * 1103515245 + 12345) & 0x7FFFFFFF
        return rng >> 8
    while x < w:
        bw = 22 + rand() % 34
        bh = 40 + rand() % 120 + (70 if k % 5 == 2 else 0)
        top = base_y + 40 - bh
        shade = blocks[k % 2]
        shade.append((x, top, x + bw, h))
        steps = 1 + rand() % 3
        for s in range(1, steps + 1):
            shade.append((x + bw * 0.18 * s, top - 10 * s, x + bw * (1 - 0.18 * s), top))
        if k % 5 == 2:
            spires.append([(x + bw / 2 - 3, top - 10 * steps), (x + bw / 2 + 3, top - 10 * steps), (x + bw / 2, top - 10 * steps - 34)])
        for wy in range(int(top) + 6, base_y + 60, 7):
            for wx in range(int(x) + 4, int(x + bw) - 4, 6):
                if rand() % 100 < 18:
                    windows.append((wx, wy, wx + 2, wy + 3))
        x += bw + rand() % 4
        k += 1
    for shade, colour in zip(blocks, ((22, 28, 36), (16, 22, 30))):
        mask = p.rects(shade)
        if colour == (22, 28, 36):
            mask = np.maximum(mask, p.polys(spires))
        p.paint(mask, tuple(int(c * dim) for c in colour))
    p.paint(p.rects(windows), tuple(int(c * dim) for c in (236, 196, 108)), 0.85)


def menu_main():
    return tabletop.menu('main')


def menu_page(page='page'):
    return tabletop.menu(page)


def menu_button(i):
    face = menu_face(i)
    w, h = face.size
    # Keep the brushed face and a narrow rolled lip in the same rounded mask.
    rim = ImageDraw.Draw(face)
    rim.line((2, 0, w-3, 0), '#e5d8bb' if layout.MENU_BUTTONS[i][2] != 'disabled' else '#a49b89')
    rim.line((2, h-1, w-3, h-1), '#85745e')
    return soften(face, cut=2)


def menu_face(i):
    w, h, recipe = layout.MENU_BUTTONS[i]
    # Leave the full width for the live label.
    if enamel.ART and recipe in ('plate', 'disabled', 'pressed'):
        return enamel.plaque(w, h, recipe)
    silver = ((157,153,141), (139,133,120), (120,116,105)) if recipe == 'disabled' else (
        (235,226,198), (211,204,184), (184,175,154))
    p = kit.Pic(w, h, kit.brushed(w, h, 100+i, *silver))
    if recipe in ('check', 'cross'):
        # The option itself is a mark, not a small badge inside another key.
        face = p.image()
        mark = decisions.stamp(min(w, h) - 2, tick=recipe == 'check')
        face.alpha_composite(mark, ((w-mark.width)//2, (h-mark.height)//2))
        return face
    if recipe in ('male', 'female', 'left', 'right'):
        side = h - 2 if recipe not in ('male', 'female') else h - 8
        ink = (178, 22, 16) if recipe in ('left', 'right') else (19, 16, 14)
        if recipe in ('left', 'right'):
            pieces.arrow_shape(p, recipe, 5, 4, w-10, h-8, kit.LACQUER_RED, (92, 18, 12))
        elif not enamel.stamp(p, recipe, (w-side)/2, (h-side)/2, side):
            kit.pictogram(p, recipe, (w - side) / 2, (h - side) / 2, side, ink, ink, kit.IVORY)
    elif recipe in ('bust', 'bust_hat'):
        return pieces.tile(w, h, 120 + i, 'hat' if recipe == 'bust_hat' else 'bare')
    elif recipe == 'badge':
        kit.deco_corners(p, 3, 3, w - 3, h - 3, 6, kit.BRASS_DARK, 1)
    return p.image(threshold=0.5)


# Sheets ---------------------------------------------------------------------------------------------------------------

ICONS = (*layout.TAB_ICONS[0], *layout.TAB_ICONS[2], 'query', 'tower',
         'male', 'female', 'left', 'right', 'check', 'cross', 'bust', 'bust_hat',
         'boot', 'sleep', 'promote', 'demote', 'dollar', 'cabinet', 'grave', 'jail', 'walker', 'fist', 'pistol', 'tommy',
         'knife', 'bomb', 'door', 'car', 'truck', 'house', 'cuffs', 'bribe', 'rope', 'fire', 'star', 'badge', 'bowl', 'note',
         'disc', 'trophy', 'play', 'stop', 'coin', 'zoom', 'exclaim', 'document', 'ship', 'fedora')


def icon_sheet():
    cell, cols = 72, 9
    rows = -(-len(ICONS) // cols)
    p = kit.Pic(cell * cols, cell * rows, kit.paper(cell * cols, cell * rows, 3, kit.IVORY))
    for n, name in enumerate(ICONS):
        x, y = (n % cols) * cell, (n // cols) * cell
        pieces.icon(p, name, x + 8, y + 8, cell - 16, kit.INK, kit.LACQUER_RED, kit.CARD)
    return p.image().convert('RGB')


def pieces_sheet():
    """The page recipes side by side: tile states, round buttons, rail, side tabs, gauges, bar, digits, arrows, card,
    paper, photo frame, vignette, side views, flags and the board."""
    P = pieces
    items = [P.tile(40, 40, 1, 'boot', 'n'), P.tile(40, 40, 1, 'boot', 'p'), P.tile(40, 40, 1, 'boot', 'b'),
             P.round_button(40, 40, 2, 'document', 'n'), P.round_button(40, 40, 2, 'document', 'p'), P.round_button(40, 40, 2, 'document', 'b'),
             P.rail(30, 160, 3), P.side_tab(44, 63, 4, True), P.side_tab(44, 63, 4, False),
             *[paintings.gauge(43, 44, k, 12) for k in (0, 3, 6, 9, 12)], P.bar(120, 20, 6, 2, 4), P.digit(80, 22, 7, digits, 'gold'),
             P.arrow(20, 50, 8, 'up'), P.arrow(20, 50, 8, 'down'), P.number_badge(36, 36, 9, 7), P.card(160, 100, 10),
             P.paper(120, 140, 11, True, 'left'), P.photo(100, 100, 12, True), P.scene(100, 100, 13, 'rope'),
             *[pieces_side(k) for k in ('tommy', 'shotgun', 'revolver', 'sedan', 'truck')],
             *[P.flag(48, 64, 14, P.GANG[c], c % 2 == 1, False) for c in range(4)], P.clipboard(180, 170, 15)]
    w = 760
    x = y = rh = 0
    pos = []
    for im in items:
        if x + im.width > w - 8:
            x, y, rh = 0, y + rh + 8, 0
        pos.append((x + 8, y + 8))
        x += im.width + 8
        rh = max(rh, im.height)
    sheet = kit.Pic(w, y + rh + 16, kit.wood(w, y + rh + 16, 16)).image()
    for im, (px, py) in zip(items, pos):
        sheet.paste(im, (px, py), im)
    return sheet.convert('RGB')


def pieces_side(kind):
    p = kit.Pic(140, 56)
    shape = 'sedan' if kind.startswith('sedan') else kind
    pieces.side_view(p, shape, 1, 1, 138, 54, kit.INK, CARS.get(kind))
    return p.image(threshold=0.5)


def kit_sheet():
    w, h = 760, 420
    p = kit.Pic(w, h, kit.wood(w, h, 1))
    kit.panel(p, 16, 16, 260, 196, 2)
    inner = kit.brass_frame(p, 280, 16, 470, 196, 8, 3)
    p.paint(inner, kit.paper(w, h, 4))
    kit.deco_corners(p, 296, 32, 454, 180, 18, kit.BRASS_DARK, 1.4)
    for j, state in enumerate(('normal', 'pressed', 'disabled')):
        kit.plate(p, 490, 24 + 34 * j, 690, 48 + 34 * j, 5 + j, state=state)
    kit.tab(p, 490, 128, 576, 177, 'trio', 6)
    kit.tab(p, 584, 128, 670, 177, 'chart', 7, pressed=True)
    kit.scrollbar(p, 710, 20, 732, 196, 8)
    kit.clipboard(p, 16, 214, 196, 404, 9)
    kit.card(p, 216, 224, 400, 340, 10)
    g = 46
    for n, name in enumerate(ICONS[:10]):
        x, y = 420 + (n % 5) * (g + 20), 220 + (n // 5) * (g + 30)
        kit.tab(p, x, y, x + g + 12, y + g, name, 20 + n)
    return p.image().convert('RGB')


def render(out, portraits=None, blender='blender'):
    out = pathlib.Path(out)
    mixed.prepare(blender, enamel.ART.get('extension-tender', mixed.clip))
    mixed.references.clear()
    pictures = {}
    for res in layout.SETS:
        pictures[layout.book_name(res)] = book(res)
        for file, stock in ((1, page_left(res)), (3, page_right(res))):
            name = layout.sprite_name(res, file, 0)
            mixed.references[name] = stock
            pictures[name] = bind_page(stock, res, file)
        for file in (0, 2):
            name = layout.sprite_name(res, file, 0)
            pictures[name] = mixed.draw(name, strip, res, file)
            for i in range(1, 5):
                name = layout.sprite_name(res, file, i)
                pictures[name] = mixed.draw(name, tab_pressed, res, file, i)
        for idx, pressed in ((121, False), (122, True)):
            name = layout.sprite_name(res, 2, idx)
            pictures[name] = help_button(res, pressed)
            # Unlike mixed inserts this replacement has a new transparent mask.
            sample = out / 'palette' / name
            sample.parent.mkdir(parents=True, exist_ok=True)
            help_stock(res, pressed).save(sample)
        for idx, pressed in ((123, False), (124, True)):
            name = layout.sprite_name(res, 2, idx)
            pictures[name] = mixed.draw(name, streets_button, res, pressed)
            if 'insert-corner_office' in enamel.ART:
                for file, frame in ((2, idx), (18, 27 + int(pressed))):
                    key = layout.sprite_name(res, file, frame)
                    cell = paintings.cell('buttons', res, 2 + int(pressed))
                    w, h = layout.size_of(key)
                    if cell.size != (w, h):
                        # the compact streets frame keeps only the cell's foot, where the building stands
                        cell = cell.crop((0, cell.height - h, w, cell.height))
                    cell.save(out / 'palette' / key)
    surface = enamel.desk_surface(blender)
    pictures[layout.DESK_NAME] = desk(surface, pictures[layout.book_name('800')])
    pictures[layout.MENU_MAIN_NAME] = menu_main()
    pictures[layout.MENU_PAGE_NAME] = menu_page()
    for i in range(len(layout.MENU_BUTTONS)):
        pictures[layout.menu_button_name(i)] = menu_button(i)
    for res in layout.SETS:
        for (file, index), (w, h, _, _) in layout.page_sprites(res).items():
            name = layout.sprite_name(res, file, index)
            pictures[name] = mixed.draw(name, page_sprite, res, file, index, w, h, portraits)
            if file == 21 and index == 0:
                pieces.spread(w, h, 21000, legend=True, sample=True).save(out / 'palette' / name)
            if file == 0 and 'hat' in enamel.ART:
                frame = layout.index_800(res, file, index)
                if frame == 30 or 63 <= frame <= 70:
                    side_portrait(name, pictures[name], rail=frame == 30)
        # As with Help, keep the palette samples separate from the new key
        # silhouettes. They need neither a stock mask nor error diffusion.
        for file, index, key in fittings.frames(res):
            name = layout.sprite_name(res, file, index)
            sample = out / 'palette' / name
            sample.parent.mkdir(parents=True, exist_ok=True)
            mixed.references.pop(name, pictures[name]).save(sample)
            pictures[name] = key
    if layout.flags_covered():
        for index, (w, h, _, _) in layout.flags().items():
            pictures[layout.flag_name(index)] = flag_sprite(index, w, h)
    assert set(pictures) == set(layout.all_names())
    pictures[layout.DESK_WIDE_NAME] = surface
    pictures.update(mixed.street_set(city.render))
    for page in layout.MENU_PAGES.values():
        pictures[layout.menu_page_name(page)] = menu_page(page)
    for name, image in pictures.items():
        assert image.size == layout.size_of(name), (name, image.size)
        path = out / name
        path.parent.mkdir(parents=True, exist_ok=True)
        image.save(path)
    for res in layout.SETS:
        w, h = layout.page_sprites(res)[1, 3][:2]
        # the empty star must have the very edge of the full one it stands beside
        with edges.on(edges.ground(res, 1, 3)):
            pieces.star(w, h, 1003, empty=True).save(out / res / 'star-outline.png')
        card_art.shadow(pictures[layout.sprite_name(res, 0, 28)]).save(out / res / 'jail-shadow.png')
    import key_print
    import order_print
    import scene_print
    key_print.save(out, enamel.ART)
    order_print.save(out, enamel.ART)
    scene_print.save(out, enamel.ART)
    mixed.save(out)
    (out / 'boxed-pay').write_bytes(b'')
    credit = out / 'office-credits.md'
    if enamel.OFFICE_CREDIT:
        credit.write_bytes(enamel.OFFICE_CREDIT)
    else:
        credit.unlink(missing_ok=True)
    credits = out / 'weapon-credits.md'
    if enamel.WEAPON_ART:
        sources = pathlib.Path(__file__).resolve().parents[1] / 'blender' / 'third_party'
        credits.write_text('\n'.join(p.read_text(encoding='utf8') for p in
                                     sorted(sources.glob('*/ATTRIBUTION.md'))), encoding='utf8')
    else:
        credits.unlink(missing_ok=True)
    icon_sheet().save(out / 'icon-sheet.png')
    kit_sheet().save(out / 'kit-sheet.png')
    pieces_sheet().save(out / 'pieces-sheet.png')
    return pictures


if __name__ == '__main__':
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('out')
    parser.add_argument('--portrait-pngs', type=pathlib.Path, help='Use our portrait strips for the press photos')
    parser.add_argument('--studio', type=pathlib.Path, help='Castings from the interface studio')
    parser.add_argument('--blender', default='blender', help='Blender 5.2 to render missing book masters')
    args = parser.parse_args()
    enamel.load(args.studio)
    render(args.out, args.portrait_pngs, args.blender)
