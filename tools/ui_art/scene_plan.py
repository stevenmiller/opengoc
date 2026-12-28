# SPDX-License-Identifier: GPL-3.0-or-later
"""The later sittings of painted keys. Shared by Blender and the packer, so no imports.

Each sitting is one review batch: `rails` hang in the strips that fittings.py cuts, `columns`
in the City Plan's, `filters` beside the clipboard's lists, `keys` are single frames. A key names its subject, state (0 resting, 1 pressed, 2 unavailable),
rim or rectangle (None where fittings.py cuts a loose round key), and whether its well is round.
`tabs` stand down the edge of a spread, `bare` rails have no key frames of their own yet.
`street` lists the banks outside the book (scene_print.BANKS): (bank, frame) -> [(subject, key rectangle, state, form)].
A subject keeps one picture wherever it appears. It may carry a mark, as in `gear:red`: a
gang's coloured edge, or an overlay such as `gear:hood`. `marks` lists the overlays, and the
cut-out figures that a coloured edge follows.
"""

SIDE = 432

# A master: printed pixels across it, and the model units they cover. Scenes are modelled
# for a square thirty units wide, whatever size it prints at.
KINDS = {
    'order': {'large': (36, 36), 'small': (24, 24*30/22)},
    'tile': {'large': (54, 54*30/39), 'small': (36, 36*30/32)},     # 44 x 43 and 36 x 36 frames
    'door': {'large': (54, 54*30/41), 'small': (54, 54*30/37)},
    'round': {'large': (24, 24*30/20), 'small': (18, 18*30/14)},    # report and order boxes
    'board': {'large': (36, 36*30/32), 'small': (27, 27*30/24)},
    'knob': {'large': (36, 36*30/20)},
    'layer': {'large': (36, 36*30/26), 'small': (24, 24*30/20.5)},  # City Plan keys, 25 to 27 and 19 to 22 px
    'mini': {'large': (36, 36*30/25), 'small': (18, 18*30/15)},     # two thirds as high as they are wide
    'sack': {'large': (36, 36*32/28)},
    'medal': {'large': (54, 54*30/48), 'small': (54, 54*30/36)},
    'lens': {'large': (36, 36), 'small': (24, 24)},                 # paired with key_models.plus, in its own units
    'tab': {'large': (54, 54*30/54), 'small': (54, 54*30/42)},      # as tall as this, seven tenths as wide
    'stance': {'large': (36, 36*30/34), 'small': (36, 36*30/28)},
    'graph': {'large': (48, 48*30/36), 'small': (36, 36*30/28)},
    'seal': {'large': (54, 54*30/49), 'small': (54, 54*30/44)},
    'die': {'small': (24, 24*30/20)},                               # street keys, 24 and 22 px
    'plate': {'large': (36, 36*30/28), 'small': (24, 24*30/20)},    # the same, and 32 px prompts
    'bar': {'small': (36, 36)},                                     # 40 x 20, one picture
    'goods': {'large': (36, 36*30/27)},
    'front': {'large': (72, 72*30/64)},
    'emblem': {'large': (36, 36*30/24)},                            # no ground, cut out of its plate
    'silk': {'large': (72, 72*30/64)},
    'photo': {'large': (288, 288)},  # Resources stock, in the camera of its own studio
    'card': {'large': (108, 108*30/80), 'small': (72, 72*30/64)},   # full-bleed incident cards
}


class Sitting:
    ONLY_SMALL = ()

    def __init__(self, tag, kinds, rails=(), keys=None, columns=(), filters=(), marks=(), stock=None, side=SIDE,
                 tabs=(), bare=(), street=None):
        self.stock, self.SIDE, self.tabs, self.bare, self.street = stock or {}, side, tabs, bare, street or {}
        self.tag, self.kinds, self.rails, self.keys, self.columns = tag, kinds, rails, keys or {}, columns
        self.filters, self.marks = filters, marks
        self.SUBJECTS = tuple(kinds)
        self.MASTERS = tuple((name, cut) for name in kinds for cut in self.cuts(name))

    def cuts(self, name):
        return KINDS[self.kinds[name]]


