# SPDX-License-Identifier: GPL-3.0-or-later
"""File names and frames shared by sundries.py (Blender) and effects.py (the pack)."""
FACINGS, TUMBLE = 8, 12
# Frame sizes keep the original's: the thrown thing in the middle, 23 pixels above the bottom-centre anchor.
THROWN, THROWN_AT = (63, 47), (31.5, 24)
# On the ground 12 pixels above the anchor, in the furniture's tall frame.
REFUSE_AT = (96, 148)
REFUSE = {1: 'sacks', 2: 'bins', 19: 'boxes'}
# One map tile's two street sides, in metres: 96 pixels across each.
CORNER, CORNER_AT = (194, 124), (97, 120)
SIDE, STOREY = 96 / (19 * 2 ** -.5), 67 / (19 * 3 ** .5 / 2)
CORNER_FILE = 'burnt-corner.png'


def flares(d, f):
    """The fuse shows end-on when the bomb flies straight to or from the viewer."""
    return (d == 0 and f % 3 == 1) or (d == 4 and f % 3 == 2)


def thrown(kind, d, f):
    return f'thrown-{kind}-{d}-{f:02d}.png'


def refuse(name, d):
    return f'refuse-{name}-{d}.png'
