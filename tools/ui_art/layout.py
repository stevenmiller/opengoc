# SPDX-License-Identifier: GPL-3.0-or-later
"""What the interface kit draws, at which size, and where the pack puts it.

Sizes are the frames the game's layout expects (the documented sprite sizes, docs/design/asset-ui.md, listed in
sprites.tsv as set, file, index, width, height, x and y offset); the positions on screen come from the game's own
layout records at run time, not from here. The toolbar and page sheets are drawn by render.py's own functions;
every other sprite of the covered files by its catalog recipe (catalog.py).
"""
import pathlib

import catalog

# File 2: the rail of attribute keys and its eleven pressed frames.
ATTRIBUTES = range(66, 78)
SETS = ('800', '640')
# The 640 set draws the same design at 4/5 of the 800 size.
SCALE = {'800': 1.0, '640': 0.8}
BOOK = {'800': (800, 600), '640': (640, 480)}
DESK = (1024, 768)
DESK_WIDE = (1792, 768)
# Each source cell is a twice-size studio exposure. Use one measured
# model span (before rotation) to set the physical scale; take centred
# crops in *book* pixels including space for the shadows. See org_art.rs.
# (width, height, studio units, centimetres)
DESK_BOOK_CM = 40
DESK_PROPS = (
    (408, 408, 140, 15),     # saucer
    (108, 320, 168, 14),     # pen, cap to nib
    (188, 248, 64, 5),       # watch case
    (404, 312, 150, 15.6),   # banknote
    (368, 344, 124, 14.5),   # tray
)
DESK_CLUTTER = (
    (532, 536, 150, 21),          # folder with 13 cm spectacles
    (704, 536, 165, 30),          # folded paper
    (208, 220, 43, 4),            # matchbook with 6.3 by 8.9 cm card
    (132, 192, 22, 2.4),          # coin
    (268, 336, .77 * 98, 8),      # glass, not coaster
    (660, 560, .92 * 131, 20),    # telephone base
    (332, 388, 147, 15),          # pad, long side
)
DESK_EXTRAS = (
    (392, 536, 104, 14),     # folded 14 by 21 cm letters with reading glasses
    (668, 654, 111, 20),     # extension base
    (400, 408, 108, 15),     # brass ashtray
    (200, 200, 102, 8),      # tumbler
    (224, 232, 72, 6.6),     # folded bills
)
DESK_AT = (112, 84)
# Middle of the lieutenant card's gauge on its 260 x 158 card: pieces.card paints the cup, pack_layout.py seats the dial.
CUP = (233.5, 56)
# The five stance keys of the diplomacy card (25:0), from the card's corner: the left edge of each and their top, as in
# the layout records at 0x7AEBC8 + 0xD2. pieces.card draws a box the same distance from a key on all four sides.
STANCE_KEYS = {'800': ((17, 66, 115, 164, 213), 74), '640': ((10, 50, 90, 129, 168), 60)}

# Organiser bank files by their index in the loader's file table (org_art.rs FILES).
FILES = {0: 'LieutenantsLeftScreen.spr', 1: 'LieutenantsLeftScreen1.spr',
         2: 'LieutenantsRightScreen.spr', 3: 'LieutenantsRightScreen1.spr'}

# (width, height, x offset, y offset) of each replaced sprite: file 0 and 2 index 0 are the two tab strips,
# 1..4 their pressed tabs, file 2 index 121 / 122 the help button and 123 / 124 the streets button (normal,
# pressed), file 1 and 3 index 0 the left and right page. The compact streets frames keep only the building's
# rows (12 down in the 41 x 53 cell): the cell's empty top would otherwise reach the map strip's last key.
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
        (2, 121): (42, 45, -1, 0), (2, 122): (42, 45, -1, 0), (2, 123): (41, 41, 1, 12), (2, 124): (41, 41, 1, 12),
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

# Torn stock slips in clippings.py, in the large book's pixels.
# Live items follow the photo centres. The pool car keys sit lower on their slips.
STOCK_PHOTOS = {
    12: [(10, 5+59.6*i, 110, 55+59.6*i) for i in range(6)],
    14: [(12, 8, 124, 76), (12, 90, 124, 158), (12, 173, 124, 243)],
    15: [(116, 38, 226, 100), (116, 138, 226, 206), (116, 240, 226, 314)],
}