def _states(bank, first, subject, count, rim, circular, books=('800', '640')):
    return {(res, bank, first+i): (subject, i, rim, circular) for res in books for i in range(count)}


# Order and report boxes, and the specialists' strips.
BOXES = Sitting('02', {
    **dict.fromkeys(('week', 'turned', 'grave', 'stranger', 'jailed', 'gang', 'gold', 'crew', 'bats', 'gunner',
                     'wanted', 'squeal', 'justice', 'ballot', 'evidence', 'shield', 'upsleeve', 'leaving', 'rosette',
                     'profits', 'payoff', 'constable', 'arch', 'accounts',
                     'books_man', 'lawyer', 'heavy'), 'order'),
    'pals': 'tile', 'pal': 'tile', 'pointer': 'tile', 'report': 'round', 'alert': 'round', 'clip': 'board', 'exit': 'door',
    'back': 'knob', 'next': 'knob',
    **dict.fromkeys(('hostage', 'slumped', 'body', 'market', 'premises', 'office'), 'card'),
}, rails=(
    (0, 82, 41, ('week', 'turned', 'grave', 'stranger', 'jailed', 'gang')),
    (0, 83, 53, ('gold', 'crew', 'bats', 'gunner')),
    (9, 0, 2, ('wanted', 'squeal', 'justice', 'ballot', 'evidence', 'shield')),
    (9, 1, 14, ('upsleeve', 'shield', 'leaving', 'rosette')),
    (13, 0, 2, ('profits', 'payoff', 'constable', 'arch', 'accounts')),
    (13, 1, 12, ('accounts',)),
    (2, 107, 108, ('books_man', 'lawyer', 'heavy')),
    (2, 114, 115, ('books_man', 'lawyer', 'heavy')),
), keys={
    **{(res, 0, 86): ('pals', 1, 2, False) for res in ('800', '640')},
    **{(res, 0, 87): ('pointer', 1, 2, False) for res in ('800', '640')},
    **{(res, 0, first+state): (name, state, None, True) for res in ('800', '640')
       for first, name in ((35, 'report'), (38, 'alert'), (99, 'clip')) for state in (0, 1)},
    **_states(0, 109, 'exit', 2, 2, False),
    **_states(0, 117, 'back', 2, 3, True, ('800',)), **_states(0, 120, 'next', 2, 3, True, ('800',)),
    **{(res, bank, i): (name, 0, 0, False) for res in ('800', '640') for bank, i, name in (
        (0, 29, 'hostage'), (0, 91, 'slumped'), (0, 96, 'body'), (0, 98, 'market'), (1, 24, 'premises'), (14, 3, 'office'))},
})

# The City Plan's tool column. The plus lens is one of the approved card keys (key_models.py).
LAYERS = ('bounds', 'person', 'bank', 'value', 'police', 'fist', 'hall', 'gun', 'paper', 'broom')
CITY = Sitting('03', {'minus': 'lens', **dict.fromkeys(('spot',)+LAYERS, 'layer')},
               columns=((0, 1, ('minus', None, 'spot')), (7, 8, LAYERS)),
               keys={(res, 4, first+i): (name, 1, 2, False) for res in ('800', '640')
                     for first, names in ((1, ('minus', None, 'spot')), (8, LAYERS)) for i, name in enumerate(names) if name})

# The clipboard's list filters: (bank, strip, first pressed frame, resting subjects[, pressed subjects]).
# The unavailable frames follow the pressed ones. Two strips of the large book keep their
# pressed frames in another order than their rows.
EDGES = ('red', 'green', 'blue', 'gold', 'white')
YELLOW = ('red', 'green', 'blue', 'yellow')


def _owned(subject, *more):
    return (subject, *(f'{subject}:{edge}' for edge in EDGES), *(f'{subject}:{mark}' for mark in more))


def _shuffled(names, order):
    return tuple(names[i] for i in order)


