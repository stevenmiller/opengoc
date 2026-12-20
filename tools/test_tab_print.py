# SPDX-License-Identifier: GPL-3.0-or-later
"""The study borrows a palette, never sprite pixels. Use synthetic inks here."""
import unittest


class TabPrintTests(unittest.TestCase):
    def test_native_grain_is_repeatable_and_skips_the_key(self):
        try:
            from PIL import Image
        except ImportError:
            self.skipTest('requires Pillow')
        from blender.portraits.tab_print import print_tab

        # The closest slot for the entire black strip is the transparent key.
        palette = [0, 0, 0, 15, 15, 15, 105, 105, 105, 119, 119, 119] + [255, 255, 255]*252
        master = Image.new('RGBA', (80, 48), (112, 112, 112, 255))
        master.paste((0, 0, 0, 255), (0, 0, 12, 48))
        for size in ((40, 24), (20, 12)):
            image = print_tab(master, size, palette)
            self.assertEqual((image.mode, image.size), ('P', size))
            self.assertEqual(image.getpalette(), palette)
            self.assertEqual(set(image.tobytes()), {1, 2, 3})
            self.assertEqual(image.tobytes(), print_tab(master, size, palette).tobytes())


if __name__ == '__main__':
    unittest.main()
