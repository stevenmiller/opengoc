# SPDX-License-Identifier: GPL-3.0-or-later
"""Shared sizes of the alternative tab sitting: Blender renders them, Pillow prints them."""

SUBJECTS = ('trio', 'audit', 'lawyer', 'counsel', 'gazette', 'stats', 'city', 'safe')
UNIT = 10                                         # master pixels for each printed pixel
CUTS = {'800': 'large', '640': 'small'}
FRAMES = {'large': (80, 42), 'small': (62, 31)}   # printed pixels: the opening plus a margin
HELP = {'large': (52, 47), 'small': (42, 45)}     # the whole button
MASTERS = {f'tab-{name}-{cut}': FRAMES[cut] for name in SUBJECTS for cut in FRAMES}
MASTERS |= {f'help-{state}-{cut}': HELP[cut] for state in ('up', 'down') for cut in HELP}