OFFICIALS = ('mayor', 'chief', 'fed', 'judge', 'judge:lens', 'counsel', 'counsel:lens')
PEOPLE = ('mayor', 'chief', 'fed', 'hood', 'faith', 'newsman', 'works', 'globe')
SITES = ('typewriter', 'gear', 'hearth', 'civic', 'faith', 'portrait', 'land')
KNOWN = ('boss', 'clerk', 'hood', 'hood:red', 'hood:green', 'hood:blue', 'hood:yellow', 'hood:query')
HOMES, LOTS = _owned('house', 'hood'), _owned('land', 'hood')
_BOARD = (
    (26, 0, 1, PEOPLE), (26, 17, 18, OFFICIALS), (26, 32, 33, ('cop', 'cop:pay', 'cop:lens')), (26, 39, 40, ('fed',)),
    (26, 57, 58, ('faith', 'house', 'doll', 'soup')), (26, 66, 67, ('newsman',)),
    (26, 69, 70, ('works', 'refusal', 'jury', 'squeal')), (26, 78, 79, ('globe', 'jury', 'squeal')),
    (26, 209, 210, ('mayor', 'chief', 'hood', 'faith', 'newsman', 'works', 'globe')),
    (26, 229, 230, ('typewriter', 'gear', 'hearth', 'faith', 'portrait')), (26, 85, 86, SITES),
    (26, 100, 101, _owned('typewriter', 'hood', 'gun')), (26, 117, 118, _owned('gear', 'hood', 'gun')),
    (26, 134, 135, _owned('hearth', 'hood', 'gun')), (26, 151, 152, _owned('civic')),
    (26, 179, 180, _owned('portrait', 'hood')), (26, 224, 225, ('hood', 'works')), (26, 247, 248, ('pals', 'pointer')),
    (29, 0, 1, ('mayor', 'chief', 'judge', 'judge:lens', 'counsel', 'counsel:lens')),
    (5, 195, 196, ('pal', 'pals', 'pointer')), (5, 0, 2, PEOPLE),
    (5, 1, 18, SITES, ('typewriter:cash', 'gear:cash', 'hearth:cash', *SITES[3:])),
    (5, 32, 41, ('mayor', 'chief', 'fed', 'judge', 'counsel')),
    (5, 33, 51, ('cop', 'cop:pay', 'cop:lens', 'cop:red', 'cop:green', 'cop:blue', 'cop:yellow')),
    (5, 34, 65, ('cop', 'cop:lens'), ('cop', 'boss')), (5, 35, 69, KNOWN), (5, 36, 85, ('faith', 'house', 'doll', 'soup')),
    (5, 37, 93, ('presskit', 'gazette', 'clock')), (5, 38, 99, ('globe', 'grocer', 'jury')), (5, 39, 105, ('globe', 'witness')),
    (5, 40, 109, KNOWN[:3]+('roadster',)+KNOWN[4:]),
    (5, 127, 128, ('block:all', 'block:red', 'block:green', 'block:blue', 'block:yellow', 'block:white')),
    (5, 140, 141, ('store:cash', 'factory:cash', 'homes:cash')), (5, 147, 148, ('block:all',)),
    (5, 155, 156, ('typewriter', 'gear', 'hearth', 'faith', 'portrait')), (5, 166, 167, ('helmet', 'invoice')),
    (5, 171, 172, ('regalia', 'police', 'helmet', 'handout', 'notepad', 'invoice', 'shoppers')),
    (5, 186, 187, ('mayor', 'chief', 'judge', 'counsel')),
)
BOARD = {
    '800': _BOARD + ((26, 42, 43, ('hood', 'mayor', 'hood:red', 'hood:green', 'hood:blue', 'hood:gold', 'hood:white')),
                     (26, 164, 165, HOMES, _shuffled(HOMES, (5, 6, 3, 4, 1, 2, 0))),
                     (26, 194, 195, LOTS, _shuffled(LOTS, (4, 5, 6, 0, 1, 2, 3)))),
    '640': _BOARD + ((26, 42, 43, ('hood', 'hood:lead', 'hood:red', 'hood:green', 'hood:blue', 'hood:gold', 'hood:white')),
                     (26, 164, 165, HOMES), (26, 194, 195, LOTS)),
}
CLIPBOARD = Sitting('04', {
    **dict.fromkeys(('mayor', 'chief', 'fed', 'hood', 'faith', 'newsman', 'works', 'globe', 'judge', 'counsel', 'cop', 'house', 'doll', 'soup',
                     'refusal', 'jury', 'typewriter', 'gear', 'hearth', 'civic', 'portrait', 'land', 'boss', 'clerk', 'presskit', 'gazette',
                     'clock', 'grocer', 'witness', 'roadster', 'block', 'store', 'factory', 'homes', 'helmet', 'invoice', 'regalia', 'handout',
                     'notepad', 'shoppers', 'hood_cut', 'cop_cut', 'block_cut',
                     'over_hood', 'over_gun', 'over_lens', 'over_pay', 'over_cash', 'over_lead', 'over_query'), 'layer'),
    **dict.fromkeys(('scales', 'income', 'payment', 'register', 'fedora'), 'mini'),
    'daybook': 'tile', 'sack': 'sack', 'coin': 'medal', 'dynamite': 'medal',
}, filters=BOARD, marks=('hood_cut', 'cop_cut', 'block_cut', 'over_hood', 'over_gun', 'over_lens', 'over_pay', 'over_cash', 'over_lead', 'over_query'), keys={
    **{(res, 6, 3+i): (name, 0, 2 if res == '800' else 1, False) for res in ('800', '640')
       for i, name in enumerate(('scales', 'income', 'payment', 'register', 'fedora'))},
    **{(res, 9, 28): ('report', 1, 4, True) for res in ('800', '640')},
    **_states(13, 14, 'daybook', 2, 2, False), **_states(13, 18, 'sack', 2, 2, False, ('800',)),
    ('800', 15, 0): ('coin', 0, 2, True), ('800', 17, 11): ('coin', 0, 2, True), ('640', 17, 11): ('dynamite', 0, 2, True),
})

