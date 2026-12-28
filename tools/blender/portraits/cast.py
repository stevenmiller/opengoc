# SPDX-License-Identifier: GPL-3.0-or-later
"""Who sits for each face ID: complexion, build, four haircuts, six expressions and four mouths.

The game gives several IDs the same person, so they share a sitter here. The notes describe what
the game's own picture of that person shows, in words; every number is our own sculpt and dye.
A moustache or chin beard is listed only on the take where that same man has one.
"""
from dataclasses import dataclass, replace


@dataclass(frozen=True)
class Look:
    faces: tuple
    skin: str
    hair: tuple          # bust.hairdo: style, colour, second colour
    eyes: tuple          # bust.eyes: brow, then lids and spectacles
    mouths: tuple        # bust.mouth: shape, facial hair; a woman's lipstick last
    brow: str = '241812'
    whisker: str = '241812'
    iris: str = 'brown'
    # Build. Half-widths at the temple, cheekbone and jaw, how square the jaw's corner is,
    # the height of the chin and half its width.
    temple: float = 15.7
    cheek: float = 16
    jaw: float = 13.6
    corner: float = .82
    chin: float = 23.4
    point: float = 5
    ridge: float = 1.6
    bone: float = 1.8
    hollow: float = .5
    nose: float = 1
    drop: float = 0
    lips: float = 1
    lid: float = 1
    ear: float = 1
    shadow: float = .28
    age: float = 0


RED, WINE, CORAL, ROSE, BARE, PLUM = 'c2222b', '7d1c25', 'd8392a', 'b4574f', 'a06a50', '43262e'

