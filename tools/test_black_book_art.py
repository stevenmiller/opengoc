# SPDX-License-Identifier: GPL-3.0-or-later
"""The Little Black Book's pencil, on a made-up photograph (no Blender)."""
from pathlib import Path
import re
import tempfile
import unittest

import numpy as np
from PIL import Image

import make_black_book_art as art

ROOT = Path(__file__).resolve().parents[1]


def photograph(folder):
    """A dark box on a light table, as scenes.py leaves it."""
    n = 2 * art.pencil.SIZE
    box = np.zeros((n, n), bool)
    box[n // 3:2 * n // 3, n // 3:2 * n // 3] = True
    normal = np.zeros((n, n, 3))
    normal[..., 2] = 1
    path = Path(folder) / 'box.npz'
    np.savez(path, grey=np.where(box, .02, .7), cover=np.ones((n, n)), depth=np.where(box, 8., 10.), normal=normal, thing=box * 1.)
    return path


class BlackBookArtTest(unittest.TestCase):
    def test_a_drawing_is_dark_where_the_scene_is_and_bare_at_its_edges(self):
        with tempfile.TemporaryDirectory() as folder:
            photo = photograph(folder)
            written = art.draw(photo, Path(folder) / 'out').read_bytes()
            self.assertEqual(written, art.draw(photo, Path(folder) / 'again').read_bytes())     # the same every time
            with Image.open(Path(folder) / 'out/box.png') as picture:
                self.assertEqual(picture.size, (art.SIDE, art.SIDE))
        lead = np.frombuffer(written, np.uint8).reshape(art.SIDE, art.SIDE) / 255
        third = art.SIDE // 3
        self.assertGreater(lead[third + 9:-third - 9, third + 9:-third - 9].mean(), .55)
        self.assertLess(lead[24:third - 9, third:-third].mean(), .25)
        self.assertLess(max(lead[:3].mean(), lead[-3:].mean(), lead[:, :3].mean(), lead[:, -3:].mean()), .03)

    def test_the_game_and_the_scenes_know_the_same_drawings(self):
        game = (ROOT / 'crates/game/src/black_book_sketch.rs').read_text(encoding='utf-8')
        self.assertEqual(int(re.search(r'const SHEET: i32 = (\d+)', game)[1]), art.SIDE)
        build = (ROOT / 'crates/game/build.rs').read_text(encoding='utf-8')
        self.assertEqual(tuple(re.findall(r'"(\w+)"', re.search(r'const DRAWINGS.*?= \[(.*?)\]', build)[1])), art.SECTIONS)
        package = (ROOT / 'tools/make_player_package.ps1').read_text(encoding='utf-8')
        self.assertEqual(tuple(re.findall(r"'(\w+)'", re.search(r'\$bookSections = @\((.*?)\)', package)[1])), art.SECTIONS)
        self.assertEqual(int(re.search(r'\$sheetSide = (\d+)', package)[1]), art.SIDE)
        scenes = (art.SCENES / 'scenes.py').read_text(encoding='utf-8')
        self.assertEqual(tuple(re.findall(r"'(\w+)':", re.search(r'SCENES = \{(.*?)\}', scenes)[1])), art.SECTIONS)
        book = (ROOT / 'docs/player/black-book.md').read_text(encoding='utf-8')
        self.assertEqual(tuple(re.findall(r'^## (\w+) \|', book, re.M)), art.SECTIONS)


if __name__ == '__main__':
    unittest.main()