# Resources: hand over, take back, and the market. The weapon and car rows keep the outline of
# the approved models (dragging uses it) and are printed again from `stock`.
_WELLS = {'800': (4, 3, 30, 29), '640': (4, 3, 22, 21)}
_MARKET = {'800': (13, 24, 48, 59), '640': (10, 20, 37, 47)}
RESOURCES = Sitting('05', {**dict.fromkeys(('arm', 'disarm', 'lend', 'reclaim'), 'layer'), 'stocklist': 'tile', 'selloff': 'tile'}, keys={
    **{(res, 16, first+state): (name, state, _WELLS[res], False) for res in ('800', '640')
       for first, name in ((31, 'disarm'), (34, 'arm'), (55, 'lend'), (67, 'reclaim')) for state in (0, 1)},
    **{(res, 16, first+state): (name, state, tuple(v+state for v in _MARKET[res]), False) for res in ('800', '640')
       for first, name in ((76, 'stocklist'), (78, 'selloff')) for state in (0, 1)},
})
_GUNS = ('twins', 'tommy', 'rifle', 'shotgun', 'revolver', 'bundle')
STOCK = Sitting('05s', dict.fromkeys(('saloon', 'sedan', 'truck', 'coupe', *_GUNS), 'photo'), side=864, stock={
    **{first+i: (name, 'card', tone) for name, first in zip(_GUNS, (22, 13, 19, 16, 28, 25)) for i, tone in enumerate(('lit', 'pressed', 'dull'))},
    **{37+2*n+i: (name, 'list', tone) for n, name in enumerate(_GUNS) for i, tone in enumerate(('dull', 'lit'))},
    **{first+2*n+i: (name, 'list', tone) for first in (49, 70) for n, name in enumerate(('saloon', 'truck', 'coupe'))
       for i, tone in enumerate(('dull', 'lit'))},
    **{58+3*n+i: (name, 'card', tone) for n, name in enumerate(('sedan', 'truck', 'coupe')) for i, tone in enumerate(('lit', 'pressed', 'dull'))},
})