MEN = (
    Look((0, 2), '583a25', ('crop black', 'middle black', 'buzz mahogany', 'bald black'),
         ('calm', 'bold narrow', 'calm narrow', 'calm narrow', 'calm', 'calm shades'),
         ('full', 'full chevron', 'full pencil goatee', 'full'), '17100d', '17100d',
         temple=15.4, cheek=15.6, jaw=13, corner=.79, point=4.7, ridge=1.3, nose=1.18, lips=1.35, shadow=.12),
    Look((1, 25), '523521', ('bald black', 'crop black', 'flat black', 'flatpart black'),
         ('calm', 'bold', 'raised', 'raised', 'calm', 'raised wire'),
         ('full', 'full', 'full pencil goatee', 'full chevron frown'), '17100d', '17100d',
         temple=16.2, cheek=16.6, jaw=15, corner=.86, chin=22.6, point=6, ridge=1.8, nose=1.3, lips=1.4, ear=1.1, shadow=.12),
    Look((3, 5), 'd0a274', ('crop black', 'left black', 'crop black', 'high black'),
         ('calm narrow', 'calm', 'fierce narrow', 'fierce narrow thin', 'calm narrow wire', 'raised narrow'),
         ('', 'tight', 'frown droop', 'droop goatee'), '15100e', '15100e', 'black',
         temple=16.2, cheek=17, jaw=14.6, corner=.83, chin=24, point=5.6, ridge=1, bone=1.5, hollow=.2, nose=1.1, shadow=.1),
    Look((4, 26), 'cc9e72', ('crop black', 'left black', 'buzz grey', 'crop black'),
         ('calm tired', 'calm', 'fierce', 'calm', 'flat', 'calm thin'), ('', 'tight', 'wry', ''), '15100e', '15100e', 'black',
         temple=15.4, cheek=16, jaw=14.8, corner=.9, chin=23, point=6.4, ridge=1.3, hollow=.3, nose=1, shadow=.12),
    Look((6, 8), 'e6bc99', ('bald blond', 'crop blond', 'curly blond', 'right gold'),
         ('flat', 'fierce', 'flat', 'low', 'flat wire', 'flat'), ('tight', 'frown droop', 'tight', 'frown'), '8f7440', 'c9a655', 'blue',
         temple=15.3, cheek=15.2, jaw=12.6, corner=.8, chin=22.2, point=4.6, ridge=2.1, bone=2.2, hollow=1.3, nose=1.05, drop=.7, age=.45),
    Look((7, 27), 'e9bf9d', ('slick sandy', 'left gold chestnut', 'fringe sandy', 'temples gold'),
         ('flat', 'fierce', 'flat tired', 'calm', 'calm', 'flat round'), ('tight', 'frown', 'pencil', 'tight'), '8b6236', 'eab25a', 'blue',
         temple=14.8, cheek=15.6, jaw=14, corner=.88, chin=21.8, point=6.2, ridge=1.5, bone=2.4, hollow=1.5, nose=.95, drop=.4, ear=1.15,
         age=.3),
    Look((9, 11), 'cd9468', ('bald black', 'slick black', 'middle black', 'left black'),
         ('calm', 'low', 'calm', 'fierce', 'fierce thin', 'calm'), ('wry', 'droop', 'pencil goatee', 'frown'), '17100d', '17100d',
         temple=15.6, cheek=16.8, jaw=15.4, corner=.88, chin=23.2, point=7, ridge=1.9, bone=2, hollow=.4, nose=1.05, shadow=.34),
    Look((10, 28), 'da9c78', ('crop dark', 'temples dark', 'right dark', 'buzz grey'),
         ('calm', 'calm', 'fierce wire', 'fierce wire', 'calm', 'fierce wire'), ('', 'tight', '', 'frown'), '2a1712', '2a1712', 'grey',
         temple=15.9, cheek=16, jaw=12.4, corner=.76, chin=21.4, point=4.6, ridge=1.7, bone=2.3, hollow=1.6, nose=1.05),
    # The same casting as the one above in another suit of clothes; a shade fairer.
    Look((13, 29), 'dea380', ('crop dark', 'temples dark', 'right dark', 'buzz grey'),
         ('calm', 'calm', 'fierce wire', 'fierce wire', 'calm', 'fierce wire'), ('', 'tight', '', 'frown'), '2a1712', '2a1712', 'grey',
         temple=15.9, cheek=16, jaw=12.6, corner=.77, chin=21.4, point=4.8, ridge=1.7, bone=2.3, hollow=1.5, nose=1.05),
    Look((12, 14), 'e8c79c', ('crop auburn', 'right auburn', 'crop red', 'tall rusty'),
         ('low', 'low', 'calm', 'low', 'low monocle', 'raised tired'), ('tight', 'frown', 'tight', 'tent'), '4a2416', '5a2413', 'green',
         temple=14.7, cheek=15, jaw=12.6, corner=.82, chin=22.8, point=5.4, ridge=1.7, bone=1.6, hollow=.7, nose=.9, drop=.5),
    Look((15, 17), 'e3b395', ('bald black', 'slick black', 'middle black', 'crop black'),
         ('fierce', 'calm', 'calm', 'calm round', 'calm', 'calm'), ('tight', 'frown pencil', 'tent', 'tight'), '17100d', '17100d',
         temple=14.9, cheek=15.4, jaw=13.2, corner=.84, chin=22, point=5.4, ridge=1.7, bone=1.7, hollow=.6, nose=.95, drop=.6),
    Look((16, 30), 'c29467', ('left black', 'crop black', 'buzz grey', 'left black'),
         ('calm', 'fierce', 'fierce', 'bold', 'calm', 'fierce thin'), ('', 'wry', 'frown', 'droop'), '15100e', '15100e',
         temple=15.8, cheek=16.4, jaw=14, corner=.8, chin=22.8, point=5, ridge=2.1, bone=2.4, hollow=.9, nose=1.15, shadow=.34),
    Look((18, 20), 'dcae84', ('tuft chestnut', 'right dark', 'middle dark', 'tall dark'),
         ('low', 'fierce', 'fierce', 'low', 'calm wire', 'flat'), ('tight', '', 'tent', 'tight'), '33201a', '3a2418', 'grey',
         temple=16.6, cheek=16.6, jaw=14.8, corner=.88, chin=22.8, point=6.6, ridge=1.6, bone=1.7, hollow=.4, nose=1, ear=1.2),
    Look((19, 31), 'e5c0a6', ('crop black', 'crop sandy', 'left black', 'pate black'),
         ('low', 'bold', 'bold', 'bold', 'low', 'bold thin'), ('frown', 'frown', 'droop', 'tight'), '17100d', '17100d',
         temple=15.6, cheek=16, jaw=14.8, corner=.88, chin=22.2, point=6.6, ridge=1.8, bone=1.8, hollow=.7, nose=1, shadow=.38),
    Look((21, 23), 'dfb89d', ('crop chestnut', 'crop blond', 'right auburn', 'buzz silver'),
         ('flat', 'fierce', 'calm', 'calm', 'calm thin', 'calm'), ('tight', 'frown droop', 'pencil goatee', 'tight'), '6a5140', '4c3427', 'blue',
         temple=15.2, cheek=15.8, jaw=14.8, corner=.9, chin=21.2, point=7.2, ridge=1.8, bone=2, hollow=1.2, nose=1, age=.35),
    Look((22, 32), 'e8bf90', ('crop auburn', 'right auburn', 'buzz grey', 'temples auburn auburn'),
         ('low', 'raised', 'raised', 'low', 'flat', 'calm thin'), ('', '', 'pencil', ''), '3a2018', '6a2a14', 'grey',
         temple=15.8, cheek=16.4, jaw=15.2, corner=.87, chin=23, point=6.2, ridge=1.4, bone=1.3, hollow=.1, nose=1.05, shadow=.16),
    Look((24,), 'e7c7b0', ('fringe chestnut', 'receding rusty', 'peak rusty', 'middle rusty'),
         ('low', 'low', 'bold', 'low', 'flat wire', 'low'), ('', 'chevron', 'tight', 'frown'), '4a2718', '4a2718', 'grey',
         temple=16, cheek=16.4, jaw=14.6, corner=.86, chin=20.8, point=5.8, ridge=1.7, bone=1.6, hollow=.9, nose=.95, drop=1, shadow=.42),
)

