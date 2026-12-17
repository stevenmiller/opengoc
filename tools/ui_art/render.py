#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Draw the interface kit's pictures into a folder of RGBA PNGs (no game data is read).

    python tools/ui_art/render.py <png-directory>

Then: python tools/make_art_pack.py <pack> --ui-pngs <png-directory>. The folder also gets kit-sheet.png and
icon-sheet.png, which show the shared pieces; the pack builder does not read them.
"""
import math
import pathlib
from string import digits
import sys

import numpy as np
from PIL import Image

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import catalog  # noqa: E402
import illustrations  # noqa: E402
import kit  # noqa: E402
import layout  # noqa: E402
import pieces  # noqa: E402
import tabletop  # noqa: E402

BINDING = ((169, 35, 23), (49, 12, 10))


# The organiser ------------------------------------------------------------------------------------------------------

def book(res):
    """Ox-blood binding on a tawny blotter, a block of cream pages."""
    w, h = layout.BOOK[res]
    k = layout.SCALE[res]
    p = kit.Pic(w, h, kit.leather(w, h, 11, (182, 136, 67), (69, 45, 22)))
    edge = p.rect(9*k, 23*k, w-9*k, h-16*k, 9*k)
    p.shadow(edge, 3*k, 4*k, 4*k, .7)
    p.paint(edge, kit.leather(w, h, 12, *BINDING))
    p.bevel(edge, 4*k, .5)
    # gold-tooled double rule round the cover
    for inset, width in ((19 * k, 0.9 * k),):
        p.paint(np.clip(p.rect(inset, inset, w - inset, h - inset) - p.rect(inset + width, inset + width, w - inset - width, h - inset - width), 0, 1),
                kit.BRASS, 0.85)
    kit.deco_corners(p, 20 * k, 20 * k, w - 20 * k, h - 20 * k, 26 * k, kit.BRASS, 1.3 * k)
    # brass corner protectors
    c = 14 * k
    for pts in (((0, 0), (c, 0), (0, c)), ((w, 0), (w - c, 0), (w, c)), ((0, h), (c, h), (0, h - c)), ((w, h), (w - c, h), (w, h - c))):
        m = p.poly(pts)
        p.paint(m, kit.brushed(w, h, 12))
        p.bevel(m, 2 * k, 0.6)
    x0, y0, x1, y1 = (v * k for v in layout.PAGES)
    xr = layout.RIGHT_PAGE * k
    block = p.rect(x0 - 2 * k, y0 - 2 * k, x1 + 9 * k, y1 + 8 * k, 3 * k)
    p.shadow(block, 4 * k, 5 * k, 7 * k, 0.6)
    # The first leaves peek out from under the book on both sides of the spread.
    for j in range(4):
        dx = (19-4*j)*k
        leaf = p.rect(x0-dx, y0+dx/3, x1+dx, y1-dx/3, 3*k)
        p.paint(leaf, (123+22*j, 112+22*j, 93+21*j))
        p.bevel(leaf, 2*k, .38)
    # stacked page edges
    p.paint(block, kit.paper(w, h, 13, kit.PAPER_SHADE, (186, 172, 140)))
    for j in range(6):
        p.paint(p.rect(x1 + j * 1.5 * k, y0 + 3 * k, x1 + j * 1.5 * k + 0.6 * k, y1 + 6 * k), (160, 146, 116), 0.6)
        p.paint(p.rect(x0 + 3 * k, y1 + j * 1.3 * k, x1 + 6 * k, y1 + j * 1.3 * k + 0.6 * k), (160, 146, 116), 0.6)
    pages = p.rect(x0, y0, x1, y1, 2 * k)
    # The uncovered stock doubles as newsprint on the front page and behind Resources.
    p.paint(pages, kit.paper(w, h, 14, (221,223,225), (160,164,178)))
    # the gutter between the pages
    xs = (np.arange(w * p.ss, dtype=np.float32) / p.ss)[None, :]
    gut = np.exp(-((xs - (xr - 6 * k)) / (10 * k)) ** 2) * np.ones((h * p.ss, 1), np.float32)
    p.tone(gut * pages, -0.06)
    image = p.image()
    for x, seed in ((55, 15), (641, 16)):
        column = pieces.newsprint(round(85*k),round(311*k),seed)
        image.paste(column,(round(x*k),round(264*k)))
    return image


def desk(book_image):
    """The 1024 x 768 desk with the 800 book on it."""
    w, h = layout.DESK
    p = kit.Pic(w, h, np.asarray(tabletop.desk_surface(w,h), dtype=np.float32) / 255)
    bx, by = layout.DESK_AT
    shadow = p.rect(bx, by, bx + 800, by + 600, 6)
    p.shadow(shadow, 8, 10, 12, 0.7)
    out = p.image().convert('RGB')
    out.paste(book_image.convert('RGB'), (bx, by))
    return out


def rings(p, x, ys, k):
    """The left sprite extends over the gutter even when there is no facing sheet."""
    metal = kit.brushed(p.w, p.h, 31, kit.BRASS_LIGHT, (133, 99, 46), (45, 36, 25))
    for y in ys:
        for dy in (-7*k, 7*k):
            cy = y+dy
            body = p.rect(x-27*k, cy-4*k, x+23*k, cy+4*k, 4*k)
            p.shadow(body, k, 3*k, 2*k, .65)
            p.paint(body, metal)
            p.bevel(body, 2*k, .7)
            p.paint(p.rect(x-23*k, cy-2*k, x+18*k, cy-k), kit.BRASS_LIGHT, .68)


def page_left(res):
    w, h, _, _ = layout.SPRITES[res][1, 0]
    k = layout.SCALE[res]
    g = layout.GUTTER[res]
    p = kit.Pic(w, h)
    sheet = p.rect(0, 0, g - 6 * k, h)
    p.paint(sheet, kit.paper(w, h, 41))
    xs = (np.arange(w * p.ss, dtype=np.float32) / p.ss)[None, :]
    p.tone(sheet * np.clip(1 - (g - 6 * k - xs) / (26 * k), 0, 1) ** 2 * np.ones((h * p.ss, 1), np.float32), -0.32)
    spine = p.rect(g - 6 * k, 0, g + 4 * k, h)
    p.paint(spine, kit.leather(w, h, 42, *BINDING))
    p.bevel(spine, 2 * k, 0.4)
    rings(p, g, (h * 0.07, h * 0.5, h * 0.93), k)
    # the sheet's top edge catches the light
    p.paint(p.rect(0, 0, g - 6 * k, 1), kit.IVORY, 0.8)
    return p.image(threshold=0.5)


def page_right(res):
    w, h, _, _ = layout.SPRITES[res][3, 0]
    k = layout.SCALE[res]
    p = kit.Pic(w, h)
    sheet = p.rect(0, 0, w, h)
    p.paint(sheet, kit.paper(w, h, 51, (231, 231, 221)))
    xs = (np.arange(w * p.ss, dtype=np.float32) / p.ss)[None, :]
    p.tone(np.clip(1 - xs / (30 * k), 0, 1) ** 2 * np.ones((h * p.ss, 1), np.float32), -0.3)
    p.paint(p.rect(0, 0, 4 * k, h), BINDING[1], 0.9)
    rings(p, 0, (h * 0.07, h * 0.5, h * 0.93), k)
    # a turned-down corner at the top right
    c = 18 * k
    p.paint(p.poly([(w - c, 0), (w, 0), (w, c)]), kit.LEATHER_DARK)
    fold = p.poly([(w - c, 0), (w, c), (w - c, c)])
    p.shadow(fold, -1 * k, 1 * k, 2 * k, 0.4)
    p.paint(fold, kit.paper(w, h, 52, kit.PAPER_SHADE))
    return p.image(threshold=0.5)


def strip(res, file):
    """A row of four index tabs on the cover's top edge (none pressed)."""
    w, h, _, _ = layout.SPRITES[res][file, 0]
    row = Image.new('RGBA', (w, h))
    y = layout.TAB_Y[res]
    for i, icon in enumerate(layout.TAB_ICONS[file]):
        tw, th, ox, _ = layout.SPRITES[res][file, i + 1]
        x = layout.TAB_X[res][i] + ox
        row.paste(illustrations.tab(tw-2, th-3, icon, 70+10*file+i, False), (x+1, y+3))
    return row