# The printed market catalogue (file 17 #0 weapons, #13 vehicles) per book: where the sheet stands and the centre of
# each item on it, in that book's pixels. Measured off the original's Resources market screens (the centre of each
# live item rectangle less the sheet's top-left); items in weapon k / vehicle model m order (org_rec ResRight
# weapon_buy / vehicle_buy). clippings.py prints a photograph under every centre and the independent book
# (pack_layout.resources) registers the items on the same centres, so the art and the hit boxes agree.
MARKET = {
    0: {'800': ((430, 59), ((97, 191), (155, 58), (156, 150), (157, 115), (256, 190), (190, 188))),
        '640': ((346, 44), ((78, 152), (122, 48), (125, 122), (122, 95), (202, 153), (151, 151)))},
    13: {'800': ((445, 74), ((126, 56), (99, 264), (97, 386))),
         '640': ((354, 59), ((101, 45), (82, 205), (78, 307)))},
}
# First market face (normal, pressed, disabled follow) of each item, file 16.
MARKET_FACES = {0: (22, 13, 19, 16, 28, 25), 13: (58, 61, 64)}


def market_photos(sheet, res):
    """Photograph boxes (left, top, right, bottom) in the large sheet's pixels for one book's item centres:
    each item's large face with a margin, so the smaller book's slightly different centres still land on it."""
    k = SIZES['800', 17, sheet][0] / SIZES[res, 17, sheet][0]
    boxes = []
    for (cx, cy), face in zip(MARKET[sheet][res][1], MARKET_FACES[sheet], strict=True):
        w, h = SIZES['800', 16, face][:2]
        x, y = cx*k, cy*k
        boxes.append((round(x - w/2 - 8), round(y - h/2 - 6), round(x + w/2 + 8), round(y + h/2 + 6)))
    return boxes

