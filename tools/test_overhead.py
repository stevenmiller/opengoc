# SPDX-License-Identifier: GPL-3.0-or-later
"""Exercise the overhead mesh recipes without running Blender."""
import pathlib
import sys
import unittest
from unittest.mock import patch


class OverheadTests(unittest.TestCase):
    def setUp(self):
        studio = pathlib.Path(__file__).resolve().parent / 'blender'
        for change in (patch.dict(sys.modules, bpy=object()), patch.object(sys, 'path', [str(studio), *sys.path])):
            change.start()
            self.addCleanup(change.stop)

    def test_every_piece_covers_its_tile_in_known_paints(self):
        from buildings import citymap, mapkit, overhead_layout as layout
        names = set()
        for name, build, size, _ in citymap.jobs():
            sheet = mapkit.Sheet()
            build(sheet)
            names.add(name)
            self.assertLessEqual(set(sheet.inks), set(citymap.PAINTS), name)
            if name in (layout.plan_name(61), layout.roof_name(88)):
                continue    # only the raised line: the street shows through
            # Something level lies under every printed pixel.
            covered = set()
            for face in sheet.faces:
                points = [sheet.vertices[i] for i in face]
                xs, ys, zs = zip(*points)
                if len(points) == 4 and max(zs) - min(zs) < 1e-6 and len(set(xs)) == 2 and len(set(ys)) == 2:
                    covered.update((x, y) for x in range(max(0, round(min(xs))), min(size, round(max(xs))))
                                   for y in range(max(0, round(min(ys))), min(size, round(max(ys)))))
            self.assertEqual(len(covered), size * size, name)
        self.assertEqual(len(names), layout.ROOFS + 3 * len(layout.VARIANTS) + layout.BORDERS + layout.PLAN
                         + 3 * len(layout.COURTS) + layout.LOWBORDERS)

    def test_markers_and_framed_pictures_match_the_packer(self):
        from buildings import overhead_layout as layout
        from vehicles import map_marks
        self.assertEqual(set(map_marks.PLAN), set(layout.PICTURES.values()))
        for name, draw, scale, x, y, size in map_marks.jobs():
            sheet = map_marks.fitted(draw, scale, x, y)
            self.assertLessEqual(set(sheet.inks), set(map_marks.PAINTS), name)
            # A marker fills its cell but never drifts out of it.
            xs, ys, _ = zip(*sheet.vertices)
            self.assertLess(max(-min(xs), -min(ys), max(xs) - size, max(ys) - size), 3, name)

    def test_overlay_cuts_stay_inside_the_tile(self):
        from buildings import overhead_layout as layout
        for keys, size in ((layout.ROOF_KEYS, layout.ROOF_SIZE), (layout.PLAN_KEYS, layout.PLAN_SIZE)):
            for n, spec in keys.items():
                for x0, y0, x1, y1, *holes in spec:
                    self.assertTrue(0 <= x0 < x1 <= size and 0 <= y0 < y1 <= size, n)
                    self.assertTrue(all(len(hole) == 4 for hole in holes), n)


if __name__ == '__main__':
    unittest.main()
