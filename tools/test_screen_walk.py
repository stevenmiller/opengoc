# SPDX-License-Identifier: GPL-3.0-or-later
import importlib.util
from pathlib import Path
import tempfile
import unittest

from PIL import Image

SPEC = importlib.util.spec_from_file_location("screen_walk", Path(__file__).with_name("screen_walk.py"))
assert SPEC and SPEC.loader
screen_walk = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(screen_walk)


class ScreenWalkTests(unittest.TestCase):
    def test_hash_is_pixel_based_and_resolution_sensitive(self):
        with tempfile.TemporaryDirectory() as tmp:
            a = Path(tmp) / "a.png"
            b = Path(tmp) / "b.png"
            c = Path(tmp) / "c.png"
            Image.new("RGB", (2, 2), "red").save(a)
            Image.new("RGBA", (2, 2), (255, 0, 0, 255)).save(b)
            Image.new("RGB", (1, 4), "red").save(c)
            self.assertEqual(screen_walk.pixel_hash(a), screen_walk.pixel_hash(b))
            self.assertNotEqual(screen_walk.pixel_hash(a), screen_walk.pixel_hash(c))

    def test_safe_name_removes_path_separators(self):
        self.assertEqual(screen_walk.safe_name("street/640 x 480"), "street_640_x_480")

    def test_diff_png_marks_changed_pixels(self):
        with tempfile.TemporaryDirectory() as tmp:
            old = Path(tmp) / "old.png"
            new = Path(tmp) / "new.png"
            diff = Path(tmp) / "diff.png"
            Image.new("RGBA", (2, 2), (0, 0, 0, 255)).save(old)
            image = Image.new("RGBA", (2, 2), (0, 0, 0, 255))
            image.putpixel((1, 0), (255, 20, 10, 255))
            image.save(new)
            screen_walk.write_diff(old, new, diff)
            with Image.open(diff) as result:
                self.assertEqual(result.getpixel((0, 0)), (0, 0, 0, 0))
                self.assertEqual(result.getpixel((1, 0)), (255, 20, 10, 0))


if __name__ == "__main__":
    unittest.main()
