# SPDX-License-Identifier: GPL-3.0-or-later
"""The binary exception covers only the project-owned icon assets."""
import unittest
import public_guard
import make_public_tree


class IconArtworkTest(unittest.TestCase):
    def test_only_exact_artwork_paths_pass(self):
        for path in public_guard.ARTWORK:
            self.assertEqual(public_guard.check_file(path, b'\0art'), [])
            self.assertIsNone(make_public_tree.drop_reason(path))
        for path in ('assets/other.png', 'assets/other.ico', 'assets/opengoc-256.PNG'):
            self.assertTrue(public_guard.check_file(path, b'\0art'))
            self.assertIsNotNone(make_public_tree.drop_reason(path))
        self.assertTrue(public_guard.check_file('assets/opengoc.ico', b'\0' * 1_000_001))


if __name__ == '__main__':
    unittest.main()