def tab_pressed(res, file, i):
    w, h, _, _ = layout.SPRITES[res][file, i]
    return illustrations.tab(w, h, layout.TAB_ICONS[file][i-1], 70+10*file+i-1, True)


def help_button(res, pressed):
    w, h, _, _ = layout.SPRITES[res][2, 122 if pressed else 121]
    k = layout.SCALE[res]
    p = kit.Pic(w, h)
    body = p.rect(0, 0, w, h, 6 * k)
    p.paint(body, kit.leather(w, h, 81, *BINDING))
    inner = kit.brass_frame(p, 0, 0, w, h, 3 * k, 82, 6 * k)
    r = min(w, h) * 0.38
    cx, cy = w / 2, h / 2
    medal = p.circle(cx, cy, r)
    p.shadow(medal, 1.5 * k, 2 * k, 2 * k, 0.5)
    p.paint(medal, kit.brushed(w, h, 83))
    p.bevel(medal, 2 * k, 0.6)
    face = p.circle(cx, cy, r - 3 * k)
    p.paint(face, kit.paper(w, h, 84, kit.IVORY if not pressed else kit.CARD))
    kit.pictogram(p, 'query', cx - r * 0.7, cy - r * 0.7, r * 1.4, kit.INK, kit.LACQUER_RED)
    if pressed:
        p.tone(body, -0.2)
        p.bevel(1 - inner, 2 * k, 0.5, inside=inner)
    return p.image(threshold=0.5)


