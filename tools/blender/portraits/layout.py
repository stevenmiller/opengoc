# SPDX-License-Identifier: GPL-3.0-or-later
"""Original casting and costume assignments. Only IDs and sprite counts address the game."""

# Each sitting is six variations: eyes in every frame, hair and lips in
# the first four, noses in the first two. Use one fitting for the skull,
# the millinery and the cutting masks. Coordinates are in the 80-unit
# camera frame, relative to the centre line and up from the bottom.
FACES = 62


def female(number):
    return 33 <= number < 60


def fit(woman, x, z):
    return (x * .86, z * .85 + 13) if woman else (x, z)


# The posed figures of the book's small scenes only. The cards cast by face ID: see cast.py.
COMPLEXIONS = (('915d49', '734a3e', '814e3b'),
               ('c08a66', 'c59778', 'd2a47f', 'bd886a'),
               ('edc6a6', 'e7b994', 'f3ceb0', 'e2b9a0', 'ebc8ad'))


def complexion(number):
    seat = (13 * number + 3) % FACES
    tones = COMPLEXIONS[0 if seat < 7 else 1 if seat < 29 else 2]
    return tones[seat % len(tones)]


# Each run names the first sprite ID and count of one choice, innermost garment first and
# the hat last. These are the back layer's IDs; the front layer has the same runs lower by half.
SUIT = ((52, 4), (44, 8), (28, 8), (36, 8))
PLAIN = ((40, 8), (32, 8), None, (24, 8))
SINGLE = ((1, 1), None, None, None)
COSTUMES = {
    0: SUIT, 1: SUIT, 2: SINGLE, 3: SUIT,
    4: ((38, 6), (22, 8), None, (30, 8)),
    5: ((4, 4), None, None, None),
    6: ((11, 8), None, None, (19, 3)),
    7: ((40, 8), (24, 8), None, (32, 8)),
    8: ((7, 7), None, None, None),
    9: ((15, 3), (9, 3), None, (12, 3)),
    10: ((5, 1), (3, 2), None, None), 11: SINGLE,
    12: ((37, 3), (30, 7), (20, 5), (25, 5)),
    13: PLAIN, 14: PLAIN, 15: PLAIN,
    16: ((24, 8), (16, 8), None, None),
    17: ((32, 8), (24, 8), None, (40, 8)),
    18: ((48, 8), (40, 8), (32, 8), (56, 8)),
    19: ((21, 7), (14, 7), None, None), 20: SINGLE,
}


# What each choice is, in tailor.py's words, from the first front sprite of its run. The game
# deals one choice from every run, so a gap (None, or a run left out) is a bare head or no coat.
TIES = ('tie black', 'tie garnet', 'bow black', 'tie royal')
JACKETS = ('jacket brown', 'jacket pinstripe', 'jacket black', 'jacket navy', 'jacket redstripe', 'jacket pinstripe',
           'jacket black', 'jacket navy')
