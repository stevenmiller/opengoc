# SPDX-License-Identifier: GPL-3.0-or-later
"""Six sitters only. Blender -b --factory-startup -t 3 --python-exit-code 1
-P tools/blender/portraits/options.py -- STUDY [A B C]

Use a fresh scratch directory outside the pack. This compared three heads before the cast was modelled;
the cards now come from bust.py and tailor.py.
"""
import sys
from math import exp
from pathlib import Path

# Name, face, hair, eyes, nose, lips, then the wardrobe cells back to front.
# These are studio casting choices, not selections from an install.
CAST = (
    ('Boss', 2, 0, 2, 1, 3, [('suit', 0), ('tie', 2), ('pin', 0)]),
    ('Lieutenant in stripes', 11, 1, 1, 0, 1, [('suit', 3), ('tie', 0), ('hat', 3)]),
    ('Young hood', 24, 0, 0, 1, 0, [('suit', 2), ('tie', 1)]),
    ('Older hood', 7, 1, 4, 0, 1, [('suit', 1), ('tie', 5), ('hat', 2)]),
    ('Woman', 36, 0, 0, 0, 0, [('dress', 1), ('scarf', 7), ('pin', 4)]),
    ('Officer', 21, 1, 2, 1, 2, [('uniform', 1), ('uniform', 0)]),
)


def soften(x, y, z):
    # Taper the chin, lower the ears a little and tuck the square corners
    # of the pomade into a dome. Don't move the collar or hat seat.
    temple = min(1, max(0, (abs(x) - 13) / 3))
    skull = max(0, (z - 60) / 13)
    jaw = exp(-((z - 28) / 8)**2)
    x *= 1 - .16 * jaw - .31 * skull**2 - .045 * temple
    z += 2.3 * exp(-((z - 23) / 10)**2) * min(1, max(0, (-y - 5) / 5))
    z -= .017 * x*x * skull
    z -= 1.7 * temple * exp(-((z - 46) / 7)**2)
    return x, y * .84, z


def main():
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import render
    import studio
    import options_sculpt

    class Soft(render.Model):
        def fit(self, woman):
            self.vertices = [soften(*v) for v in self.vertices]
            super().fit(woman)

        def place(self, x):
            obj = super().place(x)
            obj.modifiers.new('Soften', 'SUBSURF').render_levels = 1
            return obj

    output, *only = sys.argv[sys.argv.index('--') + 1:]
    scene = studio.init()
    for option in only or 'ABC':
        if option not in ('A', 'B', 'C'):
            raise ValueError(option)
        root = Path(output) / option
        root.mkdir(parents=True, exist_ok=True)
        for _, number, *_ in CAST:
            models = []
            for take in range(6):
                if option == 'A':
                    m = Soft()
                    render.legacy_sitting(m, number, take)
                else:
                    m = options_sculpt.sitting(number, take, option == 'C')
                models.append(m)
            studio.shoot(scene, models, root / f'face-{number}.png')


if __name__ == '__main__':
    main()
