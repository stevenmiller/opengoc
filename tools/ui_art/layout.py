# SPDX-License-Identifier: GPL-3.0-or-later
"""What the interface kit draws, at which size, and where the pack puts it.

Sizes are the frames the game's layout expects (the documented sprite sizes, docs/design/asset-ui.md, listed in
sprites.tsv as set, file, index, width, height, x and y offset); the positions on screen come from the game's own
layout records at run time, not from here. The toolbar and page sheets are drawn by render.py's own functions;
every other sprite of the covered files by its catalog recipe (catalog.py).
"""
import pathlib

import catalog

SETS = ('800', '640')
# The 640 set draws the same design at 4/5 of the 800 size.
SCALE = {'800': 1.0, '640': 0.8}
BOOK = {'800': (800, 600), '640': (640, 480)}
DESK = (1024, 768)
DESK_AT = (112, 84)

# Organiser bank files by their index in the loader's file table (org_art.rs FILES).
FILES = {0: 'LieutenantsLeftScreen.spr', 1: 'LieutenantsLeftScreen1.spr',
         2: 'LieutenantsRightScreen.spr', 3: 'LieutenantsRightScreen1.spr'}

# (width, height, x offset, y offset) of each replaced sprite: file 0 and 2 index 0 are the two tab strips,
# 1..4 their pressed tabs, file 2 index 121 / 122 the help button and 123 / 124 the streets button (normal,
# pressed), file 1 and 3 index 0 the left and right page.
SPRITES = {
    '800': {
        (0, 0): (340, 49, 0, 0), (0, 1): (86, 49, 0, 0), (0, 2): (85, 49, 0, 0), (0, 3): (84, 49, 0, 0), (0, 4): (85, 49, 0, 0),
        (2, 0): (339, 49, 0, 0), (2, 1): (84, 49, 0, 0), (2, 2): (85, 49, -1, 0), (2, 3): (85, 49, -1, 0), (2, 4): (85, 49, 0, 0),
        (2, 121): (52, 47, 0, 0), (2, 122): (52, 47, 0, 0), (2, 123): (52, 58, 1, -13), (2, 124): (52, 58, 1, -13),
        (1, 0): (378, 527, 0, 0), (3, 0): (338, 527, 0, 0),
    },
    '640': {
        (0, 0): (272, 39, 0, 0), (0, 1): (67, 37, 0, 0), (0, 2): (68, 37, 0, 0), (0, 3): (67, 37, -1, 0), (0, 4): (68, 37, -1, 0),
        (2, 0): (271, 39, 0, 0), (2, 1): (67, 37, 0, 0), (2, 2): (67, 37, -1, 0), (2, 3): (67, 37, 0, 0), (2, 4): (67, 38, 0, 0),
        (2, 121): (42, 45, -1, 0), (2, 122): (42, 45, -1, 0), (2, 123): (41, 53, 1, 0), (2, 124): (41, 53, 1, 0),
        (1, 0): (555, 422, -1, 0), (3, 0): (275, 421, 0, 0),
    },
}

# Where each tab starts inside its strip (the strip's coordinate list) and its top.
TAB_X = {'800': (0, 86, 171, 255), '640': (0, 68, 136, 204)}
TAB_Y = {'800': 0, '640': 2}
TAB_ICONS = catalog.TAB_ICONS
# The column of the left page sprite where the right page sprite begins (the binder's gutter).
GUTTER = {'800': 354, '640': 279}
# The page area of the book in 800 coordinates: both pages, and where the right page starts.
PAGES = (55, 48, 747, 575)
RIGHT_PAGE = 409

# The front end: a 640 x 480 background per page and one button bank drawn through that page's palette.
MENU_SIZE = (640, 480)
MAIN_MENU = 'Main Menu.bmp'
# Separate framed backdrops, optional for kits that only supply page.png.
MENU_PAGES = {
    'New Game Menu.bmp': 'new', 'Change Details.bmp': 'details', 'Game Options.bmp': 'gameoptions',
    'Load Game.bmp': 'load', 'Tutorial.bmp': 'lessons', 'Scenarios.bmp': 'missions',
    'Short Game.bmp': 'short', 'Advanced Options.bmp': 'advanced',
    'Hall Of Fame1.bmp': 'hall1', 'Hall Of Fame2.bmp': 'hall2',
}
# Menu Buttons.spr: (width, height, recipe) per index. Plates are button faces; the rest are small pictures.
MENU_BUTTONS = [
    (189, 21, 'plate'), (61, 13, 'plate'), (29, 21, 'plate'), (93, 29, 'male'), (93, 29, 'female'),
    (29, 29, 'left'), (29, 29, 'right'), (32, 32, 'bust'), (32, 31, 'bust_hat'), (128, 21, 'plate'),
    (57, 20, 'badge'), (61, 13, 'disabled'), (128, 21, 'disabled'), (29, 29, 'check'), (29, 29, 'cross'),
    (189, 21, 'disabled'), (128, 21, 'pressed'),
]