# The side tabs, the Gangs page, the graph keys, the prisoners' and rivals' rails and the
# newspaper's seals. Then the Options page and its banners, which are larger pictures.
_GANGS = ('red', 'green', 'blue', 'gold')
_SEALS = ('deals', 'arrests', 'crimes', 'charity', 'deaths', 'politics', 'front')
_SEAL_AT = {'800': (12, 12, 61, 61), '640': None}
_SEAL_640 = ((13, 10, 57, 54), (12, 10, 52, 50), (13, 10, 57, 54), (13, 11, 58, 55), (12, 10, 53, 51), (13, 11, 58, 55), (14, 11, 58, 55),
             (12, 10, 53, 51), (14, 11, 58, 55), (14, 11, 59, 55), (12, 10, 53, 51), (14, 11, 59, 55), (14, 11, 58, 55), (12, 10, 53, 51),
             (14, 11, 58, 55), (14, 11, 58, 55), (12, 10, 53, 51), (14, 11, 59, 55), (11, 11, 56, 55), (10, 10, 51, 51), (11, 11, 56, 55))
_GRAPHS = {0: 'power', 3: 'assets', 6: 'turf', 9: 'ranks', 12: 'loyalty', 15: 'gunner', 18: 'wanted'}
_STYLES = {21: 'line', 24: 'bars', 27: 'mine', 30: 'everyone'}
RIVALS = Sitting('06', {
    **dict.fromkeys((*(f'caller_{c}' for c in (*_GANGS, 'white')), *(f'aside_{c}' for c in (*_GANGS, 'white')), *(f'snitch_{c}' for c in _GANGS), 'underboss'), 'tab'),
    **dict.fromkeys(('handclasp', 'peace', 'truce', 'hostile', 'war', *(f'men_{c}' for c in (*_GANGS, 'white'))), 'stance'),
    **dict.fromkeys((*(v for v in (*_GRAPHS.values(), *_STYLES.values()) if v not in ('gunner', 'wanted')), 'barman', 'spy', 'planner',
                     'strapped', 'beating', 'burial', 'release', *(f'don_{c}' for c in _GANGS), 'files'), 'graph'),
    **dict.fromkeys(_SEALS, 'seal'),
}, tabs=(
    ('lip', 24, 0, tuple(f'aside_{c}' for c in (*_GANGS, 'white')), 1, 6, tuple(f'caller_{c}' for c in (*_GANGS, 'white'))),
    ('booth', 24, 35, ('snitch_green', 'snitch_blue', 'snitch_gold'), 39, 42), ('booth', 24, 36, ('snitch_red', 'snitch_blue', 'snitch_gold'), 45, 48),
    ('booth', 24, 37, ('snitch_red', 'snitch_green', 'snitch_gold'), 51, 54), ('booth', 24, 38, ('snitch_red', 'snitch_green', 'snitch_blue'), 57, 60),
    ('face', 0, 30, ('underboss',)*8, 63, None),
), bare=((2, 5, 6, ('spy', 'planner')), (2, 10, 11, ('strapped', 'beating', 'burial', 'release')),
         (2, 19, 20, tuple(f'don_{c}' for c in _GANGS))), keys={
    **{(res, 24, 17+i): (name, 0, 2, False) for res in ('800', '640') for i, name in enumerate(('handclasp', 'peace', 'truce', 'hostile', 'war'))},
    **{(res, 24, 22+2*i): (f'men_{c}:{c}', 0, 2, False) for res in ('800', '640') for i, c in enumerate((*_GANGS, 'white'))},
    # Two pixels inside the crew tile on the strip (pieces.stack).
    # The loose cover has another two pixels of red trim.
    ('800', 24, 32): ('pals', 0, (22, 54, 58, 90), False),
    ('640', 24, 32): ('pals', 0, (18, 43, 46, 71), False),
    **{(res, 24, 33): ('barman', 1, 4, False) for res in ('800', '640')},
    **{(res, 20, first+state): (name, state, (3, 5)[state] if first < 21 else 2, False) for res in ('800', '640')
       for first, name in (*_GRAPHS.items(), *_STYLES.items()) for state in (0, 1)},
    **_states(2, 125, 'files', 2, 2, False),
    **{(res, 2, 35): ('coin', 0, 2, True) for res in ('800', '640')},
    **{(res, 18, 3*k+state): (name, state, _SEAL_AT[res] or _SEAL_640[3*k+state], True) for res in ('800', '640')
       for k, name in enumerate(_SEALS) for state in range(3)},
})
_WIDE = {
    'strongbox': {'large': (288, 288*30/217), 'small': (216, 216*30/175)},
    'view': {'large': (108, 108*30/88), 'small': (108, 108*30/71)},
    'banner': {'large': (216, 216*30/188), 'small': (216, 216*30/151)},
    'poster': {'large': (144, 144*30/125), 'small': (108, 108*30/100)},
    'small': {'large': (72, 72*30/59), 'small': (54, 54*30/49)},
    'mark': {'large': (54, 54*30/41), 'small': (54, 54*30/31)},
    'card': {'large': (144, 144*30/128), 'small': (108, 108*30/106)},
}
KINDS.update({'wide_'+name: cuts for name, cuts in _WIDE.items()})


