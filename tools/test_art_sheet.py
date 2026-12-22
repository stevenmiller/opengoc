# SPDX-License-Identifier: GPL-3.0-or-later
"""art_sheet.py on small invented banks: no game files are read."""
import contextlib
import io
import struct
import tempfile
import unittest
from pathlib import Path

from PIL import Image

import art_sheet as sheet
import make_placeholder_pack as placeholder
from ui_art.convert import bmp


def bank(*frames):
    """A .spr bank of (width, height, value) squares."""
    out = bytearray(struct.pack('<I', len(frames)))
    offset = 4 + 16 * len(frames)
    pixels = bytearray()
    for w, h, value in frames:
        out += struct.pack('<6hI', w, h, 0, 0, w, h, offset + len(pixels))
        pixels += bytes([value]) * (w * h) if isinstance(value, int) else value
    return bytes(out + pixels)


def jasc(colours):
    return 'JASC-PAL\n0100\n256\n' + ''.join(f'{r} {g} {b}\n' for r, g, b in colours)


def write(root, rel, data):
    path = Path(root) / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    if isinstance(data, str):
        path.write_text(data, encoding='ascii')
    else:
        path.write_bytes(data)


GREYS = [(i, i, i) for i in range(256)]


def fake(folder):
    install, pack = Path(folder) / 'install', Path(folder) / 'pack'
    write(install, 'Graphics/game.pal', jasc(GREYS))
    write(pack, 'Graphics/game.pal', jasc([(i, 0, 0) for i in range(256)]))
    write(pack, 'manifest.toml', 'id = "fake"\ncategories = ["graphics"]\nsound_provenance = "a "quoted" word"\n')
    write(install, 'Graphics/Menu/Main Menu.bmp', bmp(4, 4, GREYS, bytes([9]) * 16))
    write(pack, 'Graphics/Menu/Main Menu.bmp', bmp(4, 4, GREYS, bytes([90]) * 16))
    write(pack, 'Graphics/Menu/KitExtra.bmp', bmp(4, 4, GREYS, bytes([50]) * 16))
    write(install, 'Graphics/Menu/Unused.bmp', bmp(4, 4, GREYS, bytes([1]) * 16))
    # a shared name the install spells in another case; frame 1 of the pack is the numbered stand-in,
    # frame 2 has no original
    write(install, 'Graphics/ARROWS.spr', bank((5, 5, 7), (5, 5, 7)))
    write(pack, 'Graphics/Arrows.spr', bank((6, 6, 8), (32, 32, placeholder.tile(1)), (6, 6, 8)))
    write(install, 'Graphics/TagButtons.spr', bank((3, 3, 4)))
    # a bank no section names must still reach the sheet
    write(pack, 'Graphics/Mystery.spr', bank((2, 2, 3)))
    write(pack, 'Sound/x.wav', b'RIFF')
    return pack, install


class ReaderTests(unittest.TestCase):
    def test_people(self):
        look = bytes([0] + [255] * 24)
        data = struct.pack('<H', 1) + look
        data += struct.pack('<H', 1) + struct.pack('<IHI', 1, 0, 0)
        data += bytes([1, 1, 1])  # one animation, one direction, one frame
        data += bytes([1]) + struct.pack('<H', 1) + bytes([0, 2])
        data += struct.pack('<I', 2) + b''.join(struct.pack('<6hI', 1, 1, x, 0, 8, 8, 0) + bytes([5]) for x in (1, 2))
        data += b''.join(bytes([1]) + struct.pack('<I', 0) if layer == 0 else bytes([0]) for layer in range(25))
        people = sheet.parse_people(data)
        self.assertEqual(sheet.person_layers(people, 0, 0, 0, 0), [1])
        with self.assertRaises(ValueError):
            sheet.parse_people(data + b'\0')

    def test_vehicles(self):
        data = struct.pack('<I', 1) + bytes([1])  # one sprite, one type
        data += bytes([1, 1, 1]) + bytes([1]) + struct.pack('<H', 0) + bytes([0])
        data += bytes([1, 2, 1, 0, 0, 1, 1]) + struct.pack('<H', 0)  # one door part
        data += struct.pack('<6hI', 1, 1, 0, 0, 8, 8, 0) + bytes([5])
        types, sprites = sheet.parse_vehicles(data)
        self.assertEqual(types[0][0], [[[[0]]]])
        self.assertEqual(len(types[0][1]), 1)
        self.assertEqual(len(sprites), 1)

    def test_heads(self):
        def text(value):
            return struct.pack('<I', len(value) + 1) + value + b'\0'

        def numbers(*values):
            return struct.pack(f'<I{len(values)}I', len(values), *values)

        layer = numbers(1) + struct.pack('<II', 3, 0)
        data = struct.pack('<I', 1) + text(b'coat') + struct.pack('<I', 1) + layer + layer
        data += struct.pack('<II', 1, 1) + numbers(0) + struct.pack('<I', 1) + numbers(0) + numbers(0)
        data += struct.pack('<I', 1) + text(b'face') + struct.pack('<II', 0, 6)
        data += struct.pack('<12I', 1, 2, 3, 4, 5, 6, 1, 1, 2, 6, 4, 4) + struct.pack('<H', 3)
        heads = sheet.parse_heads(data)
        self.assertEqual(heads['files'], ['coat'])
        self.assertEqual(heads['faces'][0]['style'], 3)
        self.assertEqual(heads['clothes'][0][0], ([[3]], [[0]]))

    def test_frames_of_different_size_line_up_at_the_bottom_centre(self):
        grey = sheet.np.repeat(sheet.np.arange(256, dtype=sheet.np.uint8)[:, None], 3, 1)
        small = [((2, 2, 4, 8, 10, 10), bytes([9]) * 4)]
        wide = [((2, 2, 9, 18, 20, 20), bytes([9]) * 4)]
        old, new = sheet.shared_canvas(sheet.layered(small, [0], grey), sheet.layered(wide, [0], grey))
        self.assertEqual((old.size, new.size), ((2, 2), (2, 2)))

    def test_shared_canvas_keeps_positions(self):
        dot = Image.new('RGBA', (2, 2), (1, 2, 3, 255))
        old, new = sheet.shared_canvas([(10, 10, dot)], [(13, 11, dot)])
        self.assertEqual(old.size, (5, 3))
        self.assertEqual(old.getchannel('A').getbbox(), (0, 0, 2, 2))
        self.assertEqual(new.getchannel('A').getbbox(), (3, 1, 5, 3))