def streets_button(res, pressed, size=None):
    w, h = size or layout.SPRITES[res][2, 124 if pressed else 123][:2]
    k = layout.SCALE[res] if size is None else min(w / 52, h / 58)
    p = kit.Pic(w, h)
    top = h * 0.24
    body = p.rect(0, top, w, h, 6 * k)
    p.paint(body, kit.leather(w, h, 91, *BINDING))
    inner = kit.brass_frame(p, 0, top, w, h, 3 * k, 92, 6 * k)
    side = h * 0.78
    tower = kit.Pic(w, h)
    kit.pictogram(tower, 'tower', (w - side) / 2, 0, side, kit.LACQUER, kit.BRASS_LIGHT if not pressed else kit.LACQUER_RED, kit.IVORY)
    p.shadow(tower.a, 2 * k, 2 * k, 2 * k, 0.5)
    p.rgb = p.rgb * (1 - tower.a[..., None]) + tower.rgb * tower.a[..., None]
    p.a = np.maximum(p.a, tower.a)
    if pressed:
        p.tone(np.maximum(body, tower.a), -0.2)
        p.bevel(1 - inner, 2 * k, 0.5, inside=inner)
    return p.image(threshold=0.5)


CARS = {'sedan': (58, 60, 62), 'sedan_light': (196, 184, 150), 'sedan_red': (168, 36, 32), 'truck': (110, 84, 50)}