COATS = ('coat black', 'coat trench', 'coat brown', 'coat mustard')
FEDORAS = ('fedora black', 'fedora brown', 'fedora tan', 'fedora cream')
PRESS = tuple(f'{hat} press' for hat in FEDORAS)
WRAPS = ('lady furcoat taupe taupe', 'lady standcoat black taupe', 'lady standcoat black', 'lady standcoat umber', 'lady standcoat straw')
RIBBON = 'lady blouse white ruffle bow'
GARMENTS = {
    0: {0: COATS, 8: (*FEDORAS, 'boater'), 16: JACKETS, 24: TIES},
    1: {0: ('lady furcoat black black', 'lady cape brown', 'lady cape yellow', 'lady furcoat navy white'),
        8: ('picture navy', 'cloche rust', 'cloche cream', 'cloche green', 'picture straw'),
        16: ('lady scoop red', 'lady scoop black', 'lady scoop yellow', 'lady scoop gold', 'lady camisole', 'lady blouse black',
             'lady blouse black piped')},
    2: {0: ('patrol',)},
    3: {0: (*(coat.replace('coat', 'camera') for coat in COATS), *COATS), 8: PRESS * 2, 16: JACKETS, 24: TIES},
    4: {0: ('over denim', 'over teal', 'sheepskin'), 8: (*FEDORAS[:3], 'cap rust', 'cap grey'),
        16: ('crewcoat grey', 'crewcoat green', 'crewcoat blue', 'crewcoat tan', 'crewcoat navy', 'crewcoat green')},
    5: {0: ('lady coat cream', 'lady coat forest', 'lady coat trench', 'lady coat tan')},
    6: {0: ('apron white black', 'apron white black black', 'apron white tie trench', 'apron white black green', 'apron awning black green',
            'apron ticking black', 'apron black red', 'apron teal black green')},
    7: {0: COATS, 8: (*FEDORAS, 'boater'), 16: ('cleric',) * 8},
    8: {0: ('cassock black white + biretta black', 'cassock black purple + biretta black', 'cassock red open + biretta red',
            'cassock black open + biretta black', 'cassock black', 'cassock black', 'cassock black open')},
    9: {0: ('coat black',), 3: ('fedora black', 'kippa'), 6: ('cassock black open', 'elder long', 'shawl')},
    10: {0: ('tallhat',), 2: ('elder short',)},
    11: {0: ('robe',)},
    12: {2: ('coat black', 'coat brown', 'coat mustard'), 5: ('fedora black',),
         10: ('dinner white', 'dinner black shawl', 'dinner black', 'jacket pinstripe', 'dinner pinstripe shawl', 'dinner white blackshirt',
              'dinner white blackshirt whitetie'),
         17: ('tie black', 'shirt white', 'bow black')},
    13: {0: ('cap olive', 'fedora brown', 'fedora tan', 'cap rust'),
         8: ('jacket brown', 'jacket maroon', 'jacket denim', 'jacket black', 'jacket teal', 'jacket grey'),
         16: ('open white', 'open white loose', 'open turquoise loose', 'open turquoise', 'open sand', 'open sand loose', 'open maroon loose',
              'open maroon')},
    14: {0: ('cap olive', 'fedora brown', 'fedora tan', 'cap rust', 'cap grey'),
         8: ('jacket brown', 'jacket maroon', 'jacket denim', 'jacket grey', 'sheepskin', 'jacket grey', 'sweater'),
         16: ('open white', 'crew black', 'crew white', 'open turquoise', 'open sand', 'polo black', 'crew black', 'open maroon')},
    15: {0: ('cap olive', None, None, 'cap rust', 'cap grey'),
         8: ('dungarees', 'jacket maroon', 'jacket denim', None, 'sheepskin', 'jacket pink', 'sweater'),
         16: ('open white', 'crew black', 'crew white', 'open plaid', 'open lumber', 'vest', 'open bluecheck', 'open redcheck')},
    16: {0: (RIBBON, 'lady blouse white', 'lady blouse white bow braces', 'lady blouse white bodice', 'lady blouse red bow',
             'lady blouse blueprint bow', 'lady blouse coralprint bow', 'lady blouse black')},
    17: {0: WRAPS, 8: ('lady blouse white', 'lady blouse white', 'lady vee yellow', 'lady vee black', 'lady vee pink flower',
                       'lady vee maroon flower', 'lady vee orange', 'lady blouse black'),
         16: ('picture navy', 'beret black', 'beret white', 'picture white', 'picture straw')},
    18: {0: WRAPS, 8: ('lady bolero black', 'lady bolero navy', 'lady bolero olive', 'lady bolero olive', 'lady bolero wine',
                       'lady bolero forest'),
         16: (RIBBON, 'lady blouse linen ruffle bow', 'lady blouse black redbow', 'lady blouse white bow', 'lady vee white', 'lady vee sand',
              'lady vee black', 'lady vee navy'),
         24: ('picture navy', 'picture straw', 'picture white', 'beret black', 'beret white')},
    19: {0: ('lady bolero olive', 'lady bolero grey', 'lady standcoat black', 'lady standcoat umber'),
         7: ('lady blouse grey', 'lady blouse white collar', 'lady blouse tartan', 'lady blouse redcheck', RIBBON, 'lady blouse blueprint bow',
             'lady blouse black')},
    20: {},  # these two come in their own clothes: cast.DRESSED
}
# The game's small set (the start menu and the 640 book) deals some choices in another order or another
# colour, gives the shopkeeper a straw hat that he does not have on the large cards, and leaves two of
# the reporters' jackets off. Everything not named here is the same garment as on the large cards.
FAWN = ('jacket fawn', 'jacket stone')
SMALL = {
    0: {16: ('jacket fawn',), 25: ('tie rust',), 27: ('tie indigo',)},
    1: {2: ('lady cape ochre', 'lady furcoat cobalt white'), 19: ('lady scoop bronze',)},
    3: {0: tuple(coat.replace('coat', 'camera') + ' brass' for coat in COATS), 16: ('jacket fawn',), 21: ('jacket grey', None, None),
        25: ('tie rust',), 27: ('tie indigo',)},
    4: {1: ('over drab',), 11: ('cap moss',), 16: ('crewcoat taupe white', 'crewcoat green white'), 19: ('crewcoat oldgold',),
        21: ('crewcoat green white',)},
    5: {0: ('lady coat forest', 'lady coat pearl', 'lady coat cream', 'lady coat trench')},
    6: {7: ('apron aqua indigo trench', 'boater')},
    12: {3: ('coat trench', 'coat brown'), 14: ('dinner pinstripe shawl brocade',)},
    13: {0: ('cap moss',), 3: ('cap grey',), 8: FAWN, 11: ('jacket midnight', 'jacket bark'),
         18: ('open steel loose', 'open steel', 'open lime', 'open lime loose', 'open khaki loose', 'open khaki')},
    14: {3: ('cap moss',), 8: FAWN, 19: ('open steel', 'open lime'), 23: ('open khaki',)},
    15: {3: ('cap moss',), 9: FAWN[1:], 13: ('jacket slate',), 19: ('open autumn',), 22: ('open tealcheck', 'open scarletcheck')},
    16: {4: ('lady blouse vermilion bow', 'lady blouse aquaprint bow')},
    17: {4: ('lady standcoat trench',), 8: ('lady shell ivory',), 13: ('lady vee charcoal flower',),
         17: ('beret white', 'beret black')},
    18: {4: ('lady standcoat trench',),
         8: ('lady bolero navy', 'lady bolero black', 'lady bolero fawn', 'lady bolero fawn', 'lady bolero crimson'),
         17: ('lady blouse linen ruffle greenbow',), 21: ('lady vee fawn',), 24: ('picture bottle', 'picture copper'),
         27: ('beret white', 'beret black')},
    19: {0: ('lady bolero charcoal', 'lady bolero hazel', 'lady standcoat charcoal', 'lady standcoat soot'), 9: ('lady blouse claret',),
         12: ('lady blouse aquaprint bow',)},
}
# One rendered cell for each garment, eight to a strip.
CELLS = {}
for costumes in (GARMENTS, SMALL):
    for runs in costumes.values():
        for names in runs.values():
            for garment in names:
                if garment and garment not in CELLS:
                    CELLS[garment] = f'wear-{len(CELLS)//8}', len(CELLS) % 8
