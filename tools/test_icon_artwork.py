# SPDX-License-Identifier: GPL-3.0-or-later
"""Only project icons, the reviewed wordmark and reviewed paintings are publishable."""
from pathlib import Path
import unittest
import public_guard
import make_public_tree


class IconArtworkTest(unittest.TestCase):
    def test_only_exact_artwork_paths_pass(self):
        for path in public_guard.ARTWORK:
            data = (Path(__file__).resolve().parents[1] / path).read_bytes()
            self.assertEqual(public_guard.check_file(path, data), [])
            self.assertIsNone(make_public_tree.drop_reason(path))
        for path in ('assets/other.png', 'assets/other.ico', 'assets/opengoc-256.PNG'):
            self.assertTrue(public_guard.check_file(path, b'\0art'))
            self.assertIsNotNone(make_public_tree.drop_reason(path))
        self.assertTrue(public_guard.check_file('assets/opengoc.ico', b'\0' * 1_000_001))
        for name in (public_guard.TITLE_MASK, *public_guard.PAINTINGS):
            for data in (None, b'', b'\0art', b'OTTO'):
                self.assertTrue(public_guard.check_file(name, data))

    def test_painting_inventory(self):
        folder = Path(__file__).resolve().parent / 'ui_art' / 'painted'
        notes = (folder / 'PROVENANCE.md').read_text(encoding='utf-8')
        files = list(folder.glob('*.png'))
        self.assertEqual(len(files), 13)
        self.assertLess(sum(p.stat().st_size for p in files), 5_000_000)
        self.assertEqual(len(files), len(public_guard.PAINTINGS))
        for path in files:
            key = 'tools/ui_art/painted/' + path.name
            digest = public_guard.PAINTINGS[key]
            self.assertTrue(any(path.name in row and digest in row for row in notes.splitlines()))
            self.assertTrue(public_guard.check_file(key, path.read_bytes() + b'!'))
            self.assertTrue(public_guard.check_file(key + '.png', path.read_bytes()))


if __name__ == '__main__':
    unittest.main()
