# SPDX-License-Identifier: GPL-3.0-or-later
"""The launcher picture and icon tools, on made-up pictures (no Blender)."""
from pathlib import Path
import re
import tempfile
import unittest

from PIL import Image

import generate_icons
import make_launcher_art

ROOT = Path(__file__).resolve().parents[1]


class LauncherArtTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = Path(folder.name)

    def test_pictures_are_the_size_the_launcher_expects(self):
        source = (ROOT / 'crates/launcher/src/desk.rs').read_text(encoding='utf-8')
        sizes = [(2 * int(float(w)), 2 * int(float(h))) for w, h in re.findall(r'Picture = Picture \{ w: ([\d.]+), h: ([\d.]+)', source)]
        self.assertEqual(sizes, list(make_launcher_art.SIZES.values()))

    def test_convert_writes_both_and_refuses_a_draft(self):
        for name, size in make_launcher_art.SIZES.items():
            Image.new('RGBA', size, 'tan').save(self.folder / f'{name}.png')
        out = self.folder / 'out'
        make_launcher_art.convert(self.folder, out)
        for name, size in make_launcher_art.SIZES.items():
            with Image.open(out / f'{name}.jpg') as picture:
                self.assertEqual((picture.size, picture.mode), (size, 'RGB'))
        Image.new('RGB', (688, 480)).save(self.folder / 'desk.png')
        with self.assertRaises(SystemExit):
            make_launcher_art.convert(self.folder, self.folder / 'draft')
        self.assertFalse((self.folder / 'draft').exists())

    def test_icons_hold_every_size_and_two_drawings(self):
        hat = Image.new('RGBA', (1024, 1024))
        hat.paste('red', (200, 300, 800, 600))
        hat.save(self.folder / 'hat.png')
        Image.new('RGBA', (1024, 1024)).save(self.folder / 'ring.png')
        Image.new('RGBA', (1024, 1024), 'navy').save(self.folder / 'skyline.png')
        generate_icons.main(self.folder, self.folder)
        for name in ('opengoc', 'editor'):
            with Image.open(self.folder / f'{name}.ico') as icon:
                self.assertEqual(sorted(icon.ico.sizes()), [(n, n) for n in generate_icons.ICON_SIZES])
                # the small drawing has its own gold rim; this ring layer is empty, so the large one has none
                rim = {n: icon.ico.getimage((n, n)).convert('RGBA').getpixel((n // 2, n // 32))[3] for n in (64, 128)}
                self.assertGreater(rim[64], 200)
                self.assertEqual(rim[128], 0)
        with Image.open(self.folder / 'opengoc-256.png') as logo:
            self.assertEqual(logo.size, (256, 256))


if __name__ == '__main__':
    unittest.main()