def page_sprite(res, file, index, w, h):
    """One catalog sprite at its exact size (the same recipe in both sets)."""
    e = catalog.entry(file, layout.index_800(res, file, index), w, h)
    kind, args = e[0], e[1:]
    seed = 1000 * file + layout.index_800(res, file, index)
    P = pieces
    if kind == 'tile':
        return P.tile(w, h, seed, *args)
    if kind == 'round':
        return P.round_button(w, h, seed, *args)
    if kind == 'maprail':
        # Centres from the spread's tool groups (pages.rs); the pressed sprite covers its own socket.
        scale = layout.SCALE[res]
        row = Image.new('RGBA', (w,h))
        side = round(29*scale)
        for j, name in enumerate(args[0]):
            mark = P.tile(side,side,seed+j,name)
            row.paste(mark, ((w-side)//2,round((10+36*j)*scale)),mark)
        return row
    if kind == 'stack':
        return P.stack(w, h, seed, *args)
    if kind == 'rail':
        return P.rail(w, h, seed)
    if kind == 'sidetab':
        return P.side_tab(w, h, seed, *args)
    if kind == 'paper':
        return P.paper(w, h, seed, *args)
    if kind == 'photo':
        return P.photo(w, h, seed, *args)
    if kind == 'clip':
        return P.clip_sprite(w, h, seed)
    if kind == 'curl':
        return P.curl(w, h, seed)
    if kind == 'selection':
        return P.selection(w, h, seed)
    if kind == 'outline':
        return P.outline(w, h, seed)
    if kind == 'panel':
        return P.panel(w, h, seed)
    if kind == 'moneyroll':
        return P.money_roll(w, h, seed)
    if kind == 'filters':
        return P.filters(w, h, seed, *args)
    if kind == 'clasp':
        return P.clasp(w, h, seed)
    if kind == 'board':
        return P.clipboard(w, h, seed)
    if kind == 'card':
        return P.card(w, h, seed, True)
    if kind == 'star':
        return P.star(w, h, seed, *args)
    if kind == 'pie':
        return P.pie(w, h, seed, *args)
    if kind == 'bar':
        return P.bar(w, h, seed, *args)
    if kind == 'digit':
        return P.digit(w, h, seed, *args)
    if kind == 'arrow':
        return P.arrow(w, h, seed, *args)
    if kind == 'number':
        return P.number_badge(w, h, seed, *args)
    if kind == 'scene':
        if args == ('city',):
            city = kit.Pic(480,240)
            skyline(city, seed, 214)
            return city.image().resize((w,h), Image.Resampling.BOX)
        return P.scene(w, h, seed, *args)
    if kind == 'plate':
        return P.plate(w, h, seed, kit.IVORY, *args)
    if kind == 'scrap':
        return P.paper(w, h, seed, False, None, False, (214, 150, 140) if args else kit.PAPER)
    if kind in ('side', 'car'):
        p = kit.Pic(w, h)
        shape = 'sedan' if args[0].startswith('sedan') else args[0]
        P.side_view(p, shape, 1, 1, w - 2, h - 2, kit.INK, CARS.get(args[0]))
        return p.image(threshold=0.5)
    if kind == 'ledger':
        return P.ledger(w,h,seed)
    if kind == 'news':
        return P.newsprint(w, h, seed)
    if kind == 'spread':
        return P.spread(w, h, seed, *args)
    if kind == 'marker':
        return P.marker(w, h, seed, P.GANG[args[0]] if args[0] is not None else (150, 146, 140))
    if kind == 'streets':
        return streets_button(res, args[0], (w, h))
    if kind == 'flagcloth':
        return P.flag(w, h, seed, (150, 40, 40), True, args[0] % 2 == 0)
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
    w, h, recipe = layout.MENU_BUTTONS[i]
    # The runtime supplies the bevel; leave the full width for the label.
    tone = (139, 135, 129) if recipe == 'disabled' else (206, 202, 198)
    grain = kit.value_noise(w, h, 1, 1, 100 + i)
    p = kit.Pic(w, h, kit.flat(w, h, tone) + .13 * (grain[..., None] - .5))
    if recipe in ('male', 'female', 'left', 'right', 'check', 'cross'):
        side = h - 2 if recipe not in ('male', 'female') else h - 8
        ink = (178, 22, 16) if recipe in ('left', 'right') else (19, 16, 14)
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
             *[P.pie(40, 40, 5, k, 12) for k in (0, 3, 6, 9, 12)], P.bar(120, 20, 6, 2, 4), P.digit(80, 22, 7, digits, 'gold'),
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


def render(out):
    out = pathlib.Path(out)
    pictures = {}
    for res in layout.SETS:
        pictures[layout.book_name(res)] = book(res)
        pictures[layout.sprite_name(res, 1, 0)] = page_left(res)
        pictures[layout.sprite_name(res, 3, 0)] = page_right(res)
        for file in (0, 2):
            pictures[layout.sprite_name(res, file, 0)] = strip(res, file)
            for i in range(1, 5):
                pictures[layout.sprite_name(res, file, i)] = tab_pressed(res, file, i)
        for idx, pressed in ((121, False), (122, True)):
            pictures[layout.sprite_name(res, 2, idx)] = help_button(res, pressed)
        for idx, pressed in ((123, False), (124, True)):
            pictures[layout.sprite_name(res, 2, idx)] = streets_button(res, pressed)
    pictures[layout.DESK_NAME] = desk(pictures[layout.book_name('800')])
    pictures[layout.MENU_MAIN_NAME] = menu_main()
    pictures[layout.MENU_PAGE_NAME] = menu_page()
    for i in range(len(layout.MENU_BUTTONS)):
        pictures[layout.menu_button_name(i)] = menu_button(i)
    for res in layout.SETS:
        for (file, index), (w, h, _, _) in layout.page_sprites(res).items():
            pictures[layout.sprite_name(res, file, index)] = page_sprite(res, file, index, w, h)
    if layout.flags_covered():
        for index, (w, h, _, _) in layout.flags().items():
            pictures[layout.flag_name(index)] = flag_sprite(index, w, h)
    assert set(pictures) == set(layout.all_names())
    for page in layout.MENU_PAGES.values():
        pictures[layout.menu_page_name(page)] = menu_page(page)
    for name, image in pictures.items():
        assert image.size == layout.size_of(name), (name, image.size)
        path = out / name
        path.parent.mkdir(parents=True, exist_ok=True)
        image.save(path)
    icon_sheet().save(out / 'icon-sheet.png')
    kit_sheet().save(out / 'kit-sheet.png')
    pieces_sheet().save(out / 'pieces-sheet.png')
    return pictures


if __name__ == '__main__':
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    render(sys.argv[1])