FILE_NAMES = ["LieutenantsLeftScreen.spr", "LieutenantsLeftScreen1.spr", "LieutenantsRightScreen.spr",
              "LieutenantsRightScreen1.spr", "MapScreen.spr", "ClipboardScreen.spr", "ClipboardScreen1.spr", "OrderScreen.spr",
              "OrderScreen1.spr", "LawyerLeftScreen.spr", "LawyerLeftScreen1.spr", "LawyerRightScreen.spr",
              "LawyerRightScreen1.spr", "AccountantLeftScreen.spr", "AccountantLeftScreen1.spr", "AccountantRightScreen.spr",
              "SP_Resources.spr", "SP_Resources1.spr", "NewsScreen.spr", "NewsScreen1.spr", "GraphScreen.spr",
              "GraphScreen1.spr", "SaveAndLoad.spr", "SaveAndLoad1.spr", "DiplomacyScreen.spr", "DiplomacyScreen1.spr",
              "ClipboardB.spr", "MoneyClip.spr", "PageBottom.spr", "ClipboardC.spr"]
FLAGS_FILE = 'Flags.spr'


def _sizes():
    table = {}
    for line in (pathlib.Path(__file__).with_name('sprites.tsv')).read_text(encoding='ascii').splitlines():
        if line and not line.startswith('#'):
            res, file, index, w, h, x, y = line.split('\t')
            table[res, file if file == 'flags' else int(file), int(index)] = tuple(int(v) for v in (w, h, x, y))
    return table


SIZES = _sizes()
# The catalog groups drawn so far, in order.
COVERED = ('roster', 'orders', 'boards', 'others', 'flags')


def covered_files():
    return [f for g in COVERED for f in catalog.GROUPS[g] if f != 'flags']


def flags_covered():
    return any('flags' in catalog.GROUPS[g] for g in COVERED)


def page_sprites(res):
    """(file, index) -> (w, h, x, y) of every catalog-drawn sprite of the set (not the toolbar and page sheets)."""
    files = set(covered_files())
    return {(f, i): v for (r, f, i), v in SIZES.items() if r == res and f in files and (f, i) not in SPRITES[res]}


def index_800(res, file, index):
    return catalog.ALIGN_640.get(file, {}).get(index, index) if res == '640' else index


def flag_name(index):
    return f'menu/flag-{index}.png'


def flags():
    return {i: v for (r, f, i), v in SIZES.items() if r == 'menu' and f == 'flags'}


def sprite_name(res, file, index):
    return f'{res}/f{file}-{index}.png'


def book_name(res):
    return f'{res}/book.png'


DESK_NAME = '800/desk.png'
MENU_MAIN_NAME = 'menu/main.png'
MENU_PAGE_NAME = 'menu/page.png'


def menu_page_name(page):
    return f'menu/{page}.png'


def menu_button_name(index):
    return f'menu/button-{index}.png'


def all_names():
    names = [book_name(r) for r in SETS] + [DESK_NAME, MENU_MAIN_NAME, MENU_PAGE_NAME]
    names += [sprite_name(r, f, i) for r in SETS for f, i in SPRITES[r]]
    names += [menu_button_name(i) for i in range(len(MENU_BUTTONS))]
    names += [sprite_name(r, f, i) for r in SETS for f, i in page_sprites(r)]
    if flags_covered():
        names += [flag_name(i) for i in flags()]
    return names


def size_of(name):
    """The pixel size a PNG must have."""
    if name in (DESK_NAME,):
        return DESK
    if name in (MENU_MAIN_NAME, MENU_PAGE_NAME) or name in map(menu_page_name, MENU_PAGES.values()):
        return MENU_SIZE
    if name.startswith('menu/flag-'):
        return flags()[int(name[len('menu/flag-'):-4])][:2]
    if name.startswith('menu/button-'):
        w, h, _ = MENU_BUTTONS[int(name[len('menu/button-'):-4])]
        return w, h
    res, rest = name.split('/')
    if rest == 'book.png':
        return BOOK[res]
    f, i = (int(v) for v in rest[1:-4].split('-'))
    w, h, _, _ = SPRITES[res].get((f, i)) or SIZES[res, f, i]
    return w, h
