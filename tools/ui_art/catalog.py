# SPDX-License-Identifier: GPL-3.0-or-later
"""Which recipe (pieces.py) draws which organiser sprite.

Entries are keyed by file and the 800 set's sprite index; the 640 set uses the same recipe for its twin
(ALIGN_640 lists the files whose 640 banks number their sprites differently). Each entry names what the sprite
shows in our own terms (a tile with a pictogram, a rail, a card, a gauge step, a digit), never its pixels. Sprites
without an entry get a recipe from their shape (`by_shape`): tall ones a rail, wide ones a bar, small squares a
plain tile, large ones a card or a sheet.
"""

from string import digits

import verbs

TAB_ICONS = {0: ('trio', 'ledger', 'scales', 'dove'), 2: ('gazette', 'chart', 'plan', 'files')}

GROUPS = {
    'toolbar': (),
    'roster': (0, 1, 2, 3, 4),
    'orders': (7, 8, 27),
    'boards': (5, 6, 26, 29),
    'others': (9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 28),
    'flags': ('flags',),
}

# 640 index -> 800 index where the banks differ (the 640 bank lacks some 800 sprites).
ALIGN_640 = {
    0: {i: i + 6 for i in range(111, 117)},
    1: {i: i + 1 for i in range(66, 85)},
    9: {i: i - 1 for i in range(19, 23)},
}


def _trip(start, icon):
    return {start: ('tile', icon, 'n'), start + 1: ('tile', icon, 'p'), start + 2: ('tile', None, 'b')}


def _pair(start, kind, icon):
    return {start: (kind, icon, 'n'), start + 1: (kind, icon, 'p')}


def _tender(start, part, count=11):
    # Both amount rows are in digit order, followed by the currency sign.
    return {start + i: ('tender', part, i) for i in range(count)}


def _seq(start, kind, values, *extra):
    return {start + k: (kind, v, *extra) for k, v in enumerate(values)}


def _tiles(start, icons, state='n'):
    return {start + k: ('tile', ic, state) for k, ic in enumerate(icons) if ic is not None}


L = {}

# File 0: the left page's buttons, tiles, side tabs and rails.
L[0] = {
    5: ('photo', True), **_trip(6, 'boot'), **_trip(9, 'pistol'), **_trip(12, 'trio'), **_trip(15, 'demote'),
    8: ('tile', 'boot', 'b'), 11: ('tile', 'pistol', 'b'),
    **_trip(18, 'dollar'), 21: ('clear',), **_trip(22, 'cabinet'), **_trip(25, 'promote'), 28: ('scene', 'jail'),
    29: ('scene', 'rope'), 30: ('rail',), **_tender(31, 'knob', 4),
    **_pair(35, 'round', 'document'), 37: ('round', None, 'b'), **_pair(38, 'round', 'exclaim'), 40: ('round', None, 'b'),
    **_pair(41, 'tile', 'plan'), **_tiles(43, ['grave', 'walker', 'jail', 'trio']),
    **_tiles(53, ['dollar', 'crowd', 'fist', 'hat'], 'p'), 61: ('curl',), 62: ('curl',),
    82: ('stack', ('plan','document','grave','crowd','jail','hat')),
    83: ('stack', ('dollar','crowd','fist','hat')),
    **{i: ('sidetab', True) for i in range(63, 71)}, **{i: ('sidetab', False) for i in range(71, 79)},
    **_pair(79, 'tile', 'document'), 84: ('card',), 86: ('tile', 'trio', 'p'), 87: ('tile', 'plan', 'p'),
    91: ('scene', 'pistol'), **{i: ('panel',) for i in range(92, 96)}, 96: ('scene', 'grave'), 97: ('tender', 'roll'),
    98: ('scene', 'trio'), **_pair(99, 'round', 'document'),
    101: ('round', 'check', 'n'), 102: ('round', 'check', 'p'), 103: ('round', None, 'b'),
    104: ('round', 'cross', 'n'), 105: ('round', 'cross', 'p'), 106: ('round', None, 'b'),
    **_pair(107, 'tile', 'query'), **_pair(109, 'tile', 'door'), **{i: ('outline',) for i in range(111, 117)},
    117: ('round', 'left', 'n'), 118: ('round', 'left', 'p'), 119: ('round', None, 'b'),
    120: ('round', 'right', 'n'), 121: ('round', 'right', 'p'), 122: ('round', None, 'b'),
}