class PageTests(unittest.TestCase):
    def test_pages_stay_short_and_lose_nothing(self):
        section = sheet.Section('icons', 'many')
        for i in range(900):
            section.add(f'#{i}', Image.new('RGBA', (32, 32), (1, 1, 1, 255)), Image.new('RGBA', (32, 32), (2, 2, 2, 255)))
        big = Image.new('RGBA', (800, 600), (3, 3, 3, 255))
        section.add('big', big, big)
        pages = sheet.paginate([section])
        self.assertGreater(len(pages), 1)
        self.assertTrue(all(height <= sheet.PAGE_H for _, height, _ in pages))
        self.assertEqual(sum(1 for _, _, entries in pages for e in entries if e[0] == 'item'), 901)
        for width, height, entries in pages:
            for _, x, y, (_, (w, h, _, _)) in (e for e in entries if e[0] == 'item'):
                self.assertLessEqual(x + w, width)
                self.assertLessEqual(y + h, height)

    def test_a_tall_cell_later_in_a_row_does_not_overrun_the_page(self):
        section = sheet.Section('icons', 'mixed')
        for i in range(400):
            size = (20, 300 if i % 7 == 6 else 20)
            picture = Image.new('RGBA', size, (1, 1, 1, 255))
            section.add(f'#{i}', picture, picture)
        pages = sheet.paginate([section])
        self.assertGreater(len(pages), 1)
        self.assertTrue(all(height <= sheet.PAGE_H for _, height, _ in pages))
        self.assertEqual(sum(1 for _, _, entries in pages for e in entries if e[0] == 'item'), 400)

    def test_empty_pictures_are_not_items(self):
        section = sheet.Section('icons', 'empty')
        self.assertFalse(section.add('nothing', Image.new('RGBA', (4, 4)), None))
        self.assertEqual(sheet.paginate([section]), [])


class SheetTests(unittest.TestCase):
    def test_whole_run(self):
        with tempfile.TemporaryDirectory() as folder:
            pack, install = fake(folder)
            root = Path(folder) / 'review'
            with contextlib.redirect_stdout(io.StringIO()):
                result, pages = sheet.generate(pack, root, install, 'abc123')
            labels = {i.label: i for s in result.sections for i in s.items}
            self.assertEqual(labels['Main Menu.bmp'].old.getpixel((0, 0))[:3], (9, 9, 9))
            self.assertEqual(labels['Main Menu.bmp'].new.getpixel((0, 0))[:3], (90, 90, 90))
            self.assertEqual(labels['Arrows #0'].old.size, (5, 5))
            self.assertEqual(labels['Arrows #0'].new.getpixel((0, 0))[:3], (8, 0, 0))
            self.assertEqual(labels['Arrows #1'].tag, 'STAND-IN')
            self.assertIsNone(labels['Arrows #2'].old)
            self.assertIn('Mystery #0', labels)
            gaps = ' | '.join(a for a, _ in result.gaps)
            self.assertIn('Unused.bmp', gaps)
            self.assertIn('TagButtons.spr', gaps)
            self.assertIn('Arrows.spr frames 1', gaps)
            extras = ' | '.join(a for a, _ in result.extras)
            self.assertIn('KitExtra.bmp', extras)
            self.assertIn('Arrows.spr frames 2', extras)
            out = root / 'abc123'
            index = (out / 'index.html').read_text(encoding='utf-8')
            names = [n for _, found in pages.values() for n, _ in found]
            self.assertTrue(names)
            for name in names:
                self.assertIn(name, index)
                with Image.open(out / name) as page:
                    self.assertLessEqual(page.height, sheet.PAGE_H)
            self.assertIn('Graphics/Mystery.spr', index)
            self.assertTrue((root / '00-start-here.png').is_file())

    def test_refuses_a_work_tree(self):
        with tempfile.TemporaryDirectory() as folder:
            pack, install = fake(folder)
            (Path(folder) / 'clone' / '.git').mkdir(parents=True)
            with self.assertRaises(SystemExit):
                sheet.generate(pack, Path(folder) / 'clone' / 'sheet', install, 'abc')


if __name__ == '__main__':
    unittest.main()
