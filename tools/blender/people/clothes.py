# SPDX-License-Identifier: GPL-3.0-or-later
"""What everybody wears. The original dresses its people from a short list: men in a jacket, a pale raincoat or a dark
overcoat with odd trousers, bareheaded or in one of two hats; women in one of three tops over one of three skirts;
the police in one uniform. Each round below follows one of its looks, whose number comes first (docs/formats/people.md),
in about the shares its look groups have. Plain Python, so the tests and review sheets can read it without Blender."""

# Linear colours. The dark cloth is nearly black: the street light lifts it to the greys of worn wool.
COLOURS = {'soot': (.0215, .0225, .0165), 'night': (.0115, .0160, .0185), 'coal': (.004, .004, .005),
           'navy': (.0045, .0060, .030), 'buff': (.62, .50, .34), 'tobacco': (.115, .045, .0045),
           'raincoat': (.44, .34, .235), 'raincoat-fold': (.24, .18, .115),
           'buff-fold': (.36, .27, .17), 'rust': (.27, .035, .012), 'lapel': (.022, .024, .020),
           'shirt': (.98, .95, .88), 'umber': (.085, .030, .007), 'gold': (.40, .25, .008),
           'felt': (.125, .082, .026), 'felt-band': (.062, .040, .016), 'silver': (.62, .60, .55),
           'black-felt': (.007, .009, .010),
           # women
           'bronze': (.40, .250, .125), 'bronze-light': (.80, .52, .20), 'marine': (.020, .021, .072),
           'spruce': (.009, .0165, .019), 'fur': (.52, .50, .40), 'brick': (.40, .030, .006), 'scarlet': (.62, .008, .030),
           'violet': (.030, .022, .085), 'straw': (.78, .58, .19), 'sapphire': (.020, .013, .085),
           'stocking': (.27, .150, .082), 'dark-stocking': (.075, .028, .010),
           # police
           'patrol': (.0145, .0012, .092), 'harness': (.52, .16, .012),
           # skin and hair
           'skin': (.66, .29, .125), 'dark-skin': (.075, .030, .020), 'dark-skin-light': (.16, .062, .036),
           'brown-hair': (.040, .016, .010), 'black-hair': (.0045, .004, .005), 'blond': (.84, .47, .004)}
# Given a little light of their own, or the evening street turns white linen grey.
GLOW = {'shirt': .9, 'blond': .12}
# Drawn with a metal's shine.
METAL = {'brass': (1, .6, .08)}

# Jackets and coats: cloth, folded lapel, how far the hem hangs below the hip.
CUTS = {'dark': ('soot', 'lapel', -.13), 'navy': ('navy', 'navy', -.13), 'buff': ('buff', 'buff-fold', -.15),
        'tobacco': ('tobacco', 'rust', -.035),
        'raincoat': ('raincoat', 'raincoat-fold', -.37), 'overcoat': ('night', 'lapel', -.37)}
# Heads: skin, hair.
FAIR, BLOND, DARK = ('skin', 'brown-hair'), ('skin', 'blond'), ('dark-skin-light', 'black-hair')
BLACK_HAIR = 'skin', 'black-hair'
# The original look, the cut, what shows between its open fronts, trousers, hat, head.
MEN = {
    'suit': [
        (0, 'dark', 'shirt', 'soot', 'bare', FAIR), (48, 'raincoat', 'shirt', 'soot', 'fedora', FAIR),
        (185, 'navy', 'navy', 'navy', 'banded', BLOND), (231, 'overcoat', 'gold', 'soot', 'bare', DARK),
        (155, 'tobacco', 'gold', 'buff', 'fedora', BLOND), (94, 'raincoat', 'umber', 'buff', 'banded', FAIR),
        (2, 'buff', 'umber', 'soot', 'bare', FAIR), (172, 'overcoat', 'shirt', 'navy', 'fedora', BLOND),
        (296, 'dark', 'shirt', 'buff', 'banded', DARK), (125, 'raincoat', 'navy', 'navy', 'bare', BLOND),
        (106, 'overcoat', 'umber', 'buff', 'banded', FAIR), (7, 'tobacco', 'gold', 'navy', 'bare', FAIR)],
    'coat': [
        (108, 'dark', 'shirt', 'soot', 'bare', BLOND), (87, 'raincoat', 'gold', 'soot', 'banded', FAIR),
        (228, 'overcoat', 'shirt', 'soot', 'bare', DARK), (46, 'buff', 'umber', 'buff', 'fedora', FAIR),
        (128, 'raincoat', 'shirt', 'buff', 'bare', BLOND), (269, 'overcoat', 'navy', 'navy', 'fedora', DARK),
        (9, 'navy', 'navy', 'buff', 'bare', FAIR), (162, 'raincoat', 'umber', 'navy', 'fedora', BLOND),
        (143, 'overcoat', 'gold', 'buff', 'bare', BLOND), (183, 'tobacco', 'gold', 'soot', 'banded', BLOND),
        (13, 'raincoat', 'navy', 'soot', 'bare', FAIR), (300, 'overcoat', 'shirt', 'soot', 'banded', DARK)],
}
# The original look, top, skirt, hat, head.
WOMEN = [
    (324, 'bronze', 'bronze', 'bare', BLACK_HAIR), (340, 'marine', 'brick', 'cap', BLACK_HAIR),
    (356, 'spruce', 'violet', 'bare', BLOND), (402, 'spruce', 'brick', 'brimmed', DARK),
    (363, 'bronze', 'violet', 'cap', BLOND), (328, 'marine', 'violet', 'bare', BLACK_HAIR),
    (378, 'spruce', 'bronze', 'bare', DARK), (332, 'spruce', 'brick', 'bare', BLACK_HAIR),
    (375, 'bronze', 'brick', 'brimmed', BLOND), (361, 'marine', 'bronze', 'cap', BLOND),
    (399, 'spruce', 'violet', 'brimmed', DARK), (344, 'spruce', 'bronze', 'brimmed', BLACK_HAIR)]
# Three policemen in the one uniform, each four times over.
POLICE = [(405, FAIR), (406, BLOND), (407, DARK)]
HATS = {'bare': ('coal', 'coal'), 'fedora': ('felt', 'felt-band'), 'banded': ('black-felt', 'silver'),
        'cap': ('straw', 'bronze-light'), 'brimmed': ('sapphire', 'marine'), 'peaked': ('patrol', 'patrol')}


def original(model, k):
    """The original look that round k of a slot follows."""
    return (POLICE[k % 3] if model == 'officer' else WOMEN[k] if model == 'dress' else MEN[model][k])[0]


def outfit(model, k):
    """What round k of a slot wears: material names, the hat's style and the hem."""
    if model == 'officer':
        _, head = POLICE[k % 3]
        pick = dict(cut='tunic', cloth='patrol', trim='patrol', front=None, pants='coal', hem=-.42)
        style = 'peaked'
    elif model == 'dress':
        _, top, skirt, style, head = WOMEN[k]
        pick = dict(cut='dress', cloth=top, trim='bronze-light' if top == 'bronze' else 'fur', front=None, skirt=skirt,
                    pants='dark-stocking' if head is DARK else 'stocking', hem=-.41 if skirt == 'bronze' else -.46)
    else:
        _, cut, front, pants, style, head = MEN[model][k]
        cloth, trim, hem = CUTS[cut]
        pick = dict(cut=cut, cloth=cloth, trim=trim, front=front, pants=pants, hem=hem)
    hat, band = HATS[style]
    return pick | dict(style=style, hat=hat, band=band, skin=head[0], hair=head[1])