def _framed(bank, first, name, states=2):
    """Edge to edge at rest, inside a red line when pressed."""
    return {(res, bank, first+state): (name, state, 2 if state == 1 else 0, False) for res in ('800', '640') for state in range(states)}


OPTIONS = Sitting('06w', {
    'deposit': 'wide_strongbox', 'withdraw': 'wide_strongbox', 'watch': 'wide_view', 'suitcase': 'wide_view', 'liner': 'wide_view',
    'piano': 'wide_banner', 'ticket': 'wide_banner', 'records': 'wide_banner', 'goblet': 'wide_poster', 'cityview': 'wide_small',
    'pages': 'wide_small', 'bang': 'wide_mark', 'tune': 'wide_mark', 'play': 'wide_mark', 'stop': 'wide_mark', 'signature': 'wide_card',
    'towers': 'wide_card', 'unknown': 'wide_card',
}, side=864, keys={
    **_framed(22, 16, 'deposit', 3), **_framed(22, 19, 'withdraw', 3), **_framed(22, 34, 'watch'), **_framed(22, 36, 'suitcase'),
    **_framed(22, 38, 'liner'), **_framed(22, 40, 'piano'), **_framed(22, 42, 'ticket'), **_framed(22, 57, 'records', 3),
    **_framed(22, 64, 'goblet', 3),
    **{(res, 22, i): (name, state, 2, False) for res in ('800', '640')
       for i, name, state in ((53, 'cityview', 0), (54, 'cityview', 1), (55, 'pages', 0), (56, 'pages', 1), (67, 'play', 0), (68, 'stop', 0))},
    # 60-63 (the sound keys) are drawn in sound_marks.py: plain khaki keys, as in the original.
    **{(res, 22, 25): ('signature', 0, 3, True) for res in ('800', '640')},
    **{(res, 25, i): (name, 0, 0, False) for res in ('800', '640') for i, name in ((1, 'towers'), (2, 'unknown'))},
})

# Toolbars, popups, the message log and the prompts. Same frames in every resolution, in the
# street's palette. States: 0 resting, 1 pressed, 2 unavailable, 3 a new message, 4 silenced.
_VIEWS = ('halt', 'query', 'lens_plan', 'lens_roof', 'lens_block', 'spot', 'round_up', 'let_go')
_MAN = ('focus', 'switch_view', 'revoke', 'hold', 'alight')
_ORDERS = ('fire', 'brawl', 'tail', 'stroll', 'bolt', 'nix')
_LOG = ('sidearm', 'crooks', 'exclaim', 'tally')
_TRADE = ('cease', 'repair', 'boarded', 'sellout')
_OWNER = ('every', 'owned', 'racket')
_FILTERS = ('filter_red', 'filter_green', 'filter_blue', 'filter_gold', 'lawman', 'agency')
_STEPS = ('log_first', 'log_back', 'log_next', 'log_last')