WOMEN = (
    Look((33,), '5c3c2a', ('bob black', 'afro black', 'long black', 'bangs black'),
         ('calm', 'calm', 'calm narrow', 'calm', 'calm', 'calm wire'), ('full a03038', 'full '+WINE, 'full a03038', 'full '+WINE),
         '1d1310', temple=14.6, cheek=15.2, jaw=11.8, corner=.76, chin=23.4, point=3.8, nose=1.12, lips=1.3),
    Look((34, 37, 50), 'a8744c', ('short black', 'long black', 'long black', 'bob black'),
         ('calm', 'low', 'flat narrow', 'calm', 'calm', 'calm wire'), (PLUM, PLUM, RED, PLUM),
         '33211a', temple=14.6, cheek=15.4, jaw=12.2, corner=.79, chin=23.8, point=4, nose=1.05, lips=1.05),
    Look((35,), 'efc59d', ('bun black', 'long black', 'topknot black', 'bob black'),
         ('flat', 'calm', 'calm tint', 'low', 'flat', 'calm wire'), (BARE, 'full '+BARE, BARE, 'c08a68'),
         '3a2a20', iris='black', temple=14.9, cheek=15.7, jaw=12.4, corner=.76, chin=23.8, point=3.7, bone=1.2, hollow=.2, nose=.9),
    Look((36, 51), 'f0c6a0', ('short black', 'bob black', 'long black', 'buns dark'),
         ('raised', 'calm', 'raised narrow', 'calm', 'raised thin', 'calm thin'), (BARE, ROSE, ROSE, BARE),
         '4a3528', iris='black', temple=14.7, cheek=15.5, jaw=11.8, corner=.77, chin=22.6, point=4, bone=1.3, hollow=.3, nose=.9),
    Look((38, 52), 'e4bba2', ('short pale', 'waves pale', 'pageboy pale', 'tail pale'),
         ('low', 'low', 'calm narrow', 'flat narrow', 'low', 'low wire'), (RED, WINE, 'full '+CORAL, RED),
         '6b5038', iris='blue', temple=14.4, cheek=15.2, jaw=11.8, corner=.78, chin=23, point=4.2, bone=2, hollow=.9),
    Look((39,), 'dfa584', ('buns brown', 'mane brown', 'long black', 'waves brown'),
         ('calm', 'calm', 'bold', 'calm tint', 'calm', 'calm wire'), ('7f3231', WINE, '7f3231', '8f3b36'),
         '33201a', temple=14.8, cheek=15.8, jaw=12.4, corner=.8, chin=23.4, point=4.4, nose=1.08),
    Look((40, 53), 'f3dac5', ('layers black', 'layers black', 'layers copper', 'fringed brown'),
         ('low', 'low', 'calm', 'flat', 'low', 'low wire'), (WINE, '80503f', RED, 'c5605a'),
         '3d2c24', iris='grey', temple=14.5, cheek=15.2, jaw=11.4, corner=.75, chin=22.8, point=3.6, bone=2, hollow=.8, nose=.88),
    Look((41,), 'e5ba9f', ('bob ginger', 'plaits olive', 'bangs ginger olive', 'curtain olive'),
         ('raised', 'bold', 'calm', 'calm', 'raised', 'calm wire'), ('882f35', '6f2a2a', '85423d', '9a4a45'),
         '5a3c28', iris='green', temple=14.9, cheek=15.8, jaw=12.6, corner=.79, chin=23, point=4.4),
    Look((42, 54), 'f5dec9', ('fringed ginger', 'bob ginger brown', 'long ginger brown', 'fall ginger'),
         ('calm', 'bold', 'raised narrow', 'low', 'calm', 'calm thin'), (RED, RED, 'full '+CORAL, 'full '+RED),
         '553526', iris='green', temple=14.5, cheek=15.2, jaw=11.8, corner=.77, chin=23, point=4, bone=1.7, hollow=.6),
    Look((43,), 'dea582', ('flick black', 'mane black', 'flick black', 'flick black'),
         ('low', 'low', 'low', 'flat narrow', 'low', 'low shades'), ('8a3536', '7d2f30', '5f2224', '8a3536'),
         '1d1412', iris='black', temple=14.9, cheek=16, jaw=12.6, corner=.8, chin=23.6, point=4.4, nose=1.1),
    Look((44, 55), 'efc6a4', ('fringed black', 'bangs black', 'waves black', 'long black'),
         ('low', 'low', 'calm', 'low', 'low', 'low thin'), ('6b1620', 'full '+WINE, 'full '+CORAL, RED),
         '1f1613', iris='black', temple=14.7, cheek=15.6, jaw=11.8, corner=.74, chin=23, point=3.6, bone=1.9, hollow=.5, nose=.95, lips=1.15),
    Look((45,), 'e6bea3', ('bob dark', 'pageboy dark', 'fall dark', 'waves steel'),
         ('calm', 'low', 'flat', 'calm tint', 'calm', 'low wire'), ('c06a52', 'wry b6402c', 'c06a52', ROSE),
         '35231b', temple=14.6, cheek=15.3, jaw=12, corner=.8, chin=22.6, point=4.6, hollow=.9, nose=1.02, age=.35),
    Look((46, 56), 'f4dccb', ('fringed black', 'mane black', 'layers black', 'long black'),
         ('low', 'low', 'flat narrow', 'calm', 'low', 'calm wire'), ('9c2130', '5e2a2a', RED, RED),
         '261b18', iris='grey', temple=14.5, cheek=15.3, jaw=11.4, corner=.74, chin=22.6, point=3.6, bone=1.8, hollow=.7, nose=.88),
    Look((47,), 'dfb39c', ('bangs chestnut', 'fall chestnut', 'waves chestnut', 'pageboy blond'),
         ('calm', 'low', 'calm tint', 'flat narrow', 'calm', 'calm wire'), ('7d3238', '9a5350', '4b1a22', ROSE),
         '4f3423', iris='blue', temple=14.9, cheek=15.7, jaw=12.2, corner=.78, chin=23.2, point=4.2, hollow=.7),
    Look((48, 57), 'f4dcc8', ('layers copper', 'layers ginger', 'layers black', 'layers copper'),
         ('raised', 'bold', 'calm', 'calm', 'raised', 'bold wire'), ('b5484a', '6f1a24', 'd05048', ROSE),
         '4d3224', iris='brown', temple=14.6, cheek=15.4, jaw=11.6, corner=.77, chin=23.2, point=3.8, bone=1.6),
    Look((49,), 'e5bca2', ('bob ginger', 'bob pale', 'bangs ginger', 'fall pale'),
         ('low', 'bold', 'flat', 'calm', 'low', 'low wire'), ('a3212f', WINE, 'a3212f', ROSE),
         '5b3c29', iris='blue', temple=14.4, cheek=15.1, jaw=12, corner=.82, chin=22.8, point=4.6, bone=1.8, hollow=.8),
    Look((58,), 'e7bfa5', ('short pale', 'tail pale', 'long pale', 'short pale'),
         ('calm', 'low', 'calm tint', 'low', 'calm', 'calm wire'), ('7a1c26', '4b1a22', CORAL, 'c93a34'),
         '6d4c36', iris='brown', temple=14.3, cheek=15.2, jaw=11.6, corner=.77, chin=22.4, point=4, bone=1.9, hollow=.9),
    Look((59,), 'f4dacb', ('bob black', 'bangs black', 'split black', 'long black'),
         ('calm', 'bold', 'raised', 'calm tint', 'calm', 'low'), ('b06a62', '8a4238', 'd0605a', 'c4625c'),
         '221816', iris='grey', temple=14.8, cheek=15.6, jaw=12, corner=.77, chin=23, point=4, bone=1.4, hollow=.3),
)

