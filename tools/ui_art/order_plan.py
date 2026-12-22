# SPDX-License-Identifier: GPL-3.0-or-later
"""What each order miniature is for. Shared by Blender and the packer, so no imports."""

# Verb numbers from the order table, not positions: the legal list repeats eleven of them.
VERBS = {
    6: 'deal', 9: 'setup', 2: 'books', 7: 'collect', 5: 'rate', 31: 'ship', 8: 'donate',
    1: 'guard', 14: 'patrol', 12: 'explore', 15: 'recruit', 0: 'walk',
    17: 'bribe', 19: 'warn', 18: 'extort', 21: 'raid', 20: 'captive',
    27: 'smash', 24: 'punch', 28: 'torch', 25: 'bomb', 26: 'hit', 23: 'ambush',
}
STAFF = {22: 'drawer', 25: 'promote', 79: 'transfer'}  # bank 0, resting then pressed
# Bank 7: resting, pressed, and unavailable where the card has one.
CARD = {(1, 6, 11): ('priority', 'priority-on', 'priority'), (2, 7, 12): ('private',)*3, (3, 8, 13): ('palm',)*3,
        (56, 57): ('edit', 'edit-on'), (73, 82): ('fedora',)*2, (93, 94, 95): ('repeat',)*3}
# The large book keeps plain card stock at these addresses.
SLIP = {(25, 26, 27): ('bottle',)*3, (28, 29, 30): ('cash',)*3, (31, 32, 33): ('vase',)*3, (38,): ('entrance',),
        (39, 40): ('visitor', 'visitor-on'), (41, 42): ('clerk', 'clerk-on'), (43, 44): ('trade',)*2}
ONLY_SMALL = tuple(dict.fromkeys(name for names in SLIP.values() for name in names))
SUBJECTS = tuple(dict.fromkeys((*VERBS.values(), *STAFF.values(), *(n for names in CARD.values() for n in names), *ONLY_SMALL)))
SIDE = 432

# Printed pixels across a square master, and the model units they cover. An order is
# modelled for a well 30 wide, a staff key for 33, a round key for 23 and the hat for 40.
ORDER = {'large': (36, 36), 'small': (24, 24*30/22)}
STAFF_KEY = {'large': (36, 36), 'small': (24, 24*33/22)}
ROUND = {'large': (36, 36), 'small': (24, 24*23/17)}
WIDE_ROUND = {'large': (36, 36*23/28), 'small': (24, 24*23/21)}
OTHER = {'private': WIDE_ROUND, 'repeat': WIDE_ROUND, 'fedora': {'large': (48, 48), 'small': (36, 36*40/33)},
         **{name: {'small': (54, 54)} for name in ('bottle', 'cash', 'vase')},
         **{name: {'small': (36, 36)} for name in ('visitor', 'visitor-on', 'clerk', 'clerk-on')},
         'entrance': {'small': (108, 108)}, 'trade': {'small': (108, 108)}}


def cuts(name):
    """The large and small stagings of a subject, as {cut: (printed pixels, model units)}."""
    if name in OTHER:
        return OTHER[name]
    if name in VERBS.values():
        return ORDER
    return STAFF_KEY if name in STAFF.values() else ROUND


MASTERS = tuple((name, cut) for name in SUBJECTS for cut in cuts(name))