# File 1: the left page's cards, notes, digits and gauges.
L[1] = {
    1: ('clear',), 2: ('paper', True, None), 3: ('star', False), 4: ('star', True),
    **_tender(5, 'offer'), **_seq(16, 'digit', '+-%', 'ink'), 19: ('paper', False, 'left'), 20: ('paper', False, 'right'),
    21: ('paper', True, None), 22: ('bar',), 23: ('clear',), 24: ('scene', 'house'), 25: ('card',), 26: ('card',),
    27: ('panel',), 28: ('paper', True, 'right'), 29: ('card', True), **{30 + k: ('pie', k, 12) for k in range(13)},
    **_seq(43, 'digit', digits, 'white'), 53: ('paper', True, None), 54: ('card', False), 55: ('selection',),
    **{56 + k: ('pie', k + 1, 6, True) for k in range(6)}, 62: ('card', True), 63: ('card',), 64: ('card', True),
    65: ('card',), 66: ('photo', False), **{67 + k: ('pie', k, 12, True) for k in range(13)},
    **{80 + k: ('bar', k, 4) for k in range(5)}, 85: ('card', True),
}

# File 2: the right page's order tiles, hood faces, rails and the help / streets buttons (toolbar).
L[2] = {
    6: ('tile', 'bust_hat', 'n'), 7: ('tile', 'scales', 'n'), **_tiles(11, ['car', 'knife', 'bomb', 'door']),
    **_tiles(20, ['hat'] * 4), 35: ('round', 'coin', 'n'), 41: ('selection',),
    **{i: ('panel',) for i in range(89, 93)},
    **_pair(125, 'tile', 'ledger'),
}

# The sort keys follow skill_bars, not the order of the skill bytes.
L[2][66] = ('skillrail',)
L[2].update({67+i: ('skillcut', i) for i in range(11)})

for bg in (107,114):
    jobs = ('ledger','scales','hat')
    L[2][bg] = ('stack', jobs, True)
    L[2].update(_tiles(bg+1, jobs, 'p'))
    L[2].update({i: ('tile',None,'b') for i in range(bg+4,bg+7)})

# The order backgrounds carry the unpressed pictures; the pressed tile uses the same subject.
for bg, first, names in verbs.STACKS:
    L[2][bg] = ('stack', names, True)
    L[2].update(_tiles(first, names, 'p'))
    L[2].update(_tiles(36 if bg == 29 else first+len(names), names, 'b'))

L[3] = {1: ('photo', False), 2: ('clip',), 3: ('clip',), 4: ('card',)}

# File 4: the map window's frame and its overlay buttons.
# ltmap::MapBtn::Tool and plan::Overlay::ITEMS, then the clear-all button.
TOOLS = ('zoom','zoom_in','flag_roof')
LAYERS = ('plan','hat','shop','dollar','badge','split_bolt','portico','pistol','gazette','clear_map')
L[4] = {0: ('maprail', TOOLS), **_tiles(1, TOOLS, 'p'), 7: ('maprail', LAYERS),
        **_tiles(8, LAYERS, 'p'), 28: ('selection',)}

# File 7 / 8: the job card, its order buttons, arrows, scraps and number badges; file 27 the money clip.
# 0x4735E0, zone 189: privacy (tip 314) or weekly repeat (tip 320).
# Retain the old punch names only for the palette samples and alpha stencils.
CARD_STOCK = {'privacy': 'repeat', 'weekly': 'calendar'}
CARD_KEYS = ('cross', 'priority', 'privacy', 'wait', 'check')
L[7] = {
    **_seq(0, 'round', CARD_KEYS, 'n'), **_seq(5, 'round', CARD_KEYS, 'p'),
    **_seq(10, 'round', CARD_KEYS, 'b'),
    # 15-44 are spare cells, a flat orange fill in the large set (empty in the small one, see entry).
    **{i: ('spare',) for i in range(15, 45)}, 45: ('curl',), 46: ('paper', True, None),
    **_seq(47, 'arrow', ['up', 'down', 'up', 'down', 'up', 'down']), 53: ('plate',),
    **_pair(54, 'round', 'cross'), **_pair(56, 'round', 'document'), 58: ('round', None, 'b'),
    **_pair(59, 'round', 'check'), 61: ('round', None, 'b'), **_pair(62, 'round', 'cross'), 64: ('round', None, 'b'),
    **{i: ('scrap',) for i in range(65, 73)}, 73: ('tile', 'fedora', 'n'), **{i: ('scrap', True) for i in range(74, 82)},
    82: ('tile', 'fedora', 'p'), **{i: ('scrap',) for i in range(83, 92)}, 92: ('pad', 'front'),
    **_pair(93, 'round', 'weekly'), 95: ('round', 'weekly', 'b'), 96: ('plate',),
    **_seq(97, 'arrow', ['up', 'up', 'up', 'down', 'down', 'down']), **{103 + k: ('number', k + 1) for k in range(10)},
}
L[8] = {0: ('digit', '-', 'gold'), 1: ('digit', '+', 'gold'), 2: ('clip',), 3: ('paper', True, None),
        **{i: ('spare',) for i in range(4, 25)}, 25: ('paper', True, None)}