# Two heads who always come in their own clothes (cast.DRESSED): older men, new sculpts and not likenesses.
OLDER = (
    Look((60,), 'd69670', ('thin umber',)*4, ('calm tired',)*6, ('wry',)*4, '4a3020', '4a3020', 'brown',
         temple=15.8, cheek=16.4, jaw=14, corner=.84, chin=21.4, point=5.6, ridge=2, bone=2, hollow=1.1, nose=1.1, drop=.8, ear=1.15,
         shadow=.2, age=.8),
    Look((61,), 'dca68a', ('thin silver',)*4, ('flat tired',)*6, ('tight',)*4, '6b5a4c', '6b5a4c', 'blue',
         temple=16.4, cheek=17.4, jaw=15, corner=.85, chin=21.6, point=6, ridge=1.4, bone=1, hollow=-.3, nose=1.2, drop=.5, lips=.85, ear=1.1,
         shadow=.16, age=.7),
)
DRESSED = {60: ('dinner white blackshirt whitetie',), 61: ('shirt white', 'jacket tweed')}

SITTERS = {number: look for look in (*MEN, *WOMEN, *OLDER) for number in look.faces}

# The game's small set (64 px) casts some IDs differently: another woman for 37, 49 and 58 changed over,
# haircuts dealt in another order, and a moustache where the large set has none. The rest are the same people.
SMALL = {number: look for look in (
    replace(SITTERS[10], eyes=('calm', 'calm', 'fierce', 'fierce', 'calm', 'calm wire'), mouths=('', 'tight', 'pencil', '')),
    replace(SITTERS[13], eyes=('calm', 'calm', 'fierce', 'fierce', 'calm', 'calm wire'), mouths=('', 'tight', 'pencil', '')),
    replace(SITTERS[34], faces=(34, 50), hair=('flick black', 'long black', 'short black', 'bob black'), mouths=('7d2f2c', PLUM, RED, PLUM)),
    replace(SITTERS[36], hair=('bob black', 'long black', 'buns dark', 'short black')),
    Look((37,), 'f4d6c6', ('short black', 'tail pale', 'split pale', 'pageboy pale'),
         ('calm', 'raised', 'calm narrow', 'low', 'low', 'low wire'), ('8a2632', WINE, WINE, '5a1a24'),
         '241a17', iris='grey', temple=14.5, cheek=15.3, jaw=11.8, corner=.77, chin=23, point=4, bone=1.7, hollow=.6, nose=.92),
    replace(SITTERS[38], hair=('waves pale', 'pageboy pale', 'tail pale', 'short pale'), mouths=('8a3036', WINE, 'full '+CORAL, RED)),
    replace(SITTERS[44], hair=('bangs black', 'waves black', 'long black', 'fringed black')),
) for number in look.faces}
SMALL.update({49: SITTERS[58], 58: SITTERS[49]})


def sitter(number, size=80):
    return SMALL.get(number, SITTERS[number]) if size == 64 else SITTERS[number]


def strip(number, size=80):
    """The rendered strip of this ID at this size."""
    look = sitter(number, size)
    return f'{"face" if SITTERS[look.faces[0]] is look else "small"}-{look.faces[0]}'


EXTRAS = tuple(dict.fromkeys(name for name in (strip(n, 64) for n in SMALL) if name.startswith('small')))


def lead(number):
    """The ID whose render every other ID of the same person shares."""
    return SITTERS[number].faces[0]


def whiskers(number, size=80):
    """The mouths, of the four, on which this sitter has a moustache or beard."""
    marks = {'pencil', 'chevron', 'droop', 'tent', 'brush', 'curl', 'goatee', 'beard'}
    return tuple(k for k, mouth in enumerate(sitter(number, size).mouths) if marks & set(mouth.split()))