# Pictures that change when their key is down, and the City Plan's tools as the toolbars show them.
_ON = {name: name+'_on' for name in ('lens_plan', 'lens_roof', 'lens_block', 'round_up', 'let_go', 'swap', 'hollow', 'bar_bounds')}
_TOOLS = ('bar_bounds', 'person', 'bar_bank', 'bar_value', 'bar_police', 'fist', 'bar_hall', 'bar_gun', 'bar_paper', 'broom')


def _strip(names, own=None):
    """24 px keys side by side; the view on show is a blank one."""
    return [('blank' if i == own else name, (24*i, 0, 24*i+24, 24), 0, 'key') for i, name in enumerate(names)]


def _down(names):
    return tuple(_ON.get(name, name) for name in names)


def _row(bank, first, names, state, size=(24, 24), form='key'):
    return {(bank, first+i): [(name, (0, 0, *size), state, form)] for i, name in enumerate(names)}


def prompt_size(index):
    """The pressed rim projects one pixel past each end of the plate.
    The first four frames use the reverse order, with the letter sticking up.
    """
    down = (index % 2 == 1) != (index < 4)
    return (57 if down else 55, 32 if index < 4 else 31 if index >= 14 else 30)


def _medal(index):
    """A picture in a disc as high as its plate. Cancel (4, 5) has the same down thumb as No (8, 9), drained of colour."""
    w, h = prompt_size(index)
    x = (w-h)//2
    name = ('thumb_down', 'thumb_up', 'thumb_down', 'thumb_up', 'again', ('joined', 'parted')[index % 2])[index//2-2]
    return [(name, (x, 0, x+h, h), index % 2, 'medal:quiet' if index < 6 else 'medal')]


_ICONS, _SHOP, _MESSAGES, _TAGS, _PROMPTS = 'icons', 'shop', 'log', 'tags', 'prompts'
STREET = Sitting('07', {
    **dict.fromkeys((*(v for v in _VIEWS if v != 'spot'), *(v for v in _ON.values() if v != 'swap_on'), 'blank', 'onward', 'hollow', *(v for v in _TOOLS if v.startswith('bar_')), *_MAN, *_ORDERS, *_LOG, *(v+'_lit' for v in _LOG), 'envelope', *_TRADE, 'takings', *_OWNER, *_FILTERS,
                     'iris', 'wastebasket', *_STEPS, 'kick', 'homeward', 'wage'), 'die'),
    **dict.fromkeys(('swap', 'swap_on', 'turnover', 'turnover_back', 'letter', 'letter_out', 'again', 'joined', 'parted', 'thumb_up', 'thumb_down'), 'plate'),
    **dict.fromkeys(('hats', 'papers'), 'bar'), **dict.fromkeys(('barrel', 'banknote', 'amphora'), 'goods'), 'arcade': 'front',
}, street={
    (_ICONS, 0): _strip((*_VIEWS, 'swap', 'hollow'), 4), (_ICONS, 1): _strip((*_VIEWS, *_TOOLS), 3), (_ICONS, 2): _strip((*_VIEWS, *_TOOLS), 2),
    (_ICONS, 3): _strip(_MAN), (_ICONS, 4): [(name, (4, 4+22*i, 26, 26+22*i), 0, 'key') for i, name in enumerate(_ORDERS)],
    (_ICONS, 5): _strip(_LOG), (_ICONS, 6): _strip(_TRADE), (_ICONS, 7): _strip(_OWNER), (_ICONS, 81): _strip((*_LOG, *_FILTERS)),
    **_row(_ICONS, 9, _down((*_VIEWS, 'swap', 'hollow', 'onward', *_TOOLS, *_MAN)), 1), **_row(_ICONS, 35, ('blank',)*3, 0),
    **_row(_ICONS, 38, _ORDERS, 1, (22, 22)), **_row(_ICONS, 49, tuple(v+'_lit' for v in _LOG), 3), **_row(_ICONS, 53, ('envelope',), 0),
    **_row(_ICONS, 54, ('envelope', 'log_back', 'log_next'), 1), **_row(_ICONS, 57, (*_LOG, 'envelope'), 4), **_row(_ICONS, 62, ('blank',)*2, 0),
    **_row(_ICONS, 64, ('takings', *_TRADE[1:]), 1), **_row(_ICONS, 68, ('blank',)*4, 0), **_row(_ICONS, 72, _OWNER, 1), **_row(_ICONS, 75, ('blank',)*3, 0),
    **_row(_ICONS, 79, ('turnover', 'turnover_back'), 0, (32, 32)), **_row(_ICONS, 82, _FILTERS, 4),
    (_MESSAGES, 0): _strip(('iris', 'wastebasket')), (_MESSAGES, 1): _strip(_STEPS),
    **_row(_MESSAGES, 2, ('iris', 'wastebasket', *_STEPS), 1), **_row(_MESSAGES, 8, ('iris', 'wastebasket', *_STEPS), 2),
    **{(_SHOP, 3*i+state): [(name, (0, 0, 26, 25), state, 'key')] for i, name in enumerate(('kick', 'homeward', 'wage')) for state in range(3)},
    **_row(_SHOP, 9, ('arcade',), 0, (64, 64), 'full'), **_row(_SHOP, 12, ('barrel', 'banknote', 'amphora'), 0, (36, 36), 'disc'),
    # Tagged people: the pressed key comes first. Only the first two pairs are drawn by the game.
    **{(_TAGS, 2*i+rest): [(name, (0, 0, 40, 20), 1-rest, 'key')] for i, name in enumerate(('hats', 'papers')) for rest in (0, 1)},
    **{(_TAGS, 4+2*i+rest): [(names[rest], (0, 0, 40, 20), 1-rest, 'coin')] for i, names in enumerate(
        (*(('thumb_down',)*2, ('thumb_up',)*2)*2, ('again',)*2, ('joined', 'parted'))) for rest in (0, 1)},
    **{(_PROMPTS, i): [(name, (0, 0, *prompt_size(i)), state, 'coin')] for i, name, state in (
        (0, 'letter_out', 1), (1, 'letter', 0), (2, 'letter_out', 1), (3, 'letter', 0))},
    **{(_PROMPTS, i): _medal(i) for i in range(4, 16)},
}, keys={
    # The job card's own thumbs. Its true tick and cross (59, 60, 62, 63) stay as they are.
    **{(res, 7, i): (name, state, 'medal', 'medal') for res in ('800', '640') for name, state, frames in (
        ('thumb_down', 0, (0, 55)), ('thumb_down', 1, (5, 54)), ('thumb_down', 2, (10,)),
        ('thumb_up', 0, (4,)), ('thumb_up', 1, (9,)), ('thumb_up', 2, (14,))) for i in frames},
})

# The front end, in its own palette: the leader's page and the flags beside his portrait. The two
# sets of flags hang differently, but the outline comes from the frame and the cloth is the same.
MENU = Sitting('08', {
    'mars': 'emblem', 'venus': 'emblem', 'likeness': 'plate', 'turnout': 'plate',
    **{f'flag_{c}_{side}': 'silk' for c in _GANGS for side in ('left', 'right')},
}, street={
    ('menu', 3): [('mars', (34, 2, 59, 27), 0, 'cut')], ('menu', 4): [('venus', (34, 2, 59, 27), 0, 'cut')],
    ('menu', 7): [('likeness', (0, 0, 32, 32), 0, 'key')], ('menu', 8): [('turnout', (0, 0, 32, 31), 0, 'key')],
    **{('flags', 8*rest+2*i+right): [(f'flag_{c}_{("left", "right")[right]}', (0, 0, 53 if right and not rest else 48, 64), 0, 'full')]
       for rest in (0, 1) for i, c in enumerate(_GANGS) for right in (0, 1)},
})

SITTINGS = (BOXES, CITY, CLIPBOARD, RESOURCES, STOCK, RIVALS, OPTIONS, STREET, MENU)
# The module that models each sitting's subjects, by tag.
MODULES = {'02': 'scenes_boxes', '03': 'scenes_city', '04': 'scenes_clipboard', '05': 'scenes_resources', '05s': 'scenes_stock',
           '06': 'scenes_rivals', '06w': 'scenes_options', '07': 'scenes_street', '08': 'scenes_menu'}