L[27] = {
    0: ('tender', 'roll'), **_tender(1, 'knob', 4), **_tender(5, 'offer'),
    **_seq(16, 'digit', '+-%', 'gold'), 19: ('clear',), **_tender(20, 'balance'),
}

# The entry art belongs to the category / filter strips, not the rows of live names.
L[5] = {154: ('board',)}
L[6] = {0: ('digit', '+', 'gold'), 1: ('digit', '-', 'gold'), 2: ('digit', '%', 'gold'), 3: ('tile', 'scales', 'n'),
        4: ('tile', 'right', 'n'), 5: ('tile', 'left', 'n'), 6: ('tile', 'cabinet', 'n'), 7: ('tile', 'fedora', 'n')}
L[26] = {**_seq(240, 'arrow', ['up','down','up','down']), 244: ('board',),
         245: ('round','cross','n'), 246: ('round','cross','p'), 254: ('clasp',)}
L[29] = {}


def sockets(w, h, seed, count):
    """Shared normal button geometry for the painted and studio versions of each strip."""
    switch = seed in (26247, 5195)
    step = (43 if w == 50 else 36) if switch else h/8.25
    n = round(step*.91)
    x = (w-n)//2 if switch or w < 45 else 3
    top = h-round((count+.13)*step) if switch else 3
    return [(x, top+round(i*step), n) for i in range(count)]


def _filters(file, start, names):
    L[file][start] = ('filters', names)
    L[file].update(_tiles(start+1, names, 'p'))
    L[file].update({start+1+len(names)+i: ('tile',None,'b') for i in range(len(names))})


_faces = ('bare','hat','bare','hat','crowd','bare','hat','crowd')
_filters(26, 0, ('bare','uniform','hat','crowd','bare','hat','crowd','bare'))
for start, count in [(17,7), (32,3), (39,1), (42,7), (57,4), (66,1), (69,4), (78,3), (209,7), (229,5)]:
    _filters(26, start, ('uniform',)*count if start == 32 else _faces[:count])
_filters(29, 0, _faces[:6])
for start, count in [(85,7), (100,8), (117,8), (134,8), (151,6), (164,7), (179,7), (194,7)]:
    _filters(26, start, ('shop',)*count)
_filters(26, 224, ('hat','shop'))
_filters(26, 247, ('crowd','shop'))
# Compact board bank. Unlike the larger file, primary and secondary groups are interleaved.
for start, count in [(2,8),(18,7),(41,5),(51,7),(65,2),(69,8),(85,4),(93,3),(99,3),(105,2),
                     (109,8),(128,6),(141,3),(148,1),(156,5),(167,2),(172,7),(187,4)]:
    L[5].update(_tiles(start, ('shop',)*count if start in (18,69,109,128,172) else _faces[:count], 'p'))

L[5].update(_seq(150, 'arrow', ('up', 'down', 'up', 'down')))
L[5][195] = ('filters', ('crowd', 'shop', 'plan'))
L[5].update(_tiles(196, ('crowd', 'shop', 'plan'), 'p'))
L[5].update(_tiles(199, ('crowd', 'shop', 'plan'), 'b'))
# Legacy narrow filters use detached layers: rail index, pressed run, number of buttons.
NARROW = {195: 196}
for rail, first, count in ((0,2,8), (1,18,7), (32,41,5), (33,51,7), (34,65,2), (35,69,8),
                           (36,85,4), (37,93,3), (38,99,3), (39,105,2), (40,109,8), (127,128,6),
                           (140,141,3), (147,148,1), (155,156,5), (166,167,2), (171,172,7), (186,187,4)):
    NARROW[rail] = first
    names = tuple(L[5][first+i][1] for i in range(count))
    L[5][rail] = ('filters', names)
    L[5].update(_tiles(first+count, names, 'b'))

# The other pages.
LEGAL = ('gazette','hat','cuffs','shop','scales','badge')
L[9] = {0: ('stack', LEGAL), 1: ('stack', verbs.LEGAL), **_tiles(2, LEGAL, 'p'),
        **_tiles(14, verbs.LEGAL, 'p'), **_tiles(18, verbs.LEGAL, 'b'), 22: ('round', 'coin', 'n'),
        **_seq(23, 'arrow', ['down', 'down', 'up', 'up']), **_pair(27, 'round', 'document'), 29: ('round', None, 'b'),
        30: ('arrow', 'up'), 37: ('alertkey', False), 38: ('alertkey', True)}
