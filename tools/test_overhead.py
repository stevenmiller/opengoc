# SPDX-License-Identifier: GPL-3.0-or-later
"""Exercise the overhead mesh recipes without running Blender."""
import pathlib
import sys
import unittest
from unittest.mock import patch


class OverheadTests(unittest.TestCase):
    def test_clay_is_an_isolated_accent(self):
        studio = pathlib.Path(__file__).resolve().parent / 'blender'
        with patch.dict(sys.modules, bpy=object()), patch.object(sys, 'path', [str(studio), *sys.path]):
            from buildings import overhead as top

            warm = {ink for ink, (r, g, b) in top.ROOF_PAINT.items() if r > 1.2 * max(g, b)}
            self.assertEqual(warm, {'clay'})
            slots = []
            for base in top.layout.REPEATS:
                for slot in range(4):
                    mesh = top.Top()
                    if slot:
                        top.alternate(mesh, base, slot - 1)
                    else:
                        top.roof_piece(mesh, base)
                    # Count pitches, not clay chimney pots.
                    if 'shade_clay' in mesh.inks:
                        slots.append(slot)
            # The fourth slot is only used on one checkerboard parity.
            self.assertEqual(set(slots), {3})
            self.assertLess(5 * len(slots), 4 * len(top.layout.REPEATS))

            with patch.object(top, 'gable_strips') as pitch:
                for name, build, _, _ in top.jobs():
                    if name.startswith(('plan-', 'court-')):
                        pitch.reset_mock()
                        build(top.Top())
                        self.assertLessEqual(sum(c.args[1] == 'clay' for c in pitch.call_args_list), 1, name)


if __name__ == '__main__':
    unittest.main()
