# SPDX-License-Identifier: GPL-3.0-or-later
"""The mixed book's indexed controls, with synthetic colours and frames."""
import unittest

import pack_layout
from ui_art import layout, registration, verbs


COLOURS = tuple((i, i, i) for i in range(256))
BOOK = pack_layout.book()


def bank(res, file):
    return {index: ((*spec, *spec[:2]), bytes([50]) * (spec[0]*spec[1]))
            for (size, f, index), spec in layout.SIZES.items() if size == res and f == file}


class RegistrationTests(unittest.TestCase):
    def test_lower_switch_highlight_tracks_the_fitted_rim(self):
        from ui_art.insets import building_switch_box
        for res in layout.SETS:
            frames = bank(res, 26)
            origin = registration.origins(BOOK, res)
            registration.register(frames, res, 26, COLOURS, origin)
            x, y, w, h = building_switch_box(res, 247)
            ox, oy = origin(8, 1)
            for index in (249, 251):
                dx, dy = frames[index][0][2:4]
                self.assertEqual((dx+ox, dy+oy), (x, y))
                self.assertEqual(registration.image(frames[index]).getbbox(), (0, 0, w, h))

    def test_pressed_faces_register_to_the_normal_art(self):
        for res in layout.SETS:
            origin = registration.origins(BOOK, res)
            for file in range(30):
                frames = bank(res, file)
                registration.register(frames, res, file, COLOURS, origin)
                for normal, pressed in registration.pairs(res, file):
                    self.assertEqual(frames[normal][0], frames[pressed][0])
                    self.assertEqual(registration.image(frames[normal]).getbbox(),
                                     registration.image(frames[pressed]).getbbox())
                for bg, vector, first, _, seats in registration.groups(res, file):
                    dx, dy = frames[bg][0][2:4]
                    for i, (x, y, w, h) in enumerate(seats):
                        ox, oy = origin(vector, i)
                        spec = frames[first+i][0]
                        self.assertIn(file, registration.button_banks())
                        self.assertEqual((spec[2]+ox, spec[3]+oy), (x+dx, y+dy))
                        self.assertEqual(registration.image(frames[first+i]).getbbox(),
                                         (0, 0, min(w, frames[bg][0][0]-x), min(h, frames[bg][0][1]-y)))
                        for actual, minimum in zip(spec, layout.SIZES[res, file, first+i][:2]):
                            self.assertGreaterEqual(actual, minimum)
                once = frames.copy()
                registration.register(frames, res, file, COLOURS, origin)
                self.assertTrue(once == frames, (file, res))

    def test_vertical_navigation_centres(self):
        import struct
        from ui_art import catalog, render

        # Both job layouts, both case cards, the pool and the wide board.
        p = pack_layout
        pairs = [(base+0x6E, base+0x7C) for base in (p.JOB, p.JOB+0x104)]
        pairs += [(p.LAW+0x1B0, p.LAW+0x1BE), (p.LAW+0x454, p.LAW+0x462),
                  (p.POOL+0x932, p.POOL+0x940), (p.CLIP+0x1DA, p.CLIP+0x1E8)]
        for res in layout.SETS:
            frames = {}
            for file in registration.NAVIGATION:
                records = bank(res, file)
                # Include the compact stock slip and the fixed article buttons.
                rows = registration.navigation_pairs(res, file)
                for up, down, _, _ in rows:
                    for index, direction in ((up, 'up'), (down, 'down')):
                        w, h = records[index][0][:2]
                        self.assertEqual(catalog.entry(file, layout.index_800(res, file, index), w, h, res)[1], direction)
                        mask = render.page_sprite(res, file, index, w, h).getchannel('A')
                        # The arrowhead is wider than the shaft.
                        ink = mask.crop(mask.getbbox())
                        bands = [sum(ink.crop((0, y, ink.width, y+1)).tobytes()) for y in range(ink.height)]
                        peak = bands.index(max(bands))
                        self.assertEqual(peak < ink.height/2, direction == 'up')
                        records[index] = records[index][0], mask.tobytes()
                registration.register(records, res, file, COLOURS, registration.origins(BOOK, res))
                frames[file] = records
                for up, down, top_off, bottom_off in rows:
                    centres = set()
                    for index in (up, down, top_off, bottom_off):
                        if index is None:
                            continue
                        spec = records[index][0]
                        l, _, r, _ = registration.image(records[index]).getbbox()
                        centres.add(l+r+2*spec[2])
                        self.assertEqual(l+r, spec[0])
                    self.assertEqual(len(centres), 1, (res, file, up))

            def button(addr, direction):
                offset = addr-p.BASE+len(p.MAGIC)-(p.STRIDE if res == '640' else 0)
                x, y, file, *faces = struct.unpack_from('<hh4B', BOOK, offset)
                spec = frames[file][faces[0]][0]
                for i in faces:
                    self.assertEqual(frames[file][i][0], spec)
                    self.assertEqual(catalog.entry(file, layout.index_800(res, file, i), *spec[:2], res)[1], direction)
                w, h, dx, dy = spec[:4]
                return 2*(x+dx)+w, y+dy, y+dy+h

            # A 1024 desk centres the large book. UI zoom scales the
            # finished page, including both the picture and the hit area.
            for prev, nxt in pairs:
                upper = button(prev, 'up')
                lower = button(nxt, 'down')
                self.assertEqual(upper[0], lower[0], (res, prev))
                self.assertLessEqual(upper[2], lower[1], (res, prev))

    def test_market_keeps_the_rendered_highlight(self):
        for res in layout.SETS:
            frames = bank(res, 16)
            cards = [first+1 for faces in layout.MARKET_FACES.values() for first in faces]
            for i in cards:
                spec, pixels = frames[i]
                frames[i] = spec, bytes([i]) * len(pixels)
            before = frames.copy()
            registration.register(frames, res, 16, COLOURS, registration.origins(BOOK, res))
            for i in cards:
                self.assertEqual(frames[i], before[i])

    def test_inventory_is_not_a_pressed_button(self):
        for res in layout.SETS:
            frames = bank(res, 16)
            rows = [*range(37, 55), *range(70, 76)]
            for i in rows:
                spec, pixels = frames[i]
                frames[i] = spec, bytes([i]) * len(pixels)
            before = frames.copy()
            registration.register(frames, res, 16, COLOURS, registration.origins(BOOK, res))
            for i in rows:
                self.assertEqual(frames[i], before[i])
            for i in (31, 34, 55, 67, 76, 78):
                self.assertNotEqual(frames[i+1], before[i+1])

    def test_native_order_margin_preserves_buttons_and_strip_mask(self):
        from PIL import Image
        for res in layout.SETS:
            paper = Image.new('L', layout.SIZES[res, 3, 0][:2], 7)
            for file, strips in registration.ORDER_STRIPS.items():
                frames = bank(res, file)
                for bg in strips:
                    spec, pixels = frames[bg]
                    frames[bg] = spec, bytes(1) + pixels[1:]
                before = frames.copy()
                registration.native_order_margin(frames, res, file, paper)
                for bg in strips:
                    self.assertEqual(frames[bg][0], before[bg][0])
                    strip = registration.image(frames[bg])
                    edge = layout.rail_key(res, file, bg, 0)[0]-4
                    self.assertEqual(strip.getpixel((0, 0)), 0)
                    self.assertEqual(strip.getpixel((edge-1, 20)), 7)
                    self.assertEqual(strip.crop((edge, 0, *strip.size)).getextrema(), (50, 50))

    def test_order_strips_expose_bound_paper_not_the_map(self):
        from PIL import Image
        for res in layout.SETS:
            paper = Image.new('L', layout.SIZES[res, 3, 0][:2], 7)
            for file in (2, 11):
                frames = bank(res, file)
                registration.order_margin(frames, res, file, paper, BOOK, COLOURS)
                for bg in registration.ORDER_STRIPS[file]:
                    spec, _ = frames[bg]
                    self.assertEqual(spec[2], 0)
                    strip = registration.image(frames[bg])
                    x, _, side = layout.rail_key(res, file, bg, 0)
                    x += layout.SIZES[res, file, bg][2]
                    self.assertEqual(strip.getpixel((x-5, 20)), 7)
                    self.assertEqual(strip.getpixel((x, 20)), 50)
                    self.assertLessEqual(strip.width-(x-4), side+10)

    def test_empty_tabs_hide_the_whole_illustration(self):
        for res in layout.SETS:
            frames = bank(res, 0)
            registration.register(frames, res, 0, COLOURS, registration.origins(BOOK, res))
            for i in range(8):
                self.assertEqual(frames[71+i][0], frames[63+i][0])
                blank = registration.image(frames[71+i])
                _, _, w, h = blank.getbbox()
                face = blank.crop((6, 6, w, h-6))
                self.assertNotIn(50, face.tobytes())
                self.assertEqual(len(face.getcolors()), 1)

    def test_team_selection_keeps_the_resting_portrait(self):
        for res in layout.SETS:
            frames = bank(res, 0)
            registration.register(frames, res, 0, COLOURS, registration.origins(BOOK, res))
            slots = layout.side_slots(*frames[30][0][:2], 8)
            for i, ((x, y, w, h), (ox, oy)) in enumerate(zip(slots, layout.team_tabs(res))):
                spec, _ = frames[63+i]
                self.assertEqual((spec[2]+ox, spec[3]+oy), (x, y))
                tab = registration.image(frames[63+i])
                self.assertEqual(tab.getbbox(), (0, 0, w, h))
                self.assertEqual(tab.crop((6, 6, w, h-6)).getextrema(), (50, 50))
                self.assertNotEqual(tab.getpixel((1, h//2)), 50)

    def test_job_band_uses_one_diameter_for_all_states_and_numbers(self):
        for res in layout.SETS:
            frames = bank(res, 7)
            registration.register(frames, res, 7, COLOURS, registration.origins(BOOK, res))
            indices = [*range(15), 56, 57, 58, 93, 94, 95, *range(103, 113)]
            self.assertEqual(len({frames[i][0][:2] for i in indices}), 1)
            for i in range(5):
                self.assertEqual(frames[i][0], frames[i+5][0])
                self.assertEqual(frames[i][0], frames[i+10][0])

    def test_disabled_orders_retain_their_own_illustration(self):
        for res in layout.SETS:
            frames = bank(res, 2)
            for bg, _, names in verbs.STACKS:
                rail = registration.image(frames[bg])
                for row in range(len(names)):
                    x, y, side = layout.rail_key(res, 2, bg, row)
                    rail.putpixel((x+side//2, y+side//2), 200)
                frames[bg] = frames[bg][0], rail.tobytes()
            registration.register(frames, res, 2, COLOURS, registration.origins(BOOK, res))
            for bg, first, names in verbs.STACKS:
                for row in range(len(names)):
                    index = row + (36 if bg == 29 else first+len(names))
                    cover = registration.image(frames[index])
                    x, y, side = layout.rail_key(res, 2, bg, row, index)
                    self.assertNotEqual(cover.getpixel((x+side//2, y+side//2)), cover.getpixel((x+5, y+5)))
                    self.assertEqual(cover.getpixel((x+1, y+1)), 50)  # untouched rim