# 0x475570: separate page and perpetrator navigation, including disabled faces.
for up, down in (((26, 27, 44), (24, 25, 43)), ((31, 32, 33), (34, 35, 36))):
    for frames, direction in ((up, 'up'), (down, 'down')):
        L[9].update({i: ('casekey', direction, state) for i, state in zip(frames, 'npb')})
L[10] = {0: ('pad', 'file'), **{i: ('flagcloth', i) for i in range(1, 5)}, 5: ('bar',), **_seq(6, 'digit', '0123456789%', 'green'),
         17: ('pad', 'case')}
CASES = verbs.CRIMES
L[11] = {0: ('stack', CASES, True), **_tiles(1, CASES, 'p'), **_tiles(12, CASES, 'b')}
# Keep the original overlay records (12:0 and 27:19), but write directly on the note.
L[12] = {0: ('clear',), **_tender(1, 'balance'),
         12: ('handover', 'pistol', 'left'), 13: ('handover', 'pistol', 'right'),
         14: ('handover', 'car', 'left'), 15: ('handover', 'car', 'right')}
# The separate card-chart socket at 14/15 shows the open ledger, not a rail chart.
FINANCE = ('chart','document','bare','dollar','gazette')
L[13] = {0: ('stack', FINANCE), 1: ('stack', (36,)), **_tiles(2, FINANCE, 'p'),
         12: ('tile', 36, 'p'), 13: ('tile', 36, 'b'),
         14: ('tile', 'chart', 'n'), 15: ('tile', 'chart', 'p'), 16: ('tile', None, 'b'), 17: ('close',), **_pair(18, 'tile', 'document')}
L[14] = {0: ('tax', False), 1: ('bar',), 2: ('tax', True), 3: ('scene', 'house'), 4: ('bar',), 5: ('ledger',)}
L[15] = {0: ('round', 'coin', 'n'), 1: ('ledger',), 2: ('plate',), 3: ('plate',)}
# ResRight.weapon_buy is not in sprite order. Both lists use row order.
WEAPONS = ('twins', 'tommy', 'rifle', 'shotgun', 'revolver', 'dynamite')
L[16] = {
    0: ('rail',), **_seq(1, 'resource', ['bust_hat', 'car', 'pistol'], 'p'),
    **_seq(4, 'resource', [None]*3, 'b'),
    **_seq(7, 'arrow', ['up'] * 3 + ['down'] * 3),
    **{start+i: ('side', name, state) for name, start in zip(WEAPONS, (22, 13, 19, 16, 28, 25))
       for i, state in enumerate(('normal', 'pressed', 'disabled'))},
    **_trip(31, 'give_weapon'), **_trip(34, 'return_weapon'),
    **{37+2*k+i: ('side', name, state) for k, name in enumerate(WEAPONS)
       for i, state in enumerate(('inactive', 'lit'))},
    # Holder and pool pictures alternate unlit/lit; the market uses button triples.
    **{start + 2*m + i: ('car', model, state) for start in (49, 70)
       for m, model in enumerate(('sedan', 'delivery', 'coupe')) for i, state in enumerate(('dim', 'lit'))},
    **{58 + 3*m + i: ('car', model, state) for m, model in enumerate(('sedan', 'delivery', 'coupe'))
       for i, state in enumerate(('lit', 'pressed', 'dim'))},
    **_pair(55, 'tile', 'car'), 57: ('tile', 'car', 'b'),
    **_pair(67, 'tile', 'car'), 69: ('tile', 'car', 'b'),
    **{i: ('tile', 'document', 'n') for i in range(76, 80)}, **_seq(80, 'arrow', ['up', 'up', 'down', 'down']), 84: ('outline',),
}
# Newsprint advertisements behind the weapon and vehicle rows (clippings.py).
L[17] = {0: ('clipping', 0), **_seq(1, 'digit', digits, 'ink'), 11: ('round', 'coin', 'n'),
         **{i: ('clipping', i) for i in range(12, 16)}, **_seq(16, 'digit', digits, 'ink')}
L[18] = {**{3 * k + s: ('round', ic, 'npb'[s]) for k, ic in enumerate(['dollar', 'cuffs', 'pistol', 'bowl', 'document', 'badge', 'gazette']) for s in range(3)},
         **{21+i: ('arrow', 'up' if i < 3 else 'down', 'npb'[i%3]) for i in range(6)},
         27: ('streets', False), 28: ('streets', True)}
