# SPDX-License-Identifier: GPL-3.0-or-later
"""Original casting and costume assignments. Only IDs and sprite counts address the game."""

# Each sitting is six variations: eyes in every frame, hair and lips in
# the first four, noses in the first two. Use one fitting for the skull,
# the millinery and the cutting masks. Coordinates are in the 80-unit
# camera frame, relative to the centre line and up from the bottom.
FACES = 62


def female(number):
    return 33 <= number < 60


# Most of the men are clean-shaven. These lower faces keep a moustache, because the
# game's own picture of the same man has one: face -> which of his four mouths.
MOUSTACHES = {0: (2,), 1: (2, 3), 2: (2,), 3: (2, 3), 5: (2, 3), 9: (2,), 11: (2,), 12: (3,), 14: (3,),
              15: (2,), 16: (3,), 17: (2,), 18: (2,), 19: (2,), 20: (2,), 21: (2,), 22: (2,), 23: (2,),
              25: (2, 3), 30: (3,), 31: (2,), 32: (2,)}


def fit(woman, x, z):
    return (x * .86, z * .85 + 13) if woman else (x, z)


# Alternate original swatches across the cast, independent of the outfits.
COMPLEXIONS = (('915d49', '734a3e', '814e3b'),
               ('c08a66', 'c59778', 'd2a47f', 'bd886a'),
               ('edc6a6', 'e7b994', 'f3ceb0', 'e2b9a0', 'ebc8ad'))


def complexion(number):
    seat = (13 * number + 3) % FACES
    tones = COMPLEXIONS[0 if seat < 7 else 1 if seat < 29 else 2]
    return tones[seat % len(tones)]


# Cloth, tie/scarf, lapel jewellery, hat. Each tuple names the first
# sprite ID and count in a run. The second layer has the same runs below
# the first; only hats paint there. A single-part set gets a complete coat.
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


def costume(number):
    """Sprite index -> (atlas name, cell). Unpainted partners stay clear."""
    coat, tie, pin, hat = COSTUMES[number]
    half = sum(run[1] for run in (coat, tie, pin, hat) if run)
    parts = [None] * (half * 2)
    dress = number in (1, 5, 16, 17, 18, 19)
    for run, sheet in [(coat, 'dress' if dress else 'suit'),
                       (tie, 'scarf' if dress else 'tie'), (pin, 'pin'),
                       (hat, 'bonnet' if dress else 'hat')]:
        if run:
            for i in range(run[1]):
                pos = run[0] + i - (half if run == hat else 0)
                # Leave some paired choices bareheaded, including in formal sets.
                if run != hat or i not in (0, 5):
                    parts[pos] = sheet, (i + number * 3) % 8
    if number == 2:
        parts[:] = [('uniform', 0), ('uniform', 1)]
    return parts