WEAR = {}
for garment, (sheet, column) in CELLS.items():
    WEAR.setdefault(sheet, []).append(garment)


def hatted(garment):
    """Whether this garment is, or comes with, something on the head that hides the top of the hair."""
    return garment.split(' + ')[-1].split()[0] in ('fedora', 'boater', 'cap', 'patrol', 'biretta', 'tallhat', 'picture', 'cloche', 'beret')


# The part of a hat that the head hides, cut from the same photographs (brims.py).
REAR = {CELLS[garment]: ('behind-' + CELLS[garment][0], CELLS[garment][1]) for garment in CELLS if hatted(garment)}


def costume(number, size=80):
    """Sprite index -> (strip, cell). Clothes are drawn over the head. A hat is in both layers: the back of its
    brim goes behind the head, in the sprite that the game draws there."""
    half = sum(run[1] for run in COSTUMES[number] if run)
    parts = [None] * (half * 2)
    for first, names in [*GARMENTS[number].items(), *(SMALL.get(number, {}).items() if size == 64 else ())]:
        for i, name in enumerate(names):
            parts[first+i] = CELLS[name] if name else None
            parts[half+first+i] = REAR.get(parts[first+i])
    return parts


def hat_run(number):
    """The front sprites of the costume's hat choice, bare heads included."""
    run = COSTUMES[number][3]
    half = sum(run[1] for run in COSTUMES[number] if run)
    return range(run[0]-half, run[0]-half+run[1]) if run else range(0)