L[19] = {i: ('news',) for i in range(16)}
L[20] = {**{3 * k + s: ('tile', ic if s < 2 else None, 'npb'[s]) for k, ic in enumerate(['shop', 'dollar', 'plan', 'crowd', 'bribe', 'hat', 'gazette', 'trend', 'chart', 'trend', 'compare']) for s in range(3)}}
# No line graph before week two: like the original's, the disabled Line Graph face is a blank tile in the button's
# place (feedback 2026-12-22: an empty gap there read as a missing button).
for k, subject in enumerate(('power', 'cash', 'map', 'crew', 'respect', 'crime', 'poster')):
    L[20][3*k] = ('graph', subject, False)
    L[20][3*k+1] = ('graph', subject, True)
L[21] = {0: ('spread', True)}
L[22] = {**{i: ('plate', str(i + 1)) for i in range(10)}, 10: ('plate', '+1'), 11: ('plate', '+2'),
         **{12 + k: ('backarrow', st) for k, st in enumerate('npb')}, 15: ('card', True), **_seq(16, 'scene', ['deposit']*3 + ['withdraw']*3), 25: ('round', 'badge', 'n'),
         26: ('paper', True, None), 27: ('card', True), 28: ('tile', 'check', 'n'), 29: ('tile', 'cross', 'n'),
         30: ('tile', 'check', 'p'), 31: ('tile', 'cross', 'p'), 32: ('plate',), 33: ('rail',),
         **_seq(34, 'scene', ['dial', 'dial', 'new_city', 'new_city', 'ship', 'ship', 'note', 'note', 'exit', 'exit']),
         44: ('sound', 'bang', 'grip'), 45: ('sound', 'note', 'grip'), 46: ('card',), **_pair(47,'tile','down'), **_pair(49,'tile','left'), **_pair(51,'tile','right'),
         **_pair(53, 'tile', 'plan'), **_pair(55, 'tile', 'document'), **_seq(57, 'scene', ['disc', 'disc', 'disc']),
         # effects and music on (60, 61) and off (62, 63)
         **{60 + k: ('sound', name, state) for k, (name, state) in
            enumerate((('bang', 'on'), ('note', 'on'), ('bang', 'off'), ('note', 'off')))},
         **_seq(64, 'scene', ['trophy', 'trophy', 'trophy']), 67: ('tile', 'play', 'n'), 68: ('tile', 'stop', 'n')}
L[23] = {0: ('scene', 'vault')}
L[24] = {0: ('rail',), **{i: ('sidetab', True) for i in range(1, 6)}, **{i: ('sidetab', False) for i in range(6, 11)},
         **{11 + k: ('marker', k) for k in range(4)}, 15: ('marker', None), 16: ('marker', None),
         **_tiles(17, ['bribe', 'dove', 'cross', 'fist', 'bomb']), **{22+i: ('offer-choice', i//2, i%2) for i in range(10)},
         32: ('stack', ('crowd',)), 33: ('tile', 'bust_hat', 'n'), **{i: ('rail',) for i in range(35, 39)},
         **{i: ('sidetab', (i - 39) % 6 < 3) for i in range(39, 64)}}
L[25] = {0: ('card',), 1: ('scene', 'city'), 2: ('scene', 'trio'), 3: ('paper', True, None)}
L[28] = {0: ('pad', 'foot')}


def by_shape(w, h):
    if h >= 3 * w and h >= 60:
        return ('rail',)
    if w >= 3 * h and w >= 40:
        return ('bar',)
    if max(w, h) <= 64:
        return ('tile', None, 'n')
    if w >= 200 and h >= 200:
        return ('paper', False, None)
    return ('card',)


# The small order bank reuses some spare positions for a merchandise slip and its controls.
SMALL_ORDER = {24: ('pad', 'stock'), **_seq(34, 'arrow', ('up', 'up', 'down', 'down')),
               38: ('tile', 'shop', 'n'), **_pair(39, 'tile', 'dollar'), **_pair(41, 'tile', 'walker'),
               **_pair(43, 'tile', 'shop')}


def entry(file, index800, w, h, res='800'):
    if file == 7 and 24 <= index800 <= 44 and res == '640':
        return SMALL_ORDER.get(index800, ('merchandise', (index800-25)//3, (index800-25)%3))
    if file == 7 and 15 <= index800 <= 23 and res == '640':
        return ('clear',)
    if file == 8 and 4 <= index800 <= 24 and res == '640':
        # the small details card keeps two runs of the digits 0-9 here
        return ('slabdigit', str((index800-4) % 10)) if index800 < 24 else ('curl', 'bottom')
    return L.get(file, {}).get(index800) or by_shape(w, h)
