# SPDX-License-Identifier: GPL-3.0-or-later
"""Which recipe (pieces.py) draws which organiser sprite.

Entries are keyed by file and the 800 set's sprite index; the 640 set uses the same recipe for its twin
(ALIGN_640 lists the files whose 640 banks number their sprites differently). Each entry names what the sprite
shows in our own terms (a tile with a pictogram, a rail, a card, a gauge step, a digit), never its pixels. Sprites
without an entry get a recipe from their shape (`by_shape`): tall ones a rail, wide ones a bar, small squares a
plain tile, large ones a card or a sheet.
"""

from string import digits

TAB_ICONS = {0: ('trio', 'ledger', 'scales', 'dove'), 2: ('gazette', 'chart', 'plan', 'dial')}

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
}


def _trip(start, icon):
    return {start: ('tile', icon, 'n'), start + 1: ('tile', icon, 'p'), start + 2: ('tile', None, 'b')}


def _pair(start, kind, icon):
    return {start: (kind, icon, 'n'), start + 1: (kind, icon, 'p')}


def _seq(start, kind, values, *extra):
    return {start + k: (kind, v, *extra) for k, v in enumerate(values)}


def _tiles(start, icons, state='n'):
    return {start + k: ('tile', ic, state) for k, ic in enumerate(icons) if ic}


L = {}

# File 0: the left page's buttons, tiles, side tabs and rails.
L[0] = {
    5: ('photo', True), **_trip(6, 'boot'), **_trip(9, 'sleep'), **_trip(12, 'trio'), **_trip(15, 'demote'),
    **_trip(18, 'dollar'), 21: ('curl',), **_trip(22, 'cabinet'), **_trip(25, 'promote'), 28: ('scene', 'jail'),
    29: ('scene', 'rope'), 30: ('rail',), **_pair(31, 'round', 'up'), **_pair(33, 'round', 'down'),
    **_pair(35, 'round', 'document'), 37: ('round', None, 'b'), **_pair(38, 'round', 'exclaim'), 40: ('round', None, 'b'),
    **_pair(41, 'tile', 'plan'), **_tiles(43, ['grave', 'walker', 'jail', 'trio']),
    **_tiles(53, ['dollar', 'crowd', 'fist', 'hat'], 'p'), 61: ('curl',), 62: ('curl',),
    82: ('stack', ('plan','document','grave','crowd','jail','hat')),
    83: ('stack', ('dollar','crowd','fist','hat')),
    **{i: ('sidetab', True) for i in range(63, 71)}, **{i: ('sidetab', False) for i in range(71, 79)},
    **_pair(79, 'tile', 'document'), 84: ('card',), 86: ('tile', 'trio', 'p'), 87: ('tile', 'plan', 'p'),
    91: ('scene', 'pistol'), **{i: ('panel',) for i in range(92, 96)}, 96: ('scene', 'grave'), 97: ('moneyroll',),
    98: ('scene', 'trio'), **_pair(99, 'round', 'document'),
    101: ('round', 'check', 'n'), 102: ('round', 'check', 'p'), 103: ('round', None, 'b'),
    104: ('round', 'cross', 'n'), 105: ('round', 'cross', 'p'), 106: ('round', None, 'b'),
    **_pair(107, 'tile', 'query'), **_pair(109, 'tile', 'door'), **{i: ('outline',) for i in range(111, 117)},
    117: ('round', 'left', 'n'), 118: ('round', 'left', 'p'), 119: ('round', None, 'b'),
    120: ('round', 'right', 'n'), 121: ('round', 'right', 'p'), 122: ('round', None, 'b'),
}