# The front end: a 640 x 480 background per page and one button bank drawn through that page's palette.
MENU_SIZE = (640, 480)
MAIN_MENU = 'Main Menu.bmp'
# Two pack-only notices (not video or networking replacements).
NOTICES = {'KitNetwork.bmp': 'network', 'KitCredits.bmp': 'credits'}
# Separate framed backdrops, optional for kits that only supply page.png.
MENU_PAGES = {
    **NOTICES,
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


def job_arrow_size(res):
    """A pair must clear the third line even on the compact job card."""
    return (20, 16) if res == '640' else (24, 21)


def map_socket(res, width, row):
    """Left, top and side of a resting key in either City Plan tool strip.

    The spread draws the strip on the large book's 36-pixel step (pages.rs), so the compact seats keep 4/5 of it.
    Their faces are 26 pixels like the compact pressed frames, not 4/5 of the large seat (23 pixels, 3 too small).
    """
    scale = SCALE[res]
    side = 26 if res == '640' else round(29*scale)
    return (width-side)//2, round((10+36*row)*scale), side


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
DESK_WIDE_NAME = '800/desk-wide.png'
DESK_PROPS_NAME = '800/desk-props.png'
DESK_CLUTTER_NAME = '800/desk-clutter.png'
DESK_EXTRAS_NAME = '800/desk-extras.png'
MENU_MAIN_NAME = 'menu/main.png'
MENU_PAGE_NAME = 'menu/page.png'


def menu_page_name(page):
    return f'menu/{page}.png'


def menu_button_name(index):
    return f'menu/button-{index}.png'


# Optional city extension. Strips are a multiple of 32 for winframe::draw_strip;
# the controls within them are on a 24-pixel pitch. The order column uses 22.
WINDOW = [(24, 24)] * 88
WINDOW[:9] = [(288, 24), (480, 24), (480, 24), (128, 24), (30, 140),
              (96, 24), (96, 24), (96, 24), (32, 24)]
WINDOW[38:49] = [(22, 22)] * 11
WINDOW[79:82] = [(32, 32), (32, 32), (256, 24)]
# The clock composites everything at the panel origin. Only the two speed
# switches use an offset: the same rectangle positions their pixel hit tests.
TOOLBAR = 'Graphics/WindowIcons.spr'
SHOP = 'Graphics/BuildingWindow.spr'
DIAL = 'Graphics/Clock.spr'
SWITCHES = 'Graphics/ClockButtons.spr'
LOG = 'Graphics/MessageButtons.spr'
TAGS = 'Graphics/TagButtons.spr'
ARROWS = 'Graphics/Arrows.spr'
CITY = {
    TOOLBAR: WINDOW,
    SHOP: [(26, 25)] * 9 + [(64, 64), (16, 14), (8, 14)] + [(36, 36)] * 3,
    DIAL: [(67, 88)] * 50,
    SWITCHES: [(19, 16, 3, 4)] * 3 + [(20, 16, 47, 3)] * 3 + [(67, 88)] * 4,
    LOG: [(48, 24), (96, 24)] + [(24, 24)] * 12,
    TAGS: [(40, 20)] * 16,
    ARROWS: [(12, 10)] * 6,
}
# No generic bank is generated for these. Clear them when rebuilding without the kit.
CITY_ONLY = (DIAL, SWITCHES, LOG, TAGS, ARROWS)


def city_name(bank, frame):
    return f'city/{bank.split("/")[-1].removesuffix(".spr")}-{frame}.png'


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
    if name.startswith('city/'):
        bank, frame = name[5:-4].split('-')
        return CITY[f'Graphics/{bank}.spr'][int(frame)][:2]
    if name == DESK_WIDE_NAME:
        return DESK_WIDE
    if name == DESK_PROPS_NAME:
        return 416 * len(DESK_PROPS), 416
    if name == DESK_CLUTTER_NAME:
        return 416 * len(DESK_CLUTTER), 416
    if name == DESK_EXTRAS_NAME:
        return 416 * len(DESK_EXTRAS), 416
    if name == DESK_NAME:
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


def rail_key(res, bank, bg, row, cover=None):
    """Left, top and side of a rail key: on the rail itself, or on one of its loose covers."""
    small, right, team = res == '640', bank in (2, 11), bg == 114
    side, pitch = (30, 34) if small else (40, 43)
    if cover is not None:
        x, y = (16, 17) if small else (20, 20)
        if right and team:
            x, y = (16, 16) if small else (22, 22)
    else:
        if not right:
            x, y = (33, 56) if small else (40, 71)
        elif team:
            x, y = (36, 117) if small else (45, 133)
        else:
            x, y = (42, 23) if small else (47, 29)
        y += row*pitch - int(small and not right and row == 0)
    dx, dy = SIZES[res, bank, bg if cover is None else cover][2:]
    return x-dx-side//2, y-dy-side//2, side


# The middle of the column at the binding of the left page, inside its rail pictures (0:82, 0:83, 9:0, 9:1, 13:0, 13:1).
# The rail, its square keys, the clipboard and the three resource keys all have an even width, so that they can share it.
COLUMN = {'800': 40, '640': 33}


def mode_key(res, row):
    """Left, top and side of a resource key (hood, vehicle, weapon) in its strip, 16:0."""
    return (8, 52+32*row+int(row > 0), 24) if res == '640' else (3, 11+41*row, 36)


def mode_cover(res, index):
    """Left and top of the same key in one of its loose covers, 16:1 to 16:6."""
    first = int(res == '640' and (index-1) % 3 == 0)
    return (first-SIZES[res, 16, index][2], 2) if res == '640' else (1-SIZES[res, 16, index][2], 1)


def round_key(res, first, state):
    """Left, top and side of the round report (35), order (38) and clipboard (99) keys."""
    small = res == '640'
    if first == 99:
        return (2, 5, 34) if small else (3, 6, 42)
    # A shared seat measured from the button origin, not the centre of each differently
    # cropped pressed/empty frame. Keep the left rim off the lieutenant's wider card.
    dx, dy = SIZES[res, 0, first+state][2:]
    side = 24 if small else 32
    x = 15 if small else 18
    y = (12 if small else 18 + int(first == 38))
    return x-side//2-dx, y-side//2-dy, side


def team_tabs(res):
    """Origins shared by the book's hit records, rank clocks and portrait covers."""
    for _, y, _, _ in side_slots(*SIZES[res, 0, 30][:2], 8):
        yield (3, y) if res == '800' else (6, y+3)


def side_slots(w, h, count):
    """Left, top, width and height of the tabs down the edge of a spread: 8 lieutenants or 5 gangs."""
    # The compact lieutenant strip has room for exactly eight full-height
    # pressed tabs. A shorter pitch leaves a sliver of hat above empty tabs.
    if count == 8 and h == SIZES['640', 0, 30][1]:
        step = h // count
        for i in range(count):
            yield 4, 2+i*step, w-4, step-2
        return
    step = round(h/(count+.2)) if count == 8 else round(h/count)
    for i in range(count):
        yield 4, 3+i*step, w-4, step-1