# File 1: the left page's cards, notes, digits and gauges.
L[1] = {
    1: ('photo', True), 2: ('paper', True, 'left'), 3: ('star', False), 4: ('star', True),
    **_seq(5, 'digit', '0123456789$+-%', 'gold'), 19: ('paper', False, 'left'), 20: ('paper', False, 'right'),
    21: ('paper', True, None), 22: ('bar',), 23: ('clip',), 24: ('scene', 'house'), 25: ('card',), 26: ('card',),
    27: ('panel',), 28: ('paper', True, 'right'), 29: ('card', True), **{30 + k: ('pie', k, 12) for k in range(13)},
    **_seq(43, 'digit', digits, 'white'), 53: ('paper', True, None), 54: ('card', True), 55: ('selection',),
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

SKILLS = ('fire','fist','car','dollar','walker','bomb','hat','pistol','knife','crowd','shop')
L[2][66] = ('stack', SKILLS, True)
L[2].update(_tiles(67, SKILLS, 'p'))

for bg in (107,114):
    jobs = ('ledger','scales','hat')
    L[2][bg] = ('stack', jobs, True)
    L[2].update(_tiles(bg+1, jobs, 'p'))
    L[2].update({i: ('tile',None,'b') for i in range(bg+4,bg+7)})

# The order backgrounds carry the unpressed pictures; the pressed tile uses the same subject.
for bg, first, names in [
        (29, 30, ('hat','plan','document','crowd','walker')),
        (42, 43, ('cuffs','bribe','rope','fist','jail')),
        (53, 54, ('plan','crowd','shop','bomb','rope','car')),
        (28, 93, ('shop','crowd','hat','bribe','dial','ship','document'))]:
    L[2][bg] = ('stack', names, True)
    L[2].update(_tiles(first, names, 'p'))

L[3] = {1: ('photo', False), 2: ('clip',), 3: ('clip',), 4: ('card',)}

# File 4: the map window's frame and its overlay buttons.
TOOLS = ('zoom','zoom_in','home_pin')
LAYERS = ('plan','hat','shop','dollar','badge','fist','house','pistol','gazette','clear_map')
L[4] = {0: ('maprail', TOOLS), **_tiles(1, TOOLS, 'p'), 7: ('maprail', LAYERS),
        **_tiles(8, LAYERS, 'p'), 28: ('selection',)}

# File 7 / 8: the job card, its order buttons, arrows, scraps and number badges; file 27 the money clip.
L[7] = {
    **_seq(0, 'round', ['fist', 'document', 'tommy', 'cross', 'fist'], 'n'),
    **_seq(5, 'round', ['fist', 'document', 'tommy', 'cross', 'fist'], 'p'),
    10: ('plate',), 11: ('round', None, 'b'), 12: ('plate',), 13: ('round', None, 'b'), 14: ('plate',),
    **{i: ('plate',) for i in range(15, 45)}, 45: ('curl',), 46: ('paper', True, None),
    **_seq(47, 'arrow', ['up', 'down', 'up', 'down', 'up', 'down']), 53: ('plate',),
    **_pair(54, 'round', 'cross'), **_pair(56, 'round', 'document'), 58: ('round', None, 'b'),
    **_pair(59, 'round', 'check'), 61: ('round', None, 'b'), **_pair(62, 'round', 'cross'), 64: ('round', None, 'b'),
    **{i: ('scrap',) for i in range(65, 73)}, 73: ('tile', 'fedora', 'n'), **{i: ('scrap', True) for i in range(74, 82)},
    82: ('tile', 'fedora', 'p'), **{i: ('scrap',) for i in range(83, 92)}, 92: ('card', True),
    **_pair(93, 'round', 'exclaim'), 95: ('round', None, 'b'), 96: ('plate',),
    **_seq(97, 'arrow', ['up', 'up', 'up', 'down', 'down', 'down']), **{103 + k: ('number', k + 1) for k in range(10)},
}
L[8] = {0: ('digit', '-', 'gold'), 1: ('digit', '+', 'gold'), 2: ('clip',), 3: ('paper', True, None),
        **{i: ('plate',) for i in range(4, 25)}, 25: ('paper', True, None)}
L[27] = {
    0: ('moneyroll',), 1: ('round', 'up', 'n'), 2: ('round', 'up', 'p'), 3: ('round', 'down', 'n'), 4: ('round', 'down', 'p'),
    **_seq(5, 'digit', '0123456789$+-%', 'gold'), 19: ('bar',), 20: ('bar',), **_seq(21, 'digit', digits, 'ink'),
}

# The entry art belongs to the category / filter strips, not the rows of live names.
L[5] = {154: ('board',)}
L[6] = {0: ('digit', '+', 'gold'), 1: ('digit', '-', 'gold'), 2: ('digit', '%', 'gold'), 3: ('tile', 'scales', 'n'),
        4: ('tile', 'cross', 'n'), 5: ('tile', 'cross', 'p'), 6: ('tile', 'cabinet', 'n'), 7: ('tile', 'fedora', 'n')}
L[26] = {**_seq(240, 'arrow', ['up','down','up','down']), 244: ('board',),
         245: ('round','cross','n'), 246: ('round','cross','p'), 254: ('clasp',)}
L[29] = {}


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

# The other pages.
LEGAL = ('gazette','hat','cuffs','shop','scales','badge')
L[9] = {0: ('stack', LEGAL), 1: ('rail',), **_tiles(2, LEGAL, 'p'),
        14: ('tile', 'fist', 'p'), 15: ('tile', 'bust', 'n'), 16: ('tile', 'document', 'n'), 22: ('round', 'coin', 'n'),
        **_seq(23, 'arrow', ['down', 'down', 'up', 'up']), **_pair(27, 'round', 'document'), 29: ('round', None, 'b'),
        30: ('arrow', 'up')}
L[10] = {0: ('card',), **{i: ('flagcloth', i) for i in range(1, 5)}, 5: ('bar',), **_seq(6, 'digit', '0123456789%', 'green'),
         17: ('paper', True, None)}
CASES = ('cuffs','bribe','rope','jail','fist','car','crowd','bomb','knife','pistol','shop')
L[11] = {0: ('stack', CASES, True), **_tiles(1, CASES, 'p')}
L[12] = {0: ('paper', True, None), **_seq(1, 'digit', '0123456789$', 'ink'), **_tiles(12, ['pistol', 'pistol', 'tommy', 'tommy'])}
FINANCE = ('chart','document','bare','dollar','gazette')
L[13] = {0: ('stack', FINANCE), 1: ('rail',), **_tiles(2, FINANCE, 'p'), 12: ('tile', 'gazette', 'p'),
         14: ('tile', 'chart', 'n'), 15: ('tile', 'chart', 'p'), 17: ('curl',), **_pair(18, 'tile', 'document')}
L[14] = {0: ('paper', True, None), 1: ('bar',), 2: ('paper', False, None, True), 3: ('scene', 'house'), 4: ('bar',), 5: ('ledger',)}
L[15] = {0: ('round', 'coin', 'n'), 1: ('ledger',), 2: ('plate',), 3: ('plate',)}
L[16] = {
    0: ('rail',), **_seq(1, 'round', ['bust', 'car', 'pistol'], 'n'), **{i: ('round', None, 'b') for i in (4, 5, 6)},
    **_seq(7, 'arrow', ['up'] * 3 + ['down'] * 3), **_seq(13, 'side', ['tommy', 'tommy', 'shotgun', 'rifle', 'rifle', 'rifle', 'rifle', 'rifle', 'shotgun']),
    **_seq(22, 'side', ['pistol', 'pistol', 'pistol', 'dynamite', 'dynamite', 'dynamite', 'revolver', 'revolver', 'revolver']),
    **_tiles(31, ['tommy', 'document', 'tommy', 'tommy']), **_seq(37, 'side', ['pistol', 'pistol', 'tommy', 'tommy', 'rifle', 'shotgun', 'rifle', 'rifle', 'revolver', 'revolver', 'dynamite', 'dynamite']),
    **_seq(49, 'car', ['sedan', 'sedan', 'truck', 'truck', 'sedan_light', 'sedan_red']), **_pair(55, 'tile', 'car'),
    **_seq(58, 'car', ['sedan', 'sedan', 'sedan', 'truck', 'truck', 'truck', 'sedan_red', 'sedan_red', 'sedan_light']),
    **_pair(67, 'tile', 'car'), **_seq(70, 'car', ['sedan', 'sedan', 'truck', 'truck', 'sedan_light', 'sedan_red']),
    **{i: ('tile', 'document', 'n') for i in range(76, 80)}, **_seq(80, 'arrow', ['up', 'up', 'down', 'down']), 84: ('outline',),
}
L[17] = {0: ('paper', False, None), **_seq(1, 'digit', digits, 'ink'), 11: ('round', 'coin', 'n'),
         **{i: ('paper', False, None) for i in range(12, 16)}, **_seq(16, 'digit', digits, 'ink')}
L[18] = {**{3 * k + s: ('round', ic, 'npb'[s]) for k, ic in enumerate(['dollar', 'cuffs', 'pistol', 'bowl', 'document', 'badge', 'gazette']) for s in range(3)},
         **_seq(21, 'arrow', ['up', 'up', 'up', 'down', 'down', 'down']), 27: ('streets', False), 28: ('streets', True)}
L[19] = {**{i: ('plate',) for i in range(4)}, **{i: ('news',) for i in range(4,16)}}
L[20] = {**{3 * k + s: ('tile', ic if s < 2 else None, 'npb'[s]) for k, ic in enumerate(['shop', 'dollar', 'plan', 'crowd', 'bribe', 'hat', 'gazette', 'trend', 'chart', 'trend', 'compare']) for s in range(3)}}
L[21] = {0: ('spread', True)}
L[22] = {**{i: ('plate', str(i + 1)) for i in range(10)}, 10: ('plate', '+1'), 11: ('plate', '+2'),
         **_trip(12, 'left'), 15: ('card', True), **_seq(16, 'scene', ['deposit']*3 + ['withdraw']*3), 25: ('round', 'badge', 'n'),
         26: ('paper', True, None), 27: ('card', True), 28: ('tile', 'check', 'n'), 29: ('tile', 'cross', 'n'),
         30: ('tile', 'check', 'p'), 31: ('tile', 'cross', 'p'), 32: ('plate',), 33: ('rail',),
         **_seq(34, 'scene', ['dial', 'dial', 'walker', 'walker', 'ship', 'ship', 'note', 'note', 'exit', 'exit']),
         44: ('tile', 'bomb', 'n'), 45: ('tile', 'note', 'n'), 46: ('card',), **_pair(47,'tile','down'), **_pair(49,'tile','left'), **_pair(51,'tile','right'),
         **_pair(53, 'tile', 'plan'), **_pair(55, 'tile', 'document'), **_seq(57, 'scene', ['disc', 'disc', 'disc']),
         60: ('tile', 'bomb', 'p'), 61: ('tile', 'note', 'p'), 62: ('tile', 'cross', 'n'), 63: ('tile', 'cross', 'p'),
         **_seq(64, 'scene', ['trophy', 'trophy', 'trophy']), 67: ('tile', 'play', 'n'), 68: ('tile', 'stop', 'n')}
L[23] = {0: ('scene', 'vault')}
L[24] = {0: ('rail',), **{i: ('sidetab', True) for i in range(1, 6)}, **{i: ('sidetab', False) for i in range(6, 11)},
         **{11 + k: ('marker', k) for k in range(4)}, 15: ('marker', None), 16: ('marker', None),
         **_tiles(17, ['bribe', 'dove', 'cross', 'fist', 'bomb']), **{i: ('tile', 'crowd', 'n') for i in range(22, 31)},
         32: ('stack', ('crowd',)), 33: ('tile', 'bust_hat', 'n'), **{i: ('rail',) for i in range(35, 39)},
         **{i: ('sidetab', (i - 39) % 6 < 3) for i in range(39, 64)}}
L[25] = {0: ('card',), 1: ('scene', 'city'), 2: ('scene', 'trio'), 3: ('paper', True, None)}
L[28] = {0: ('panel',)}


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


def entry(file, index800, w, h):
    return L.get(file, {}).get(index800) or by_shape(w, h)
