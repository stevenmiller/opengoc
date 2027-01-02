# SPDX-License-Identifier: GPL-3.0-or-later
"""Tests for tools/make_data_pack.py: determinism, the documented rule, and the engine's pack limits."""
import pathlib
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import make_data_pack as m

ROOT = pathlib.Path(__file__).resolve().parents[1]


def ints(text):
    """The engine's token rules: `#` lines are comments, then whitespace-separated ints."""
    return [int(t) for line in text.splitlines() if not line.lstrip().startswith("#") for t in line.split()]


def parse(text):
    """A weapon table: row count, then per row a length and its cells."""
    it = iter(ints(text))
    rows = [[next(it) for _ in range(next(it))] for _ in range(next(it))]
    assert next(it, None) is None, "data after the last row"
    return rows


class DataPackTests(unittest.TestCase):
    def test_start_screen_retries_either_mode_and_avoids_duplicates(self):
        first, second = m.CITY_STARTS[:2]
        starts = [first._replace(seed=42), second._replace(seed=44)]
        calls = []

        def accepts(start, mode):
            calls.append((start.seed, mode))
            return start.seed != 42 and not (start.seed == 43 and mode == "original")

        self.assertEqual(m.choose_starts(starts, accepts), {first.file: 44, second.file: 45})
        self.assertEqual(calls, [(42, "recommended"), (43, "recommended"), (43, "original"),
                                 (44, "recommended"), (44, "original"), (45, "recommended"), (45, "original")])
        with self.assertRaisesRegex(RuntimeError, "no suitable start"):
            m.choose_starts(starts, accepts, limit=2)

    def test_independent_copy_keeps_effects_only(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            manifest = root / "manifest.toml"
            manifest.write_text('id = "opengoc-placeholder"\ncategories = ["sound", "music"]\n')
            music = root / "Music"
            music.mkdir()
            for i in range(8):
                (music / f"{i}.mp3").touch()
            effect = root / "Sound/Test.wav"
            effect.parent.mkdir()
            effect.write_bytes(b"test")
            m.write_pack(root, ["DAMAGE_TABLE"])
            self.assertEqual(len(list(music.iterdir())), 8)
            m.write_pack(root)
            self.assertFalse(music.exists())
            self.assertNotIn('"music"', manifest.read_text())
            self.assertEqual(effect.read_bytes(), b"test")

    def test_music_outside_a_generated_pack_is_untouched(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            music = root / "Music"
            music.mkdir()
            track = music / "1.mp3"
            track.touch()
            m.omit_generated_music(root)
            self.assertTrue(track.exists())
            (root / "manifest.toml").write_text('id = "custom"')
            m.omit_generated_music(root)
            self.assertTrue(track.exists())

    def test_every_family_builds(self):
        # each family the pack writes must build, e.g. docs pulled in as ASCII help (ORDER_SKILLS)
        for fam, make in m.FAMILIES.items():
            with self.subTest(fam):
                make(knobs=m.parse_knobs("")) if fam in m.KNOB_FAMILIES else make()

    def test_book_fits_both_sets_and_supplies_the_paired_records(self):
        import struct
        import pack_layout as layout
        data = m.organiser_layout()
        self.assertTrue(data.startswith(layout.MAGIC))
        records = data[len(layout.MAGIC):]
        self.assertEqual(len(records), layout.LT + layout.STRIDE - layout.BASE)
        for width, shift in ((800, 0), (640, layout.STRIDE)):
            def at(member, off):
                return member + off - layout.BASE - shift

            for member, kind, fields in layout.FIELDS:
                for off in layout.offsets(fields):
                    addr = at(member, off)
                    x, y = struct.unpack_from("<hh", records, addr)
                    self.assertTrue(0 <= x < width and 0 <= y < width * 3 // 4, (width, member, off))
                    if kind == "Text":
                        w, h = struct.unpack_from("<HH", records, addr + 4)
                        self.assertTrue(0 < w <= width and 0 < h <= width * 3 // 4)
            for member in (layout.LT, layout.COMMON):
                self.assertEqual(records[at(member, 9)], 4)
            self.assertEqual(records[at(layout.LT, 0x669)], 8)
            self.assertGreater(struct.unpack_from("<H", records, at(layout.OPTIONS, 0x12E))[0], 0)
            for panel in (0x7AC7A0, 0x7AC7F0, 0x7AC840, 0x7AC890):
                x, y, w, h = struct.unpack_from("<4h", records, at(panel, 0))
                self.assertTrue(0 <= x < x+w <= width and 0 <= y < y+h <= width*3//4)

    def test_independent_organiser_button_bounds(self):
        import struct
        import pack_layout as layout
        from ui_art.layout import SIZES, SPRITES, STANCE_KEYS

        data = m.organiser_layout()[len(layout.MAGIC):]
        for width in (640, 800):
            def read(addr, fmt):
                offset = addr - layout.BASE - (layout.STRIDE if width == 640 else 0)
                return struct.unpack_from("<" + fmt, data, offset)

            def rect(x, y, file, frame):
                # The kit's own frames where they differ from the documented ones (the compact streets key).
                w, h, dx, dy = SPRITES[str(width)].get((file, frame)) or SIZES[str(width), file, frame]
                return x+dx, y+dy, x+dx+w, y+dy+h

            def group(addr, disabled=False):
                x, y, vector, file, _, first, dim, count = read(addr, "hh6B")
                xs, ys = layout.VECTORS[vector]
                return [rect(x+read(xs+2*i, "H")[0], y+read(ys+2*i, "H")[0], file, (dim if disabled else first)+i)
                        for i in range(count)]

            def button(addr):
                x, y, file, frame = read(addr, "hhBB")
                return rect(x, y, file, frame)

            def separate(boxes, border=0):
                # `border`: how far two frames may cover each other's edge
                for i, (l, t, r, b) in enumerate(boxes):
                    self.assertTrue(0 <= l < r <= width and 0 <= t < b <= width*3//4, (width, boxes[i]))
                    for a, c, d, e in boxes[:i]:
                        self.assertTrue(l+border >= d or r-border <= a or t+border >= e or b-border <= c,
                                        (width, boxes[i], (a, c, d, e)))

            # Deaths and Other Gangs need the complete four-colour strip.
            hats = layout.COMMON + 0xEE
            x, y, vector, file, bg, first, dim, count = read(hats, "hh6B")
            self.assertEqual((file, bg, first, dim, count), (2, 19, 20, 24, 4))
            self.assertEqual(vector, 2)
            left, top, span, height = read(0x7AC7F0, "4h")
            for l, t, r, b in group(hats):
                self.assertTrue(left <= l < r <= left + span // 4 and top <= t < b <= top + height)
            separate(group(hats), border=2)
            separate(group(hats, disabled=True))

            # Options: twelve date/name pairs belong on the statement.
            # The volume knobs must stay on their own track through a full drag.
            opts = layout.OPTIONS
            for paper, columns, count in ((0x136, (0x1BC, 0x2AC), 12), (0x1A8, (0x3B0,), 4)):
                l, t, r, b = button(opts+paper)
                for col in columns:
                    rows = [read(opts+col+20*i, "4h") for i in range(count)]
                    for x, y, w, h in rows:
                        self.assertTrue(l <= x < r and t <= y < y+h < b)
                    self.assertEqual(len({x for x, *_ in rows}), 1)
                    self.assertEqual(len({y for _, y, *_ in rows}), count)
                    if col == 0x1BC:
                        self.assertEqual([row[1] for row in rows],
                                         [read(opts+0x2AC+20*i, "hh")[1] for i in range(count)])
            l, t, r, b = button(opts+0x196)
            for off in (0x19C, 0x1A2):
                x, y, x1, y1 = button(opts+off)
                self.assertTrue(l <= x < x1 <= r and t <= y and y1 + read(opts+0x12E, "H")[0] <= b)

            # Both tab strips use the same seats, even when the individual
            # pictures have different widths and transparent margins.
            from ui_art.layout import TAB_X, TAB_Y
            for nav in (layout.LT, layout.COMMON):
                xs, ys = layout.VECTORS[read(nav, "hhB")[2]]
                self.assertEqual(read(xs, "4H"), TAB_X[str(width)])
                self.assertEqual(read(ys, "4H"), (TAB_Y[str(width)],)*4)

            lt = layout.LT
            for staff in (lt+0x7EA, lt+0x7FA, 0x7ACEE8+0x150, 0x7ACEE8+0x160,
                          0x7AD758+0x1DE, 0x7AD758+0x1EE):
                # The column's items sit on its painted sockets (pitch 34 at 640), so neighbouring pressed or disabled
                # frames may cover each other's 2-pixel borders; the hit boxes are split between neighbours.
                # No frame may reach the mode group.
                mode = group(lt+0x828)
                for frames in (group(staff), group(staff, disabled=True)):
                    separate(frames, border=4)
                    for box in frames:
                        separate([box] + mode)
            # Each staff pair has the same order and position, clear of the binding.
            for orders, reports in ((lt+0x7DC, lt+0x7CE), (layout.LAW+0x142, layout.LAW+0x134),
                                    (layout.ACCOUNTANT+0x1D0, layout.ACCOUNTANT+0x1C2)):
                self.assertEqual(button(orders), button(lt+0x7DC))
                self.assertEqual(button(reports), button(lt+0x7CE))
                self.assertLessEqual(button(orders)[2], button(reports)[0])
                self.assertLess(button(reports)[2], width//2)
            slip = button(lt+0x12A)
            turn = button(lt+0x4CC)
            paper_margin = 11 if width == 640 else 14
            self.assertLessEqual(abs(turn[0]-slip[0]-paper_margin), 2)
            self.assertLessEqual(abs(turn[3]-slip[3]), 2)
            # Every loose clock sits at its own tab's lower right, clear of
            # the portrait at the top. Empty tabs must not drift down the strip.
            from ui_art.layout import side_slots
            slots = side_slots(*SIZES[str(width), 0, 30][:2], 8)
            for i, (tab, empty, slot) in enumerate(zip(group(lt+0x660), group(lt+0x660, True), slots)):
                clock = rect(*read(lt+0x670+14*i, "hhBB"))
                self.assertAlmostEqual(clock[2], tab[2]+2, delta=1)
                self.assertGreaterEqual(clock[1], (tab[1]+tab[3])//2 - 2)
                self.assertLessEqual(clock[3], tab[3])
                hat_y = read(lt+0x660, "hh")[1] + slot[1] + int(slot[2]*.12)
                self.assertAlmostEqual(empty[1], hat_y, delta=1)
            separate(group(lt+0x660) + [button(lt+o) for o in
                     (0xE4, 0xF2, 0x100, 0x10E, 0x11C, 0x4CC, 0x7CE, 0x7DC, 0x81A)])
            separate(group(0x7AEBC8+0x16) + group(0x7AEBC8+0x370))
            # The column groups follow the pitch their art paints (34 at 640), so neighbouring pressed frames may
            # cover each other's 2-pixel borders.
            separate(group(0x7AB460+0x90E), border=2)
            for base, first, extras, tabs in ((0x7AB460, 0x85E, (0x91E, 0x932, 0x940), 0x90E),
                                              (0x7ABDE8, 0x87A, (0x950, 0x95E, 0x9A4), 0x940)):
                controls = [button(base+first+i*14) for i in range(5)]
                controls.extend(button(base+o) for o in extras)
                portraits = []
                for i in range(4):
                    x, y = read(base+0x12+i*0xD6, "hh")
                    portraits.append((x, y, x+width//10, y+width//10))
                panel = rect(*read(base+0x4AE, "hhBB"))
                if base == layout.POOL:
                    # The skills sprite is transparent after the last ruled line.
                    # Check its painted bounds rather than the empty tail.
                    from ui_art.fittings import skill_paper
                    _, _, _, end = skill_paper(str(width), 53).getbbox()
                    panel = (*panel[:3], panel[1]+end)
                    self.assertGreaterEqual(portraits[1][1]-portraits[0][1], width//10+4)
                    for off in (0x932, 0x940):
                        self.assertGreater(button(base+off)[0], portraits[0][2])
                separate(portraits + [panel])
                separate(portraits + controls + [button(layout.COMMON+0x15E)])
                for box in group(base+tabs):
                    separate([box] + portraits + controls + [button(layout.COMMON+0x15E)])
            for panel in (0x7AC7F0, 0x7AC890):
                separate(group(panel+8) + group(panel+24) + [button(panel+40),
                         button(layout.COMMON+0x15E), button(layout.COMMON+0x16C)])
            self.assertEqual(read(0x7AC890+0x36+4, "BB"), (4, 28))

            # Both sides of Resources: every item is centred inside its own
            # photograph, including the mirrored pool vehicle slips.
            from ui_art.layout import STOCK_PHOTOS
            for base, sheet, first, stride in (
                (layout.RES_LEFT, 12, 6, 0x1C), (layout.RES_LEFT+0xEC, 14, 6, 14),
                (layout.RES_RIGHT+6, 12, 6, 0x1C), (layout.RES_RIGHT+0x1EC, 15, 6, 14),
            ):
                x, y, file, frame = read(base, "hhBB")
                self.assertEqual((file, frame), (17, sheet))
                w, h = SIZES[str(width), file, frame][:2]
                bw, bh = SIZES["800", file, frame][:2]
                for i, (l, t, r, b) in enumerate(STOCK_PHOTOS[sheet]):
                    ax, ay, bx, by = button(base+first+i*stride)
                    self.assertAlmostEqual((ax+bx)/2, x+(l+r)*w/(2*bw), delta=1)
                    self.assertAlmostEqual((ay+by)/2, y+(t+b)*h/(2*bh), delta=1)
                    if sheet == 15:
                        left, top, right, bottom = button(layout.RES_RIGHT+0x242+14*i)
                        self.assertLessEqual(right, ax)
                        self.assertGreater(top+bottom, ay+by)
                        self.assertLessEqual(bottom, y+h)

            # Both inset map strips: full 26-pixel compact faces on the centres measured on the original's screens
            # (within 2 px), on the spread's step, and the last key above the streets building (ui_art.render
            # streets_button paints the compact one from row 12 of its frame).
            if width == 640:
                for panel in (0x7AC7F0, 0x7AC890):
                    for off, measured in ((8, (64, 92, 121)), (24, (161, 190, 220, 248, 277, 306, 336, 364, 393, 422))):
                        keys = group(panel+off)
                        self.assertEqual({(r-l, b-t) for l, t, r, b in keys}, {(26, 26)})
                        for (l, t, r, b), y in zip(keys, measured, strict=True):
                            self.assertLessEqual(abs((t+b)/2 - y), 2, (panel, off, y))
                            self.assertLessEqual(abs((l+r)/2 - 614), 1)

            # The printed market: each sheet where the original's stands and every item on the centre measured off
            # the original's screen, which is also the centre of the photograph the art prints under it.
            from ui_art.layout import MARKET, MARKET_FACES, market_photos
            for sheet, at, offs in ((0, 0x100, (0x130, 0x106, 0x122, 0x114, 0x14C, 0x13E)),
                                    (13, 0x27A, (0x280, 0x28E, 0x29C))):
                (sx, sy), centres = MARKET[sheet][str(width)]
                self.assertEqual(read(layout.RES_RIGHT+at, "hhBB"), (sx, sy, 17, sheet))
                k = SIZES[str(width), 17, sheet][0] / SIZES["800", 17, sheet][0]
                photos = market_photos(sheet, str(width))
                for off, (cx, cy), face, (l, t, r, b) in zip(offs, centres, MARKET_FACES[sheet], photos, strict=True):
                    x, y, file, *faces = read(layout.RES_RIGHT+off, "hh4B")
                    self.assertEqual((file, faces), (16, [face, face+1, face+2]))
                    ax, ay, bx, by = rect(x, y, 16, face)
                    self.assertLessEqual(abs((ax+bx)//2 - sx - cx), 1, (width, sheet, off))
                    self.assertLessEqual(abs((ay+by)//2 - sy - cy), 1, (width, sheet, off))
                    self.assertTrue(sx+l*k <= ax and bx <= sx+r*k and sy+t*k <= ay and by <= sy+b*k, (width, sheet, off))

            # The Lawyer page: the column's keys clear its groups, the card's keys and the report card's keys
            # are apart, and each election box stays on its own page.
            law, law_r = layout.LAW, layout.LAW_R
            column = [button(law+0x142), button(law+0x134), button(lt+0x81A)]
            separate(column + group(lt+0x828))
            for box in group(law+0x150) + group(law+0x160):
                separate(column + [box])
            separate([button(law+o) for o in (0xC6, 0xD4, 0xE2)] + [rect(*read(law+0x98, "hhBB"))])
            separate([button(law+o) for o in (0x1B0, 0x1BE, 0x1CC, 0x1DA, 0x1E8)])
            separate([button(law_r+o) for o in (0xC, 0x1A, 0xC8)])
            for k in range(6):
                bar = rect(*read(law+(0x276, 0x2CA, 0x310, 0x356, 0x39C, 0x3E2)[k], "hhBB"))
                half = width * 405 // 800
                self.assertTrue(bar[2] <= half or bar[0] >= half, (width, k, bar))
            self.assertEqual(read(law_r, "hhBB")[2:], (3, 0))
            self.assertEqual(read(layout.ACCOUNTANT+0x20, "hhBB")[2:], (14, 3))

            # All clipboard controls belong on the same sheet below the card.
            clip = layout.CLIP
            self.assertEqual(read(clip+4, "BB"), (26, 244))
            self.assertEqual(read(clip+12+9, "B"), (2,))
            board = button(clip)
            self.assertLessEqual(board[2], width//2+6)
            self.assertGreater(board[1], width//4)
            for box in [button(clip+o) for o in (6, 0x1CC, 0x1DA, 0x1E8)] + group(clip+12):
                self.assertTrue(board[0] <= box[0] and box[2] <= board[2] and board[1] <= box[1] < board[3])
            for i in range(11):
                x, y, w, h = read(clip+0x202+20*i, "4h")
                if i:
                    self.assertEqual(y, last_bottom)
                last_bottom = y+h
                if width == 640:
                    edit_x, _, _, edit_w = read(clip+0x1F6, "4h")
                    self.assertEqual((x, w), (edit_x, edit_w))
                    self.assertGreater(w, (board[2]-board[0])//2)
                self.assertGreaterEqual(x, max(b[2] for b in group(clip+0x2C)))
                self.assertLessEqual(x+w, button(clip+0x1DA)[0])
                self.assertLessEqual(y+h, width*3//4)

            # The Gangs page: the boss card and the stance panel use their own sheets, the five stance keys sit
            # apart inside the panel, and the informer's keys share their places.
            # Finance headings and totals occupy the same line in both
            # columns. The last row should not drift off the bottom rule.
            ledger = 0x7ADFB0
            self.assertEqual(read(ledger+0x124, "hh")[1], read(ledger+0x38C, "hh")[1])
            self.assertEqual(read(ledger+0x1D8, "hh")[1], read(ledger+0x1EC, "hh")[1])
            pitch = 14.1 if width == 640 else 17.32
            start = read(ledger+0x124, "hh")[1]
            self.assertAlmostEqual(read(ledger+0x378, "hh")[1], start + 25*pitch, delta=1)

            gangs = layout.GANGS
            # The informer price and cash counters must draw digits, not
            # the default card pictures, and start below the last portrait.
            self.assertEqual(read(lt+0x71A, "hhBB")[2:], (1, 5))
            self.assertEqual(read(lt+0x736, "hhBB")[2:], (12, 1))
            last_y = read(0x7AB460+3*0xD6+0x12, "hh")[1]
            self.assertGreaterEqual(read(gangs+0x488, "hh")[1], last_y+width//10)
            self.assertEqual(read(gangs+0x26, "hhBB")[2:], (1, 29))
            self.assertEqual(read(gangs+0xCC, "hhBB")[2:], (25, 0))
            panel = rect(*read(gangs+0xCC, "hhBB"))
            keys = [button(gangs+0xD2+0xE*k) for k in range(5)]
            # The city picture ends above the boxes, which reach three pixels (two at 640) past their keys.
            self.assertLessEqual(rect(*read(gangs+0xC6, "hhBB"))[3], keys[0][1] - (2 if width == 640 else 3))
            separate(keys)
            for k, key in enumerate(keys):
                self.assertTrue(panel[0] <= key[0] and key[2] <= panel[2] and panel[1] <= key[1] and key[3] <= panel[3])
                self.assertEqual(read(gangs+0x118+0xE*k, "hh"), read(gangs+0xD2+0xE*k, "hh"))
                # On the very pixel its painted box is drawn round (pieces.card), whatever its own trim.
                lefts, y = STANCE_KEYS[str(width)]
                for face in (key, button(gangs+0x236+0xE*k)):
                    self.assertEqual((face[0]-panel[0], face[1]-panel[1]), (lefts[k], y), (width, k))

            for sheet, close in ((layout.LAW_R, 0xC8), (layout.POOL, 0x91E), (layout.RECRUIT, 0x92C)):
                leaf = button(sheet)
                corner = button(sheet+close)
                self.assertEqual(leaf[1:3], corner[1:3])
                self.assertEqual(leaf[1], 48*width//800)

    def test_independent_order_columns_hang_from_the_city_plan(self):
        # The order kinds sit at the City Plan's left edge, the recruit types open below
        # them, and every item's pressed and disabled frames are centred on the picture the column art paints.
        import struct
        import pack_layout as layout
        from ui_art.layout import SIZES

        data = m.organiser_layout()[len(layout.MAGIC):]
        for width in (640, 800):
            def read(addr, fmt):
                offset = addr - layout.BASE - (layout.STRIDE if width == 640 else 0)
                return struct.unpack_from("<" + fmt, data, offset)

            plan_x = read(0x7AC7F0, "h")[0]
            for i in range(4):
                x, _, vector, file, bg, *_ = read(layout.COMMON+0x11E+16*i, "hh6B")
                self.assertEqual((x, vector, file), (plan_x, 2, 2), (width, i))
            def end(addr):
                x, y, vector, file, bg, *_ = read(addr, "hh6B")
                w, h, dx, dy = SIZES[str(width), file, bg]
                return x+dx+w, y+dy+h

            recruit = layout.COMMON+0x2BA
            self.assertEqual(end(recruit), end(layout.COMMON+0x12E))
            self.assertGreater(read(recruit, "hh")[1], width//3)
            self.assertEqual(read(recruit+5, "3B"), (2, 114, 115))
            from ui_art.layout import rail_key
            from ui_art.verbs import STACKS, CRIMES

            res = str(width)
            for bank, bg, first, count in ([(2, bg, first, len(names)) for bg, first, names in STACKS]
                                             + [(2, 107, 108, 3), (2, 114, 115, 3), (11, 0, 1, len(CRIMES))]):
                xs, ys = layout.VECTORS[read(recruit+4, "B")[0] if bg == 114 else 2]
                bx, by = SIZES[res, bank, bg][2:]
                dim = 36 if bg == 29 else first + count
                for i in range(count):
                    x, y, _ = rail_key(res, bank, bg, i)
                    vx, vy = read(xs + 2*i, "H")[0], read(ys + 2*i, "H")[0]
                    for cover in (first+i, dim+i):
                        dx, dy = SIZES[res, bank, cover][2:]
                        cx, cy, _ = rail_key(res, bank, bg, i, cover)
                        self.assertEqual((vx+dx+cx, vy+dy+cy), (bx+x, by+y), (res, bank, cover))

    def test_independent_job_card_is_on_the_left_page(self):
        # The job card of order placement (crates/game/src/organiser/jobcard.rs) must be visible to confirm an
        # order: on the Lieutenants page it lies under the lieutenant's card and above the skills panel, and every
        # key of each mode lies on the card, apart from the others.
        import struct
        import pack_layout as layout
        from ui_art.layout import SIZES, SPRITES

        data = m.organiser_layout()[len(layout.MAGIC):]
        for width in (640, 800):
            def read(addr, fmt):
                offset = addr - layout.BASE - (layout.STRIDE if width == 640 else 0)
                return struct.unpack_from("<" + fmt, data, offset)

            def rect(x, y, file, frame):
                if file == 7 and frame in (47, 48):
                    from ui_art.layout import job_arrow_size
                    w, h = job_arrow_size(str(width))
                    return x, y, x+w, y+h
                # The kit's own frames where they differ from the documented ones (the compact streets key).
                w, h, dx, dy = SPRITES[str(width)].get((file, frame)) or SIZES[str(width), file, frame]
                return x+dx, y+dy, x+dx+w, y+dy+h

            def inside(box, outer):
                return outer[0] <= box[0] and box[2] <= outer[2] and outer[1] <= box[1] and box[3] <= outer[3]

            def apart(boxes):
                for i, a in enumerate(boxes):
                    for b in boxes[:i]:
                        self.assertTrue(a[2] <= b[0] or b[2] <= a[0] or a[3] <= b[1] or b[3] <= a[1], (width, a, b))

            left_page = read(0x7AC7A0, "4h")
            page = (left_page[0], left_page[1], left_page[0] + left_page[2] // 2, left_page[1] + left_page[3])
            lt_card = rect(*read(layout.LT+0x16, "hhBB"))
            skills = rect(*read(layout.LT+0x12A, "hhBB"))
            for base, bg in ((layout.JOB, layout.JOB), (layout.JOB+0x104, layout.JOB+0x10A)):
                self.assertEqual(read(bg, "hhBB")[2:], (8, 3))
                card = rect(*read(bg, "hhBB"))
                self.assertTrue(card[2] <= page[2] and card[0] >= 0, (width, card))
                if base == layout.JOB:
                    self.assertTrue(lt_card[3] <= card[1] and card[3] <= skills[1], (width, lt_card, card, skills))
                keys = {}
                for off in (0xC, 0x1A, 0x28, 0x36, 0x44, 0x52, 0x60, 0x6E, 0x7C, 0x8A, 0x98):
                    x, y, file, normal = read(base+off, "hhBB")
                    keys[off] = rect(x, y, file, normal)
                    self.assertEqual(file, 7)
                    self.assertTrue(inside(keys[off], card), (width, hex(off), keys[off], card))
                self.assertLess(keys[0xC][3], keys[0x1A][1])
                self.assertLess(keys[0x1A][2], keys[0x60][0])
                self.assertLess(keys[0x60][2], keys[0x36][0])
                # Placing: Cancel, Priority, Private (or Repeat), Wait, Manpower, Confirm. Viewing: Edit, Priority,
                # Private (or Repeat), Wait, Manpower, Previous, Next.
                for mode in ((0xC, 0x1A, 0x28, 0x36, 0x60, 0x52), (0xC, 0x1A, 0x44, 0x36, 0x60, 0x52),
                             (0x98, 0x1A, 0x28, 0x36, 0x60, 0x6E, 0x7C), (0x98, 0x1A, 0x44, 0x36, 0x60, 0x6E, 0x7C)):
                    apart([keys[o] for o in mode])
                rows = []
                for line in range(4):
                    x, y, w, h = read(base+0xA6+line*20, "4h")
                    rows.append((x, y, x+w, y+h))
                    self.assertTrue(inside(rows[-1], card), (width, line, rows[-1], card))
                apart(rows)
                for row in rows:
                    for box in keys.values():
                        apart([row, box])

    def test_shared_staff_card_slots(self):
        import pack_layout as layout
        data = m.organiser_layout()[len(layout.MAGIC):]
        for shift in (0, layout.STRIDE):
            def record(address, length):
                start = address - layout.BASE - shift
                return data[start:start + length]
            for acc, law, size in [(0x16, 0x16, 10), (0x26, 0x20, 12), (0x38, 0x32, 12),
                                   (0x5A, 0x54, 8), (0x9E, 0x98, 6), (0x104, 0xF0, 60),
                                   *((off, off - 6, 8) for off in (0x62, 0x76, 0x8A, 0xA4, 0xB8, 0xCC, 0xDA, 0xE8))]:
                self.assertEqual(record(layout.ACCOUNTANT + acc, size), record(layout.LAW + law, size))

    def test_text_stays_on_the_ruled_paper(self):
        import struct
        import pack_layout as layout
        data = m.organiser_layout()[len(layout.MAGIC):]
        for width, shift, pitch in ((640, layout.STRIDE, 26), (800, 0, 34)):
            def y(address):
                return struct.unpack_from("<h", data, address - layout.BASE - shift + 2)[0]
            weeks = [y(layout.ACCOUNTANT + 0x2E8 + i*24) for i in range(8)]
            self.assertEqual(weeks, [y(layout.ACCOUNTANT + 0x3A8 + i*20) for i in range(8)])
            self.assertEqual(weeks[1:7], [weeks[1] + i*pitch for i in range(6)])
            top = y(layout.LAW + 0x1AA)
            height = layout.sizes()[width, 10, 0][1]
            for i in range(5):
                row = y(layout.LAW + 0x1F6 + i*20)
                self.assertEqual(row + (15 if width == 640 else 21), top + round(height*(.145 + .07*i)))
                if i < 4:
                    self.assertEqual(row, y(layout.LAW + 0x524 + i*20))

    def test_money_and_market_buttons_share_the_band_centres(self):
        import struct
        import pack_layout as layout
        data = m.organiser_layout()[len(layout.MAGIC):]
        frames = layout.sizes()
        for width, shift in ((640, layout.STRIDE), (800, 0)):
            def y(addr):
                return struct.unpack_from("<h", data, addr - layout.BASE - shift + 2)[0]
            for panel in (layout.RES_RIGHT+0x15A, layout.GANGS+0x442, layout.LAW_R+6,
                          layout.ACCOUNTANT_RIGHT+0x32, layout.POOL+0x8C8):
                mid = y(panel) + round(frames[width, 0, 97][1]*87/165)
                self.assertAlmostEqual(y(panel+0x22) + y(panel+0x26)/2, mid, delta=.5)
            mid = y(layout.RES_RIGHT+0x1A0) + frames[width, 1, 27][1]/2
            for off, frame in ((0x1A6, 101), (0x1B4, 104)):
                self.assertAlmostEqual(y(layout.RES_RIGHT+off) + frames[width, 0, frame][1]/2, mid, delta=.5)

    def test_recruit_ratings_and_actions(self):
        import pack_layout as layout
        import struct
        data = m.organiser_layout()[len(layout.MAGIC):]
        for width, shift in ((640, layout.STRIDE), (800, 0)):
            def read(off, fmt):
                return struct.unpack_from("<"+fmt, data, layout.RECRUIT-layout.BASE-shift+off)
            sizes = layout.sizes()
            centres = []
            for off in [0x87A + 14*i for i in range(5)] + [0x9A4]:
                x, _, bank, frame = read(off, "hhBB")
                centres.append(x + sizes[width, bank, frame][0]/2)
            self.assertLessEqual(max(centres)-min(centres), .5)
            for row in range(11):
                x, y, w, h = read(0x4B4 + row*24, "4h")
                stars = [read(0x5BC + row*60 + k*6, "hh") for k in range(10)]
                self.assertEqual(stars[:5], stars[5:])
                self.assertGreaterEqual(h, 12)
                self.assertGreaterEqual(stars[0][1], y+h)
                sw, sh = sizes[width, 1, 3]
                self.assertAlmostEqual((stars[0][0] + stars[4][0] + sw)/2, x + w/2, delta=1)
                if row < 8:
                    self.assertLessEqual(stars[0][1]+sh, read(0x4B4 + (row+3)*24, "hh")[1])

    def test_finance_uses_the_same_page_corner_as_recruit(self):
        import pack_layout as layout
        data = m.organiser_layout()[len(layout.MAGIC):]
        for shift in (0, layout.STRIDE):
            def corner(address):
                start = address - layout.BASE - shift
                return data[start:start + 8]
            self.assertEqual(corner(layout.ACCOUNTANT_RIGHT + 0xF4), corner(layout.RECRUIT + 0x92C))

    def test_independent_wage_editors_match_the_lawyers(self):
        # The Lieutenants page's two wage editors (the lieutenant's and a squad hood's) are whole: each part lies
        # where the Lawyer's editor has it (the note roll, Increase, Decrease, the offer, the cash panel and cash).
        import struct
        import pack_layout as layout

        data = m.organiser_layout()[len(layout.MAGIC):]
        for width in (640, 800):
            def read(addr, fmt):
                offset = addr - layout.BASE - (layout.STRIDE if width == 640 else 0)
                return struct.unpack_from("<" + fmt, data, offset)

            frames = layout.sizes()
            for panel in (layout.COMMON+0x10, layout.LAW_R+6, layout.POOL+0x8C8,
                          layout.ACCOUNTANT_RIGHT+0x32, layout.RES_RIGHT+0x15A):
                x, y, file, frame = read(panel, "hhBB")
                self.assertEqual((file, frame), (0, 97))
                w, h = frames[width, file, frame]
                overhang = 2 if width == 640 else 3
                for off, centre in ((6, 16-overhang*162/w), (0x14, 146+overhang*162/w)):
                    bx, by, file, frame = read(panel+off, "hhBB")
                    bw, bh = frames[width, file, frame]
                    self.assertAlmostEqual(bx+bw/2, x+w*centre/162, delta=1)
                    self.assertAlmostEqual(by+bh/2, y+h*87/165, delta=1)
            self.assertEqual(read(layout.RES_RIGHT+0x192, "hhBB")[2:], (12, 1))
            self.assertEqual(struct.unpack_from("2B", data, 0x2A+4), (1, 5))
            law = [read(layout.LAW_R+o, f) for o, f in ((6, "hhBB"), (0xC, "hh4B"), (0x1A, "hh4B"), (0x28, "hh"),
                                                         (0x8A, "hhBB"), (0x90, "hh"), (0x98, "hhBB"))]
            for panel, cash, size in ((layout.COMMON+0x10, layout.COMMON+0x48, layout.LT+0x716),
                                      (layout.COMMON+0x86, layout.COMMON+0xB0, layout.LT+0x78C)):
                ours = [read(panel, "hhBB"), read(panel+6, "hh4B"), read(panel+0x14, "hh4B"), read(panel+0x22, "hh"),
                        read(cash, "hhBB"), read(cash+6, "hh"), read(cash+14, "hhBB")]
                self.assertEqual(ours, law, (width, hex(panel)))
                self.assertEqual(read(size, "hh"), read(layout.LAW_R+0x2C, "hh"))
                self.assertEqual(read(cash+10, "hh"), read(layout.LAW_R+0x94, "hh"))
            self.assertEqual(read(layout.COMMON+0x3A, "hhBB"), read(layout.LAW_R+0x30, "hhBB"))

    def test_independent_pool_lists_skills_in_one_column(self):
        # Report 13-23-36: the pool's skills panel spread its eleven rows over three columns, but the organiser
        # prints each row on the panel's next ruled line (skill_line), so they ran diagonally. One column now: the
        # labels share their x, each row's stars share theirs, and the five keys stand right of the stars.
        import struct
        import pack_layout as layout
        from ui_art.layout import SIZES

        data = m.organiser_layout()[len(layout.MAGIC):]
        pool = layout.POOL
        for width in (640, 800):
            def read(addr, fmt):
                offset = addr - layout.BASE - (layout.STRIDE if width == 640 else 0)
                return struct.unpack_from("<" + fmt, data, offset)

            panel = read(pool+0x4AE, "hhBB")
            self.assertEqual(panel[2:], (1, 53))
            labels = [read(pool+0x4B4+24*i, "4h") for i in range(11)]
            self.assertEqual(len({x for x, _, _, _ in labels}), 1)
            stars = [[read(pool+0x5BC+60*i+6*k, "hhBB") for k in range(5)] for i in range(11)]
            self.assertEqual(len({tuple(r[0] for r in row) for row in stars}), 1)
            star_w = SIZES[str(width), 1, 3][0]
            label_end = labels[0][0] + labels[0][2]
            self.assertLessEqual(label_end, stars[0][0][0])
            keys = [read(pool+0x85E+14*k, "hh4B") for k in range(5)]
            self.assertTrue(all(k[0] >= stars[0][4][0] + star_w for k in keys), (width, keys))
            px, py, pw, ph = read(0x7AC7F0, "4h")
            for k in keys:
                kw, kh = SIZES[str(width), 0, k[3]][:2]
                # The paper lip extends past the inset map client.
                leaf_x = read(pool, "h")[0]
                edge = leaf_x + SIZES[str(width), 3, 0][0]
                self.assertTrue(k[0] + kw <= edge and panel[1] <= k[1] and k[1] + kh <= py + ph, (width, k))
            # The cards' portraits stay above the sheet.
            for row in range(4):
                self.assertLessEqual(read(pool+row*0xD6+0x12, "hh")[1] + width // 10, panel[1])

    def test_independent_book_hover_ids(self):
        import struct
        import pack_layout as layout
        from pack_layout_ids import FIXED, IDS
        import pack_tooltips

        tips = pack_tooltips.catalogue()
        data = m.organiser_layout()[len(layout.MAGIC):]

        def read(addr, fmt, width=800):
            return struct.unpack_from("<" + fmt, data, addr - layout.BASE - (layout.STRIDE if width == 640 else 0))

        # the page tabs' strip (a group: help +0xC, tooltip +0xE) names its first tab in both sets
        for width in (800, 640):
            self.assertEqual(read(layout.COMMON + 0xC, "HH", width), IDS[layout.COMMON])
        # every id written lands in its own record's fields, and every record that has ids got them
        written = {}
        for addr, kind, at in layout.WRITTEN:
            written.setdefault(addr, kind)
            if addr in IDS:
                tip = struct.unpack_from("<H", data, at + layout.ID_FIELDS[kind][-1])[0]
                self.assertEqual(tip, IDS[addr][1], hex(addr))
                self.assertIn(tip, tips, hex(addr))
        self.assertTrue(set(IDS) <= set(written))
        self.assertTrue(all(0 < t <= 600 and 0 <= h <= 600 for h, t in IDS.values()))
        # the fixed-place records: what the page draws and where, with the tooltip, in both sets
        places = set()
        for addr, kind, x, y, pics, ids in FIXED:
            self.assertNotIn(addr, written)
            fmt = "hh4B3H" if kind == "btn" else "hh6B3H"
            self.assertEqual(read(addr, fmt), (x, y, *pics, *ids))
            self.assertEqual(read(addr, fmt, 640)[2:], (*pics, *ids))
            key = (kind, pics[0] if kind == "btn" else pics[1], pics[1] if kind == "btn" else pics[2], x, y)
            self.assertNotIn(key, places)
            places.add(key)
            self.assertNotEqual(ids[2], 0)
            self.assertIn(ids[2], tips, hex(addr))

    def test_independent_cards_hold_their_records(self):
        # Feedback 2026-12-23: records of the lieutenant card, the
        # Resources rows and the Recruit cards fell outside their art.
        import struct
        import pack_layout as layout
        from ui_art.layout import SIZES

        data = m.organiser_layout()[len(layout.MAGIC):]
        for width in (640, 800):
            def read(addr, fmt):
                offset = addr - layout.BASE - (layout.STRIDE if width == 640 else 0)
                return struct.unpack_from("<" + fmt, data, offset)

            def box(addr):
                x, y, file, frame = read(addr, "hhBB")
                w, h, _, _ = SIZES[str(width), file, frame]
                return x, y, x + w, y + h

            def inside(inner, outer, why):
                self.assertTrue(outer[0] <= inner[0] and inner[2] <= outer[2]
                                and outer[1] <= inner[1] and inner[3] <= outer[3], (width, why, inner, outer))

            def apart(a, b, why):
                self.assertTrue(a[2] <= b[0] or b[2] <= a[0] or a[3] <= b[1] or b[3] <= a[1], (width, why, a, b))

            lt = layout.LT
            card = box(lt + 0x16)
            for off in (0x26, 0x90, 0xE4, 0xF2, 0x100, 0x10E, 0x11C):
                inside(box(lt + off), card, hex(off))
            # One middle line for the column at the binding: rail, square keys, clipboard, resource keys (owner 2026-12-28).
            from ui_art import layout as art
            res = str(width)
            line = read(lt + 0x7EA, "h")[0] + art.COLUMN[res]
            for bank, bg in ((0, 82), (0, 83), (9, 0), (13, 0)):
                left, _, side = art.rail_key(res, bank, bg, 0)
                self.assertEqual(left + SIZES[res, bank, bg][2] + side/2, art.COLUMN[res], (res, bank, bg))
            left, _, side = art.round_key(res, 99, 0)
            self.assertEqual(read(lt + 0x81A, "h")[0] + left + side/2, line, res)
            left, _, side = art.mode_key(res, 0)
            self.assertEqual(read(lt + 0x828, "h")[0] + left + side/2, line, res)
            # The time dial sits in the middle of the cup painted on the card (owner play-test 2026-12-28).
            from ui_art.layout import CUP
            dial = box(lt + 0x26)
            for axis, span in ((0, 260), (1, 158)):
                seat = card[axis] + CUP[axis]*(card[axis+2]-card[axis])/span
                self.assertAlmostEqual((dial[axis]+dial[axis+2])/2, seat, delta=.76, msg=width)
            keys = [box(lt + off) for off in (0xE4, 0xF2, 0x100, 0x10E, 0x11C, 0x90)]
            for i, a in enumerate(keys):
                for b in keys[:i]:
                    apart(a, b, "action band")
            for off in (0x34, 0x48, 0x5C, 0x96, 0xAA):
                x, y, w, h = read(lt + off, "4h")
                inside((x, y, x + w, y + h), card, hex(off))
            # The team name: capacity in w, width in h, above the portrait.
            x, y, cap, w = read(lt + 0x84, "4h")
            portrait_y = read(lt + 0x1C, "hh")[1]
            self.assertEqual(cap, 19)
            self.assertTrue(card[0] <= x and x + w <= card[2] and card[1] <= y < portrait_y, (width, x, y, w))
            for k in range(3):
                x, y = read(lt + 0xCC + 4*k, "hh")
                w, h = read(lt + 0xD8 + 4*k, "hh")
                inside((x, y, x + w, y + h), card, "counter")

            # Resources: the holder's sheets start under the card; each
            # row's picture and arrow stay on their sheet and apart.
            for sheet, pics, keys_ in ((0, (6, 0x22, 0x3E, 0x5A, 0x76, 0x92), (0x14, 0x30, 0x4C, 0x68, 0x84, 0xA0)),
                                       (0xEC, (0xF2, 0x100, 0x10E), (0x11C, 0x12A, 0x138))):
                paper = box(layout.RES_LEFT + sheet)
                self.assertGreaterEqual(paper[1], card[3] - 2, width)
                for p, k in zip(pics, keys_):
                    inside(box(layout.RES_LEFT + p), paper, "picture")
                    inside(box(layout.RES_LEFT + k), paper, "arrow")
                    apart(box(layout.RES_LEFT + p), box(layout.RES_LEFT + k), "row")

            # The red frame of the chosen hood reaches five pixels past his portrait on every side.
            side = 64 if width == 640 else 80
            for page in (layout.RECRUIT, layout.POOL):
                for row in range(4):
                    x, y = read(page + row*0xD6 + 0x12, "hh")
                    self.assertEqual(box(page + row*0xD6 + 0xC), (x-5, y-5, x+side+5, y+side+5), (width, row))

            # Recruit: names end before the pay box on each card.
            for row in range(4):
                base = layout.RECRUIT + row * 0xD6
                pay = box(base + 0xAE)
                inside(pay, box(base + 6), "pay box")
                for off in (0x16, 0x2A, 0x3E):
                    x, y, w, h = read(base + off, "4h")
                    self.assertLessEqual(x + w, pay[0], (width, row, hex(off)))

    def test_encounters_select_only_defined_crew_skills(self):
        jobs = m.encounter_classes()
        self.assertEqual(len(jobs), 64)
        self.assertEqual(set(jobs), {0, 1, 2})
        self.assertEqual(jobs[32:], bytes(32))
        self.assertEqual(jobs[6], jobs[1])
        self.assertEqual(jobs[18], jobs[19])
        self.assertEqual(jobs[31], jobs[14])
        self.assertEqual(len({jobs[1], jobs[18], jobs[14]}), 3)

    def test_job_card_and_person_orders(self):
        # reports::class_name (classes 1 and 4) and person_popup (orders 16 and 37).
        from pack_words import catalogue
        words = catalogue()
        self.assertEqual([words[i] for i in (0x7A3E94, 0x7A3EA4, 0x7BAC24, 0x7BACDC)],
                         ["Buy property", "Collect dues", "Heading back to HQ", "Hiding income"])

    def test_news_street_phrases(self):
        from pack_words import catalogue
        words = catalogue()
        # The paper supplies "at" for a location beginning with "the ".
        self.assertEqual(words[0x7B3028] % ("A", "B"), "the corner of A and B")
        self.assertEqual(words[0x7B2A08] % ("A", "B"), "on A at B")
        self.assertEqual(words[0x7B2A14] % ("A", "B", "C"), "on A between B and C")

    def test_organisation_matches_the_skill_hint(self):
        import pack_tooltips
        from pack_words import catalogue
        words = catalogue()
        hint = pack_tooltips.catalogue()[207]
        for key in (0x7AA8E0 + 24, 0x7AB460 + 0x4B4 + 24, 0x7ABDE8 + 0x4B4 + 24, 0x79BFFC):
            self.assertEqual(words[key], hint)

    def test_fourth_graph_counts_hoods(self):
        import pack_tooltips
        from pack_words import catalogue
        # Graph_draw uses the same entry for both the heading and the axis.
        self.assertEqual(catalogue()[0x79AF90], "Hoods")
        self.assertEqual(pack_tooltips.catalogue()[446], "Hoods")

    def test_accountant_labels_follow_the_displayed_values(self):
        from pack_words import catalogue
        words = catalogue()
        # The outstanding balance can fall as money is laundered, independently of the eight weekly amounts.
        self.assertEqual(words[0x7AD758 + 0x2A8], "Hidden tax")
        self.assertEqual([words[0x7AD758 + off] for off in (0x4F0, 0x508, 0x520)],
                         ["Takings", "Paid in", "Skimmed"])
        self.assertEqual([words[0x7ADFB0 + off] for off in (0x3A4, 0x3D0, 0x3FC, 0x428)],
                         ["Payroll", "Bribes", "Property", "Other"])

    def test_court_case_caption_order(self):
        from pack_words import catalogue
        words = catalogue()
        self.assertEqual([words[i] for i in (0x7BD088, 0x7BD0A0, 0x7BD0B4)],
                         ["Questioning", "Hearing underway", "Adjourned"])
        self.assertEqual([words[i] for i in (0x7BD0C8, 0x7BD0DC, 0x7BD0F0, 0x7BD100)],
                         ["No verdict", "Acquitted", "Convicted", "Charges dropped"])

    def test_recruit_cards_name_the_task_and_role(self):
        import json
        words = json.loads(m.exe_text())
        labels = [words[str(i)] for i in (0x7A42C8, 0x7A42E0, 0x7A423C)]
        self.assertEqual(labels, ["Hire an accountant", "Hire a lawyer", "Hire a crew member"])

        import pack_tooltips
        tips = pack_tooltips.catalogue()
        self.assertEqual(tips[415], "Move hoods to pool")
        self.assertEqual(words[str(0x7A55F8)], "Replace your lawyer?")
        for text in [*words.values(), *tips.values()]:
            self.assertNotIn("counsel", text.lower())

    def test_crime_headlines_for_every_role(self):
        import json
        import re
        # Mirror ExeTexts::read: missing pack keys use the project-written news
        # fallback. Discover roles in the reader so new ones need a wording review.
        words = json.loads(m.exe_text())
        source = (ROOT / "crates/formats/src/tables/exe_news.rs").read_text(encoding="utf8")
        entries = re.findall(r'^\s*(\w+)\s*=\s*(0x[\dA-Fa-f_]+),\s*"([^"]*)";', source, re.M)
        news = {name: words.get(str(int(key, 16)), fallback) for name, key, fallback in entries}
        roles = {name: text for name, text in news.items() if name.startswith("Role")}
        from pack_tooltips import ACCOUNTANT
        self.assertCountEqual(roles.values(), [
            "Officer of the law", "Federal agent", "Magistrate", "Defence lawyer",
            "Businessman", "Businesswoman", "Clergyman", "Journalist", ACCOUNTANT,
            "Lawyer", "Squad leader", "Crime boss", "City leader", "Head of police",
            "Head of federal agents", "Paper editor", "Tipster", "One", "One",
        ])
        place = "at " + words[str(0x7B3028)] % ("A Rd", "B St")
        for role, subject in roles.items():
            if role in ("RoleMan", "RoleWoman"):
                self.assertEqual(subject, "One")
            for report, verb, building in [
                ("ReportKilled", "killed", ""),
                ("ReportKilledAt", "killed", "in a shop"),
                ("ReportExplosionDeath", "died in a blast", "in a shop"),
                ("ReportFireDeath", "died in a blaze", "in a shop"),
            ]:
                with self.subTest(role=role, report=report):
                    args = (subject, building, place) if building else (subject, place)
                    line = news[report] % args
                    self.assertTrue(line.startswith(f"{subject} {verb} "), line)
                    self.assertTrue(line.endswith(place), line)
                    self.assertNotRegex(line, r"[%?]|  ")

    def test_player_vocabulary(self):
        import json
        import re
        import pack_tooltips
        from ui_art.lessons import SLIDES

        preferred = {
            "bookkeeper": pack_tooltips.ACCOUNTANT, "tax advis[eo]r": pack_tooltips.ACCOUNTANT,
            "color(?:ed|ing)?": "colour", "organiz(?:ation|er|e|ed|ing)": "organise / organisation",
            "neighbor(?:hood|ing)?": "neighbour", "center": "centre",
            "defense": "defence", "offense": "offence", "favor": "favour",
        }
        words = json.loads(m.exe_text())
        self.assertEqual(words[str(0x7B4620)], "Gang Colour")
        sources = {
            "generated words": "\n".join(words.values()),
            "tooltips": "\n".join(pack_tooltips.catalogue().values()),
            "overview slides": "\n".join(line for title, body in SLIDES for line in [title, *body]),
            "tutorial menu": m.tutorial_text(),
            "weekly reports": m.last_week_report_text(),
            "report messages": m.report_messages_text(),
        }
        for path in (ROOT / "docs/player").glob("*.md"):
            sources[path.name] = path.read_text(encoding="utf8")
        game = ROOT / "crates/game/src"
        # Check handwritten labels, without checking comments or Rust identifiers.
        for path in game.rglob("*.rs"):
            code = path.read_text(encoding="utf8")
            sources[path.relative_to(game)] = "\n".join(
                label for line in code.splitlines()
                for label in re.findall(r'"((?:[^"\\]|\\.)*)"', line.partition("//")[0]))
        for variant, preferred_term in preferred.items():
            pattern = re.compile(rf"\b{variant}s?\b", re.I)
            for source, text in sources.items():
                if match := pattern.search(text):
                    self.fail(f"{source}: found {match[0]!r}, use the {preferred_term!r} form")

    def test_independent_words(self):
        import json
        words = {int(k): v for k, v in json.loads(m.exe_text()).items()}
        self.assertTrue(all(words[i] for i in range(57)))
        self.assertTrue(all(v and v.isascii() and len(v) < 200 for v in words.values()))
        self.assertEqual(words[0x7BD9FC], "Empty")
        self.assertNotIn(0x79D538, words)
        self.assertEqual(words[0x7BDE94].count("%"), 5)
        settings = "\n".join(words[i] for i in (0x7B5CDA, 0x7B5D08, 0x7B5D38))
        self.assertEqual([i for i, line in enumerate(settings.splitlines()) if line], [0, 1, 2])
        description = "\n".join(words[i] for i in (0x7B879C, 0x7B88B9, 0x7B88EC))
        self.assertEqual([i for i, line in enumerate(description.splitlines()) if line], [0, 1, 3])
        for i in range(11):
            self.assertIn(0x7AA8E0 + 24 * i, words)

    def test_independent_tooltips(self):
        import pack_tooltips
        tips = pack_tooltips.catalogue()
        self.assertIn("Hire", tips[70])
        self.assertIn("week", tips[109])
        idx, dat = m.tooltip_index(), m.tooltip_data()
        count = int.from_bytes(idx[:2], "little")
        self.assertEqual(count, max(tips))
        self.assertEqual(len(idx), 2 + 4 * (count + 1))
        # the reader's format (formats::help): (offset, length) per id 0..=count, the texts back to back
        for i in range(count + 1):
            off = int.from_bytes(idx[2 + 4 * i:4 + 4 * i], "little")
            n = int.from_bytes(idx[4 + 4 * i:6 + 4 * i], "little")
            self.assertEqual(dat[off:off + n].decode("ascii"), tips.get(i, ""), i)
        # every strip, page tab, order and option button has one; texts are short labels
        for i in (*range(1, 20), *range(100, 110), *range(182, 194), *range(453, 458), *range(485, 500)):
            self.assertIn(i, tips)
        self.assertTrue(all(t and t.isascii() and len(t) <= 40 and "~" not in t for t in tips.values()))

    def test_hit_rule_and_limits(self):
        rows = m.hit_table()
        m.validate_hit_table(rows)
        self.assertEqual(len(rows), 9)
        for i in m.RANGED_ROWS:
            self.assertEqual(len(rows[i]), 10)
            self.assertEqual(rows[i][0], m.BASES[i])
            self.assertEqual(rows[i], sorted(rows[i], reverse=True))
            self.assertTrue(all(v > 0 for v in rows[i]))
        for i in (4, 5, 6, 7):
            self.assertEqual(rows[i], [m.BASES[i], m.BASES[i] // 2, 0])

    def test_damage_rule_and_cross_check(self):
        rows = m.damage_table()
        m.validate_damage_table(rows)
        self.assertEqual([len(r) for r in rows], [80] * 4 + [24] * 4)
        # the documented rule at a few cells: closest range of a ranged row, and the caps
        self.assertEqual(rows[0][:8], [4, 4, 4, 4, 3, 3, 2, 2])
        self.assertEqual(rows[0][72:80], [4 if k < 0 else 3 if k < 2 else 2 if k < 4 else 1 for k in range(8)])
        self.assertEqual(max(rows[4]), 2)
        self.assertEqual(max(rows[5]), 3)
        self.assertTrue(all(min(r) >= 1 for r in rows))
        m.cross_check_hit_damage(m.hit_table(), rows)
        short = [r[:] for r in rows]
        short[0] = short[0][:72]
        with self.assertRaisesRegex(ValueError, "row 0 can hit at range 9 .* needs 80"):
            m.cross_check_hit_damage(m.hit_table(), short)

    def test_suspicion_and_income_rules(self):
        s = m.suspicion_table()
        m.validate_suspicion(s)
        self.assertEqual((len(s), len(s[0]), s[0][:4], s[1][:4]), (150, 15, [0, 2, 1, 0], [1, 0, 2, 1]))
        inc = m.income_table()
        m.validate_income(inc)
        self.assertEqual((len(inc), len(inc[0])), (16, m.INCOME_COLUMNS))
        # no cell is 15 to 17 (the HQ class: the engine's table has none, so an HQ is always a house); the cells rise with
        # the land band and with the profit level (levels 0 and 1 share their multiplier)
        self.assertFalse(any(15 <= v <= 17 for r in inc for v in r))
        base = m.income_table({"econ_income": 100})
        self.assertEqual((base[0][:3], base[0][3:6], base[5][3:6], base[0][12:15], base[15][12:15]), ([18, 19, 20], [18, 19, 20], [36, 38, 40], [72, 76, 80], [288, 304, 320]))
        self.assertTrue(all(inc[b][g] <= inc[b + 1][g] for b in range(15) for g in range(m.INCOME_COLUMNS)))
        self.assertTrue(all(inc[b][g] <= inc[b][g + 3] for b in range(16) for g in range(12)))
        # The trade columns double the already rounded base cells.
        for ra, rb in zip(inc, base):
            self.assertTrue(all(abs(ra[g] - 2 * rb[g]) <= 1 for g in range(m.FIRST_TRADE_GROUP)))
            self.assertEqual(ra[m.FIRST_TRADE_GROUP:], [2 * ra[g] for g in m.TRADE_BASE])
        m.validate_income(m.income_table({"econ_income": m.ECONOMY_KNOBS["econ_income"][2]}))
        self.assertEqual(inc[15][12:15], [576, 608, 640])
        self.assertEqual(m.income_table({"econ_income": 300})[0][:3], [54, 57, 60])

    def test_cart_rule_and_limits(self):
        c = m.cart_table()
        m.validate_cart(c)
        self.assertEqual(len(c), 16)
        # attack 0: two miss results behind (7, 10), two hits behind, front: two misses and three hits
        self.assertEqual([[r[0] for r in lst] for lst in c[0]], [[7, 10], [0, 1], [7, 10], [0, 2, 3]])
        self.assertEqual([[r[0] for r in lst] for lst in c[11]], [[7], [0, 1, 5], [7], [0, 2, 3, 5, 8]])
        self.assertTrue(all(r[4] == 0 for t in c for lst in (t[0], t[2]) for r in lst))
        self.assertTrue(all(1 <= r[4] <= 4 for t in c for lst in (t[1], t[3]) for r in lst))
        self.assertTrue(all(len(lst) >= 1 and r[2] == 0 for t in c for lst in t for r in lst))
        for bad, msg in (
            (c[:15], "15 attack types"),
            (c[:3] + [[[]] + c[3][1:]] + c[4:], "attack type 3 list miss from behind has 0 results"),
            (c[:3] + [[[(13, 0, 0, 0, 0)]] + c[3][1:]] + c[4:], "id is 13"),
            (c[:3] + [[[(7, 0, 0, 0, 1)]] + c[3][1:]] + c[4:], "damage is 1, expected 0 to 0"),
            (c[:3] + [c[3][:1] + [[(0, 0, 1, 0, 1)]] + c[3][2:]] + c[4:], "wait time is 1"),
            (c[:3] + [c[3][:1] + [[(0, 0, 0, 2, 1)]] + c[3][2:]] + c[4:], "miss turns is 2"),
            (c[:3] + [c[3][:1] + [[(0, 0, 0, 0, 16)]] + c[3][2:]] + c[4:], "damage is 16"),
        ):
            with self.assertRaisesRegex(ValueError, msg):
                m.cart_text(bad)

    def test_character_generation_rule_and_limits(self):
        t = m.character_generation_table()
        m.validate_character_generation(t)
        self.assertEqual(len(t), 20)
        for i, (_, _, skills) in enumerate(t):
            for j, pair in enumerate(skills):
                scale = 2 if j == 6 else 1
                self.assertEqual(pair, (4 * ((i + j) % 8) // scale, (16 + 2 * ((i * j) % 9)) // scale))
        self.assertEqual(max(lo + rg - 1 for _, _, sk in t for lo, rg in sk), 59)
        self.assertEqual(max(i[0] + i[1] - 1 for _, i, _ in t), 151)
        self.assertEqual(sum(w for w, _, _ in t), 4 * (5 + 10 + 15 + 20 + 25))
        for bad, msg in (
            (t[:16], "16 types"),
            ([(0,) + t[0][1:]] + t[1:], "weight is 0"),
            ([(1001,) + t[0][1:]] + t[1:], "weight is 1001"),
            ([(5, (32, 0), t[0][2])] + t[1:], "intellect is min 32 range 0"),
            ([(5, (200, 100), t[0][2])] + t[1:], "intellect is min 200 range 100"),
            ([(5, t[0][1], t[0][2][:3] + [(60, 5)] + t[0][2][4:])] + t[1:], "skill row 3 is min 60 range 5"),
        ):
            with self.assertRaisesRegex(ValueError, msg):
                m.character_generation_text(bad)

    def test_hoods_rule_cross_check_and_limits(self):
        h = m.hoods_table()
        m.validate_hoods(h)
        self.assertEqual(len(h), 24)
        self.assertEqual(h[0], [0, 96] + [20 + 5 * j % 30 for j in range(10)] + [0, 3, 5, 1, 0, 0, 0, 0, 0])
        names = m.names_table()
        m.cross_check_hoods_names(h, names)
        for bad, msg in (
            ([], "0 records"),
            (h + h[:17], "41 records"),
            ([[2] + h[0][1:]] + h[1:], "sex id is 2"),
            ([h[0][:12] + [15] + h[0][13:]] + h[1:], "group id is 15"),
            ([h[0][:16] + [64] + h[0][17:]] + h[1:], "head id is 64"),
            ([h[0][:2] + [64] + h[0][3:]] + h[1:], "skill row 0 is 64"),
        ):
            with self.assertRaisesRegex(ValueError, msg):
                m.hoods_text(bad)
        short = dict(names, groups=[dict(g, male=g["male"][:3]) for g in names["groups"]])
        with self.assertRaisesRegex(ValueError, "first name index 3 is not in group 0"):
            m.cross_check_hoods_names(h, short)

    def test_reviewed_names_stay_in_their_saved_slots(self):
        names = m.names_table()
        m.validate_names(names)  # includes case-insensitive duplicates in all 46 pools
        checklist = set("""
            Banus Beer Benis Biner Bolus Boo Boron Danus Demo Demon Doo Fanus Felon Fenis Foo Furer
            Ganon Genus Goo Goon Hanus Heman Hoo Hoon Joo Koon Kolon Loo Loon Melon Memer Menus Minus
            Moan Moo Moron Nanus Nano Neo Panus Pener Penis Penus Piis Poo Poon Puus Ranus Sanus Seman
            Sinus Tanus Toon Vanus Wanus Fanie Furie Hoora Horelle Horie Horora Pea Peelle Peie Penie
            Piie Poora Tuna Wiia Wiie Bowell Dildale Farton Futon Horson Nudale Pison Turdale Wanton Willey
        """.lower().split())
        pools = [names["nicknames"]]
        for g, group in enumerate(names["groups"]):
            for k, key in enumerate(("male", "female", "surnames")):
                pools.append(group[key])
                # Reconstruct the v1 slot before substitutions. Filtering or sorting would shift saves.
                for i, actual in enumerate(group[key]):
                    stem = m.ONSETS[i % 16] + m.NUCLEI[(i // 16 + g + k) % 16]
                    old = (stem + m.ENDINGS[k][(i + 3 * g) % (8 if k == 2 else 6)]).capitalize()
                    self.assertEqual(actual, m.NAME_SUBSTITUTIONS[k].get(old, old), (g, key, i))
        for pool in pools:
            for name in pool:
                self.assertFalse(checklist.intersection(name.lower().split()), name)
        for g, i in ((2, 154), (8, 58), (12, 250)):
            self.assertEqual(names["groups"][g]["male"][i], "Peter")

    def test_names_rule_and_limits(self):
        n = m.names_table()
        m.validate_names(n)
        self.assertEqual(len(n["groups"]), 15)
        self.assertTrue(all(len(g[k]) == 256 for g in n["groups"] for k in ("male", "female", "surnames")))
        self.assertEqual(len(n["nicknames"]), 256)
        self.assertEqual((n["groups"][0]["male"][:3], n["groups"][0]["female"][0], n["groups"][0]["surnames"][0]), (["Bao", "Daan", "Faus"], "Bea", "Bison"))
        self.assertEqual((n["nicknames"][0], n["nicknames"][255]), ("Lucky Fox", "Grim Crab"))
        self.assertIn("rule names-v1", n["provenance"])
        import copy
        for edit, msg in (
            (lambda x: x["groups"].pop(), "14 groups"),
            (lambda x: x.update(provenance=" "), "provenance"),
            (lambda x: x["groups"][2]["male"].append("Extra"), "group 2 male first names has 257 entries"),
            (lambda x: x["groups"][2]["female"].clear(), "group 2 female first names has 0 entries"),
            (lambda x: x["groups"][2]["surnames"].__setitem__(5, x["groups"][2]["surnames"][4]), "group 2 surnames entry 5 repeats"),
            (lambda x: x["nicknames"].__setitem__(7, "Bad1"), "nicknames entry 7 is not a name"),
            (lambda x: x["nicknames"].__setitem__(7, "A" * 32), "nicknames entry 7 is not a name"),
        ):
            bad = copy.deepcopy(n)
            edit(bad)
            with self.assertRaisesRegex(ValueError, msg):
                m.names_text(bad)

    def test_illegal_economics_rule_cross_check_and_limits(self):
        t = m.illegal_economics_table()
        m.validate_illegal_economics(t)
        self.assertEqual(len(t), 15)
        self.assertEqual(len({r["name"] for r in t}), 15)
        self.assertEqual(t[0]["head"], [0, 0, 0, 20, 140, 2, 0, 0, 10, 5, 1, 0, 0])
        self.assertEqual((t[9]["head"][:3], t[9]["setup"], t[9]["tail"]), ([9, 3, 1], 5500, [1, 8, 0, 1, 0, 0, 1]))
        # Each phrase carries the name: the game prints a phrase alone (the job card's place row, the newspaper).
        self.assertTrue(all(r["phrases"] == [("an " if r["name"][0] in "AEIOU" else "a ") + r["name"]] +
                            [f"{w} {r['name']}" for w in ("the", "at the", "of the", "on the")] for r in t))
        m.cross_check_illegal(t, 64, 8, 6)
        with self.assertRaisesRegex(ValueError, "record 14 has profit group 14 but the income groups table has 14 columns"):
            m.cross_check_illegal(t, 14, 8, 6)
        with self.assertRaisesRegex(ValueError, "building reference 7 but the running costs table has 7 columns"):
            m.cross_check_illegal(t, 64, 7, 6)
        with self.assertRaisesRegex(ValueError, "capacity group 5 but the illegal profit table has 5 columns"):
            m.cross_check_illegal(t, 64, 8, 5)
        import copy

        def edit(f):
            bad = copy.deepcopy(t)
            f(bad)
            return bad
        for bad, msg in (
            (t[:14], "14 records"),
            (edit(lambda x: x[3].update(name="Bad\u00e9")), "record 3: the name"),
            (edit(lambda x: x[3].update(name=" lead")), "record 3: the name"),
            (edit(lambda x: x[3]["head"].__setitem__(6, 5)), "record 3: contents_kind is 5, expected 0 to 4"),
            (edit(lambda x: x[3]["head"].__setitem__(3, 200)), "land_value_min 200 is above"),
            (edit(lambda x: x[3].update(setup=65536)), "setup_cost is 65536"),
            (edit(lambda x: x[3]["tail"].__setitem__(2, 2)), "liquor_flag is 2"),
            (edit(lambda x: x[3]["phrases"].pop()), "4 phrases"),
            (edit(lambda x: x[3]["phrases"].__setitem__(1, "")), "phrase 1"),
        ):
            with self.assertRaisesRegex(ValueError, msg):
                m.illegal_economics_text(bad)

    def test_racket_names_match_street_cues(self):
        # Check roles, not exact phrasing. IDs are used by ambient::map_sample.
        rows = m.illegal_economics_table()
        for site, cue in ((1, "roulette"), (4, "dice"), (6, "ticker"), (7, "loan"),
                          (8, "still"), (9, "dice"), (11, "boxing"), (14, "lodging")):
            self.assertIn(cue, rows[site]["name"].lower(), site)

    def test_racket_goods_have_sources_and_receivers(self):
        flags = [r["tail"][2:] for r in m.illegal_economics_table()]
        for kind, stock in ((2, 2), (8, 0)):
            self.assertTrue(flags[kind][stock] and flags[kind][3])
        self.assertTrue(flags[12][0] and flags[12][4])
        # The raid deposit tries the gang club before it tries a warehouse.
        self.assertTrue(all(flags[10][:3]) and flags[10][4])
        receivers = (1, 4, 6, 7, 9, 11, 12, 14)
        self.assertTrue(any(flags[i][2] and flags[i][4] for i in receivers))
        for row in flags:
            self.assertEqual(any(row[:3]), bool(row[3] or row[4]))

    def test_illegal_profit_rule_and_limits(self):
        p = m.illegal_profit_table()
        m.validate_illegal_profit(p)
        self.assertEqual((len(p), len(p[0]), p[0], p[7]), (8, 6, [220, 240, 260, 280, 300, 320], [80, 100, 120, 140, 160, 180]))
        self.assertEqual(ints(m.illegal_profit_text())[:2], [8, 6])
        for bad, msg in (
            ([], "rows is 0"),
            ([[1]] * 65, "rows is 65"),
            ([[]], "columns is 0"),
            ([[1] * 33], "columns is 33"),
            ([[1, 2], [1]], "row 1 has 1 cells"),
            ([[1, 1001]], "row 0 column 1 is 1001"),
            ([[-1]], "row 0 column 0 is -1"),
        ):
            with self.assertRaisesRegex(ValueError, msg):
                m.illegal_profit_text(bad)

    def test_message_log_names_orders_not_card_classes(self):
        names = [r["name"] for r in m.crime_table()]
        self.assertEqual(names[5:8], ["Change dues", "Buy property", "Collect dues"])
        self.assertEqual(names[36:38], ["Check books", "Hide income"])
        self.assertEqual(len(set(names[:44])), 44)
        self.assertEqual(set(names[44:]), {"Run racket"})
        self.assertFalse(any("order" in name.lower() for name in names))  # the log appends it

    def test_crime_rule_and_limits(self):
        c = m.crime_table()
        m.validate_crime(c)
        self.assertEqual(len(c), 61)
        # roles: plain orders have no crime (suspicion, sentence, investigation 0), crimes have a suspicion of 60 or more
        # (the engine counts a crime for a hood only from 60), a sentence and an investigation of 1 to 4 weeks
        plain = [i for i in range(61) if i not in m.CRIME_MINOR + m.CRIME_VIOLENT + m.CRIME_RACKETS]
        self.assertEqual(len(plain), 61 - 8 - 8 - 17)
        self.assertTrue(all(c[i]["extra"][:3] == [0, 0, 0] and c[i]["extra"][3:5] == [0, 0] for i in plain))
        for i in m.CRIME_MINOR + m.CRIME_VIOLENT + m.CRIME_RACKETS:
            sus, sen, inv = c[i]["extra"][:3]
            self.assertTrue(sus >= 60 and 1 <= sen <= 4 and 1 <= inv <= 4, (i, c[i]))
        self.assertEqual(c[26]["extra"][:3], [120, 4, 4])
        self.assertEqual([c[i]["extra"][0] for i in (44, 45, 46, 47, 48)], [60, 65, 70, 75, 60])
        # order times: only the goto and the lawyer's two week-long jobs take the week; the area walkers are small
        self.assertEqual([i for i, r in enumerate(c) if r["time"] == 12000], [0, 38, 41])
        self.assertEqual((c[7]["time"], c[12]["time"], c[15]["time"], c[18]["time"], c[19]["time"], c[26]["time"], c[44]["time"]), (100, 20, 60, 60, 60, 1200, 900))
        self.assertTrue(all(r["time"] <= 3000 for i, r in enumerate(c) if i not in (0, 38, 41)))
        self.assertEqual((c[24]["men_min"], c[24]["men_max"], c[0]["men_min"], c[50]["men_max"], c[10]["men_max"]), (3, 6, 1, 3, 3))
        self.assertTrue(all(r["paper"] == "0" for r in c))
        self.assertTrue(all(1 <= r["men_min"] <= r["men_max"] <= 255 and 1 <= r["time"] <= 12000 for r in c))
        import copy

        def edit(f):
            bad = copy.deepcopy(c)
            f(bad)
            return bad
        for bad, msg in (
            (c[:60], "60 records"),
            (edit(lambda x: x[4].update(time=0)), "record 4: order_time is 0"),
            (edit(lambda x: x[4].update(time=12001)), "order_time is 12001"),
            (edit(lambda x: x[4].update(men_min=0)), "manpower_min is 0"),
            (edit(lambda x: x[4].update(men_max=0)), "manpower_max is 0, expected 1 to 255"),
            (edit(lambda x: x[4].update(men_max=256)), "manpower_max is 256"),
            (edit(lambda x: x[4]["extra"].__setitem__(2, 256)), "investigation_byte is 256"),
            (edit(lambda x: x[4].update(name="#x")), "record 4: the crime string"),
            (edit(lambda x: x[4].update(paper="x" * 32)), "record 4: the paper_text string"),
        ):
            with self.assertRaisesRegex(ValueError, msg):
                m.crime_text(bad)

    def test_streets_rule_and_limits(self):
        st = m.streets_table()
        m.validate_streets(st)
        self.assertEqual((len(m.TREES), len(m.LANDFORMS), len(m.BIRDS)), (48, 40, 16))
        self.assertEqual((len(st["vertical"]), len(st["horizontal"])), (88, 80))
        self.assertEqual((st["vertical"][0], st["vertical"][48], st["horizontal"][0], st["horizontal"][10:13], st["horizontal"][21:23], st["horizontal"][64]),
                         ("Oak Ave", "Granite Rd", "1st St", ["11th St", "12th St", "13th St"], ["22nd St", "23rd St"], "Heron St"))
        self.assertIn("rule streets-v1", st["provenance"])
        import copy
        for edit, msg in (
            (lambda x: x.update(provenance=""), "provenance"),
            (lambda x: x.update(vertical=x["vertical"][:80]), "vertical list has 80 entries, expected 81"),
            (lambda x: x.update(horizontal=x["horizontal"][:64]), "horizontal list has 64 entries, expected 65"),
            (lambda x: x["vertical"].__setitem__(5, x["vertical"][4].upper()), "vertical list entry 5 repeats"),
            (lambda x: x["horizontal"].__setitem__(5, "Eighteen Chars Ave"), "horizontal list entry 5 is not a street name"),
            (lambda x: x["horizontal"].__setitem__(5, "Caf\u00e9 St"), "horizontal list entry 5 is not a street name"),
            (lambda x: x["horizontal"].__setitem__(5, " Lead St"), "horizontal list entry 5 is not a street name"),
        ):
            bad = copy.deepcopy(st)
            edit(bad)
            with self.assertRaisesRegex(ValueError, msg):
                m.streets_text(bad)

    def test_market_share_and_land_value_reductions_rules_and_limits(self):
        ms = m.market_share_table()
        m.validate_market_share(ms)
        self.assertEqual((len(ms), ms[0], ms[39], {f for _, f in ms}), (40, (1, 100), (40, 100), {100}))
        self.assertEqual(ints(m.market_share_text())[:3], [40, 1, 100])
        for bad, msg in (
            ([], "entries is 0"),
            ([(i + 1, 50) for i in range(65)], "entries is 65"),
            ([(1, 50), (3, 50)], "entry 1 number owned is 3"),
            ([(1, 0)], "entry 0 factor is 0"),
            ([(1, 256)], "entry 0 factor is 256"),
        ):
            with self.assertRaisesRegex(ValueError, msg):
                m.market_share_text(bad)
        lv = m.land_value_reductions_table()
        m.validate_land_value_reductions(lv)
        self.assertEqual(lv, [16] * 5)
        self.assertEqual(ints(m.land_value_reductions_text()), [16] * 5)
        for bad, msg in (([16] * 4, "4 numbers"), ([16, 16, 16, 256, 16], "for kidnap is 256"), ([-1, 1, 1, 1, 1], "for fire is -1")):
            with self.assertRaisesRegex(ValueError, msg):
                m.land_value_reductions_text(bad)

    def test_police_strength_funds_the_full_patrol_pool_after_sweep_squads(self):
        for strength in range(1, 11):
            with self.subTest(strength=strength):
                force = m.constants_table({"police": strength})["police"]
                # Up to sixteen four-person cars, plus guard, patrol
                # and station duties before area patrols can be assigned.
                pool = force - 16 * 4 - 16 - 64
                self.assertGreaterEqual(pool, 100)
                divisor = m.constants_table({"police": strength})["police_patrol_divisor"]
                self.assertEqual(min(pool, 100) * 355 // divisor, 4 * strength)

    def test_federal_pool_covers_raids_and_investigations(self):
        for strength in range(1, 11):
            agents = m.constants_table({"police": strength})["fbi_agents"]
            self.assertGreaterEqual(agents - strength, 4 * 2 * (1 + 7))

    def test_constants_knob_sheet(self):
        names = m.constants_names()
        self.assertEqual((len(names), len(set(names))), (138, 138))
        # the structure the rules rely on: ten counts, 3 x 13 attitude pairs, loyalty, 15 bribe pairs, 18 more
        self.assertTrue(all(names[m.FIRST_ATTITUDE + 2 * i].endswith("_range") for i in range(3 * m.PERSON_TYPES + 1)))
        self.assertTrue(all(names[m.FIRST_ATTITUDE + 2 * i + 1].endswith("_base") for i in range(3 * m.PERSON_TYPES + 1)))
        self.assertTrue(all("bribe" in names[m.FIRST_BRIBE + i] for i in range(2 * len(m.BRIBE_WEIGHTS))))
        self.assertTrue(names[m.FIRST_BRIBE + 2 * len(m.BRIBE_WEIGHTS)].startswith("election_min"))
        d = m.constants_table()
        m.validate_constants(d)
        self.assertEqual(list(d), names)
        v = list(d.values())
        att = lambda kind, t: v[m.FIRST_ATTITUDE + (kind * m.PERSON_TYPES + t) * 2 + 1]
        # the ten knobs and their defaults
        self.assertEqual({k: x[0] for k, x in m.CONSTANTS_KNOBS.items()},
                         dict(population=1984, police=5, money=5000, fear_level=90, hostility_level=70, bribe=100, court=50,
                              suspicion_rate=50, recruit=50, election=20))
        # a few documented rules at the defaults (counts, then by position: fear 0, hostility 1, squeal 2)
        self.assertEqual(v[:10], [1984, 4, 5, 5, 2, 2, 3, 5000, 456, 69])
        self.assertEqual(v[-4], 1775)  # the patrol divisor
        self.assertEqual((att(0, 0), att(0, 5), att(1, 3), att(1, m.JUDGE), att(2, 4)), (0, 40, 90, 90, 50))
        # Owner and civilian fear rolls are added to hostility.
        self.assertEqual(v[m.FIRST_ATTITUDE:m.FIRST_ATTITUDE + 4:2], [8, 96])
        owner, civilian = names[m.FIRST_ATTITUDE + 1:m.FIRST_ATTITUDE + 4:2]
        self.assertEqual(d[civilian], -20)
        m.validate_constants(dict(d, **{civilian: -255}))
        with self.assertRaisesRegex(ValueError, civilian):
            m.validate_constants(dict(d, **{civilian: -256}))
        with self.assertRaisesRegex(ValueError, owner):
            m.validate_constants(dict(d, **{owner: -1}))
        self.assertEqual((v[m.FIRST_BRIBE + 22], v[m.FIRST_BRIBE + 23], v[m.FIRST_BRIBE + 10]), (100, 500, 600))
        rest = m.FIRST_BRIBE + 2 * len(m.BRIBE_WEIGHTS)
        self.assertEqual((v[rest + 1], v[rest], v[m.FIRST_ATTITUDE + 3 * m.PERSON_TYPES * 2 + 1], v[-3]), (5, 100, 75, 35))
        # the knobs move the values they name, and only those groups
        hard = list(m.constants_table({"fear_level": 150, "bribe": 200, "recruit": 100, "election": 50}).values())
        self.assertEqual(hard[m.FIRST_ATTITUDE + 1], 60)  # owner increment above hostility
        self.assertGreater(hard[m.FIRST_ATTITUDE + 3 * 2 + 1], v[m.FIRST_ATTITUDE + 3 * 2 + 1])
        self.assertEqual(hard[m.FIRST_BRIBE + 22], 200)
        self.assertLess(hard[-3], v[-3])
        self.assertEqual((hard[rest + 1], hard[0]), (2, 1984))
        # every knob extreme stays inside the engine's limits
        for knob, (_, lo, hi) in m.CONSTANTS_KNOBS.items():
            for x in (lo, hi):
                m.validate_constants(m.constants_table({knob: x}))
        for bad, msg in (({"fear_level": 201}, "knob fear_level is 201"), ({"nope": 1}, "unknown knob nope"), ({"police": 0}, "knob police is 0")):
            with self.assertRaisesRegex(ValueError, msg):
                m.constants_table(bad)
        range0, base0 = names[m.FIRST_ATTITUDE + 6], names[m.FIRST_ATTITUDE + 7]
        with self.assertRaisesRegex(ValueError, f"{range0} is 0, expected 1 to 256"):
            m.constants_text(dict(d, **{range0: 0}))
        with self.assertRaisesRegex(ValueError, "base 250 plus range 32 is above 256"):
            m.constants_text(dict(d, **{base0: 250}))
        with self.assertRaisesRegex(ValueError, f"{names[rest + 1]} is 0"):
            m.constants_text(dict(d, **{names[rest + 1]: 0}))
        # part of the default pack, expanded from the defaults; a knob sheet changes it
        self.assertIn("CONSTANTS", m.FAMILIES)
        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual(len(m.write_pack(tmp)), len(m.FAMILIES) - 1 + len(m.CITY_STARTS))
            default = (pathlib.Path(tmp) / "tables/CONSTANTS.txt").read_text()
            self.assertEqual(ints(default)[:3], [1984, 4, 5])
            m.write_pack(tmp, ["CONSTANTS"], {"fear_level": 100})
            self.assertNotEqual((pathlib.Path(tmp) / "tables/CONSTANTS.txt").read_text(), default)
        self.assertEqual(m.parse_knobs("fear_level=100,bribe=150"), {"fear_level": 100, "bribe": 150})
        with self.assertRaisesRegex(ValueError, "not name=number"):
            m.parse_knobs("fear_level")

    def test_city_plan_uses_the_builders_landmark_names(self):
        from pack_words import catalogue
        labels = catalogue()
        names = [r["name"] for r in m.economics_table()]
        self.assertEqual((names[0x8B], names[0x8E]), ("Press Office", "Radio Studio"))
        civic = sum(m.ECON_GROUPS[:6])
        self.assertEqual(names[civic + 6], "Civic Museum")
        for key, rec in ((0x79C698, 0x8E), (0x79C6C0, 0x8B), (0x79C7B0, 0x1F),
                         (0x79C6E0, sum(m.ECON_GROUPS[:4])), (0x79C814, sum(m.ECON_GROUPS[:5]) + 2)):
            self.assertEqual(labels[key], names[rec])
        for key, subtype in ((0x79C6B0, 8), (0x79C6CC, 13), (0x79C71C, 10), (0x79C750, 0),
                             (0x79C75C, 5), (0x79C768, 7), (0x79C77C, 2), (0x79C78C, 4),
                             (0x79C79C, 12), (0x79C7CC, 1), (0x79C7D8, 9), (0x79C7F8, 3)):
            self.assertEqual(labels[key], names[civic + subtype])
        self.assertEqual([labels[key] for key in (0x79C6F8, 0x79C6EC, 0x79C68C)],
                         ["Shops and offices", "Factories", "Homes"])

    def test_role_names_beats_and_signs(self):
        from blender.buildings import emblems, overhead_layout
        rows = m.economics_table()
        self.assertEqual(len(m.ROLES), len(rows))
        for i, (role, row) in enumerate(zip(m.ROLES, rows)):
            self.assertEqual(row["name"], role.name, i)
            self.assertEqual(bool(row["police"][2]), role.beat, i)
        self.assertEqual(set(emblems.SIGNS), set(overhead_layout.LANDMARKS))
        for kind, key in overhead_layout.LANDMARKS:
            rec = {7: 153, 8: 156}.get(kind, 0) + key
            self.assertEqual(emblems.SIGNS[kind, key], m.ROLES[rec].sign)
            self.assertTrue(m.ROLES[rec].sign)
        self.assertEqual(rows[102]["name"], "Union Bank")
        self.assertTrue(rows[102]["police"][2])
        self.assertNotIn("Bank", rows[64]["name"])
        for i, name, icon in ((2, "Labour Bureau", "case"), (4, "Fire House", "helmet"),
                              (8, "Electric Company", "bolt"), (12, "Post Office", "mail"),
                              (13, "City Reservoir", "drop")):
            self.assertEqual((rows[156 + i]["name"], emblems.SIGNS[8, i]), (name, icon))

    def test_all_four_municipal_corners_have_capacity(self):
        records = m.economics_table()
        corner = sum(m.ECON_GROUPS[:6]) + 11
        self.assertGreaterEqual(records[corner]["cc"], 4 * 64)
        records[corner]["cc"] = 3 * 64
        with self.assertRaisesRegex(ValueError, "municipal corners"):
            m.validate_economics(records)

    def test_economics_rule_shape_names_and_cross_references(self):
        t = m.economics_table()
        m.validate_economics(t)
        self.assertEqual(len(t), 171)
        self.assertEqual([sum(1 for r in t if r["group"] == g) for g in range(8)], [117, 33, 1, 1, 1, 3, 14, 1])
        names = [r["name"] for r in t]
        self.assertEqual(len(set(names)), 171)
        self.assertTrue(all(1 <= len(n) <= 31 and n.isascii() for n in names))
        self.assertEqual((names[0x1F], names[0x43], names[0x44], names[0x7C]),
                         ("Grand Hotel", "Harbour Bank", "Quayside Hotel", "Dockyard"))
        # the roles the code names by number
        self.assertEqual([t[i]["size"] for i in m.LANDMARKS_COMMERCIAL], [8, 8, 8])
        self.assertEqual([i for i, r in enumerate(t[:117]) if r["size"] == 3], sorted(m.SIZE3))
        self.assertTrue(all(m.ECON_GROUPS[0] <= i < m.ECON_GROUPS[0] + m.ECON_GROUPS[1] for i in m.LANDMARKS_INDUSTRIAL))
        self.assertTrue(all(r["pg"] < m.INCOME_COLUMNS and r["bref"] < m.RUNNING_COLUMNS for r in t))
        self.assertTrue(all((r["pg"] == m.HOUSE_GROUP) == (r["group"] == 7) for r in t))
        self.assertTrue(all(r["head"][0] < m.HOUSE_GROUP for r in m.illegal_economics_table()))
        self.assertTrue(all(r["ccmin"] <= r["cc"] <= r["ccmax"] and r["lvmin"] <= r["lvmax"] for r in t))
        # the three economy knobs move their numbers and nothing else
        base = {k: v[0] for k, v in m.ECONOMY_KNOBS.items()}
        self.assertEqual(base, dict(econ_price=100, econ_capacity=33, econ_profit=100, econ_income=200, econ_protection=40, cost_fraction=50, land_multiple=2))
        for r in t[:150]:
            self.assertGreaterEqual(r["pg"], m.FIRST_TRADE_GROUP)
            self.assertEqual((r["cc"], r["ccmin"]), (0, 0))
            self.assertGreaterEqual(r["ccmax"], 64)
        for knob, field in (("econ_price", "setup"), ("econ_capacity", "ccmax"), ("econ_profit", "ip"), ("econ_protection", "prot")):
            lo = m.economics_table({knob: m.ECONOMY_KNOBS[knob][1] + 1})
            self.assertLess(sum(r[field] for r in lo), sum(r[field] for r in t), knob)
        # every knob extreme stays inside the engine's limits
        for knob, (_, lo, hi) in m.ECONOMY_KNOBS.items():
            for x in (lo, hi):
                m.validate_economics(m.economics_table({knob: x}))
                m.running_costs_text(knobs={knob: x})
                m.empty_land_cost_text(knobs={knob: x})
        for bad, msg in (({"econ_profit": 101}, "knob econ_profit is 101"), ({"nope": 1}, "unknown knob nope")):
            with self.assertRaisesRegex(ValueError, msg):
                m.economics_table(bad)
        import copy

        def edit(f):
            x = copy.deepcopy(t)
            f(x)
            return x
        for bad, msg in (
            (t[:170], "170 records"),
            (edit(lambda x: x[5].update(name="")), "record 5: the name"),
            (edit(lambda x: x[5].update(ip=256)), "record 5: ip is 256"),
            (edit(lambda x: x[5].update(lvmin=200)), "lvmin 200 is above lvmax"),
            (edit(lambda x: x[5].update(cc=1, ccmax=0)), "cc 1 is outside"),
            (edit(lambda x: x[5].update(setup=1_000_001)), "setup is 1000001"),
        ):
            with self.assertRaisesRegex(ValueError, msg):
                m.economics_text(bad)
        text = m.economics_text()
        body = [l for l in text.splitlines() if not l.startswith("#")]
        self.assertEqual(body[:4], ["171", "8", "117 0", "Baker"])

    def test_industry_and_price_spread(self):
        sites = m.economics_table()[:150]
        works = sites[117:]
        self.assertTrue(all(r["lvmin"] == 0 and r["lvmax"] >= 160 for r in works))
        self.assertTrue(all(r["ccmax"] in (64, 128) for r in works))
        self.assertLess(sum(r["ccmax"] for r in works) // 64, 45)
        self.assertTrue(4600 <= max(r["setup"] for r in sites) <= 5200)
        self.assertTrue(450 <= max(r["prot"] for r in sites) <= 520)
        self.assertTrue(30 <= min(r["prot"] for r in sites) <= 35)
        costs = [row[0] for row in m.empty_land_cost_table()]
        self.assertTrue(40 <= costs[0] <= 50 and 650 <= costs[-1] <= 750)
        self.assertTrue(all(a < b for a, b in zip(costs, costs[1:])))
        for band in range(16):
            mid = band * 16 + 8
            self.assertTrue(any(r["lvmin"] <= mid <= r["lvmax"] for r in sites[:117]))

    def test_running_costs_and_empty_land_cost_rules(self):
        r = m.running_costs_table()
        self.assertEqual((len(r), len(r[0])), (16, 8))
        self.assertTrue(all(r[b][c] <= r[b + 1][c] for b in range(15) for c in range(8)))  # rises with the band
        # cost fraction: a middling income (the inherent profit) times the percentage, rising to twice at the top
        mean0 = [x["ip"] for x in m.economics_table() if x["group"] == 0 and x["bref"] == 0]
        self.assertEqual(r[0][0], round(0.5 * sum(mean0) / len(mean0)))
        self.assertEqual(r[15][0], round(0.5 * sum(mean0) / len(mean0) * 2))
        half = m.running_costs_table({"cost_fraction": 25})
        self.assertLess(half[7][3], r[7][3])
        e = m.empty_land_cost_table()
        self.assertEqual((len(e), len(e[0])), (16, 1))
        cheapest = min(x["setup"] for x in m.economics_table() if x["group"] == 0)
        self.assertEqual((e[0][0], e[15][0]), (2 * cheapest // 9, 2 * cheapest * 16 // 9))
        self.assertTrue(all(e[b][0] <= e[b + 1][0] for b in range(15)))
        self.assertEqual(ints(m.empty_land_cost_text())[:2], [1, e[0][0]])
        with self.assertRaisesRegex(ValueError, "row 0 column 0 is 32768"):
            m.running_costs_text([[32768] * 8] + r[1:])
        with self.assertRaisesRegex(ValueError, "must be 16 rows of 1"):
            m.empty_land_cost_text(r[:15])
        # part of the default pack
        for fam in ("ECONOMICS", "RUNNING_COSTS", "EMPTY_LAND_COST"):
            self.assertIn(fam, m.FAMILIES)

    def test_text_and_ranking_families(self):
        lines = m.REPORT_LINES
        m.validate_report_lines(lines)
        self.assertEqual([i for i, l in enumerate(lines) if "%s" in l], list(m.REPORT_NAME_LINES))
        self.assertTrue(all(len(l) <= 40 and l.count("%") == (1 if i in m.REPORT_NAME_LINES else 0) for i, l in enumerate(lines)))
        for bad, msg in (
            (lines[:12], "12 lines"),
            (lines[:5] + ["no name"] + lines[6:], "line 5 must have 1"),
            (lines[:2] + ["has %s"] + lines[3:], "line 2 must have 0"),
            (lines[:3] + ["100% sure"] + lines[4:], "line 3 must have 0"),
            (lines[:3] + ["x" * 41] + lines[4:], "line 3 is not 1 to 40"),
        ):
            with self.assertRaisesRegex(ValueError, msg):
                m.last_week_report_text(bad)
        msgs = m.report_messages_table()
        m.validate_report_messages(msgs)
        self.assertEqual(len(msgs), 70)
        self.assertEqual([msgs[i] for i in m.MESSAGE_USED], list(m.MESSAGE_USED.values()))
        self.assertEqual(msgs[0], "Radio note 0")
        self.assertTrue(max(m.MESSAGE_USED) < m.MESSAGE_MIN <= len(msgs))
        for bad, msg in ((msgs[:64], "64 lines"), (msgs[:3] + ["50% off"] + msgs[4:], "line 3 has a `%`"), (msgs[:3] + [""] + msgs[4:], "line 3 is not 1 to 60")):
            with self.assertRaisesRegex(ValueError, msg):
                m.report_messages_text(bad)
        h = m.default_ranking_table()
        m.validate_default_ranking(h)
        self.assertEqual((len(h), h[0][3], h[10][3], len({r[0] for r in h}), max(len(n) for r in h for n in r[:3])), (11, 100000, 25000, 11, 11))
        self.assertEqual(h[0][8:], [0, 0, 0, 0, 0, 0, 0])
        for bad, msg in (
            (h[:0], "0 entries"),
            (h + h[:1], "12 entries"),
            ([[h[0][0] + "9"] + h[0][1:]] + h[1:], "entry 0: the given-name field"),
            ([h[0][:3] + [-1] + h[0][4:]] + h[1:], "score is -1"),
            ([h[0][:8] + [2] + h[0][9:]] + h[1:], "gender is 2"),
            (h[:1] + [h[1][:3] + [200000] + h[1][4:]] + h[2:], "the score 200000 is above the entry before it"),
        ):
            with self.assertRaisesRegex(ValueError, msg):
                m.default_hst_text(bad)
        for fam in ("LAST_WEEK_REPORT", "REPORT_MESSAGES", "DEFAULT_HST"):
            self.assertIn(fam, m.FAMILIES)

    def test_texts_round_trip_and_are_deterministic(self):
        for fam, fn in m.FAMILIES.items():
            self.assertEqual(fn(), fn(), fam)
            if fam not in ("SCENARIO_STATE", "UI_LAYOUT", "TOOLTIPS"):
                self.assertTrue(fn().isascii(), fam)
        self.assertEqual(parse(m.hit_table_text()), m.hit_table())
        self.assertEqual(parse(m.damage_table_text()), m.damage_table())
        flat = ints(m.suspicion_text())
        self.assertEqual(flat, [v for r in m.suspicion_table() for v in r])
        inc = ints(m.income_text())
        self.assertEqual((inc[0], inc[1:]), (m.INCOME_COLUMNS, [v for r in m.income_table() for v in r]))

    def test_validators_reject_each_fault(self):
        good = m.hit_table()
        for bad, msg in (
            (good[:8], "8 rows"),
            (good[:3] + [[]] + good[4:], "row 3 has length 0"),
            (good[:3] + [[1] * 33] + good[4:], "row 3 has length 33"),
            (good[:3] + [[5, 101]] + good[4:], "row 3 cell 1 is 101"),
            (good[:3] + [[5, -1]] + good[4:], "row 3 cell 1 is -1"),
            (good[:3] + [[0, 0]] + good[4:], "row 3 never hits"),
        ):
            with self.assertRaisesRegex(ValueError, msg):
                m.hit_table_text(bad)
        d = m.damage_table()
        for bad, msg in (
            (d[:7], "7 rows"),
            (d[:2] + [d[2][:12]] + d[3:], "row 2 has length 12"),
            (d[:2] + [[5] * 8] + d[3:], "row 2 cell 0 is 5"),
            (d[:2] + [[0] * 8] + d[3:], "row 2 never does damage"),
            (d[:5] + [[1] * 8] + d[6:], "needs 16"),
        ):
            with self.assertRaisesRegex(ValueError, msg):
                m.damage_table_text(bad)
        s = m.suspicion_table()
        with self.assertRaisesRegex(ValueError, "row 0 column 0 is 3"):
            m.suspicion_text([[3] + s[0][1:]] + s[1:])
        with self.assertRaisesRegex(ValueError, "150 rows of 15"):
            m.suspicion_text(s[:149])
        i = m.income_table()
        with self.assertRaisesRegex(ValueError, "row 1 column 2 is 32768"):
            m.income_text([i[0], i[1][:2] + [32768] + i[1][3:]] + i[2:])
        with self.assertRaisesRegex(ValueError, "row 1 has 14 cells"):
            m.income_text([i[0], i[1][:14]] + i[2:])

    def test_actions_rule_and_limits(self):
        rows = m.actions_table()
        self.assertEqual((len(rows), {len(r) for r in rows}), (13, {51}))
        self.assertTrue(all(r == list(range(51)) for r in rows))
        text = m.actions_text()
        self.assertEqual([len(line.split()) for line in text.splitlines() if not line.startswith("#")], [51] * 13)
        for bad, msg in (([r[:] for r in rows[:12]], "12 rows"), ([r[:50] for r in rows], "50 columns"),
                         ([[-1] + r[1:] for r in rows], "column 0 is -1"), ([r[:3] + [256] + r[4:] for r in rows], "column 3 is 256")):
            with self.assertRaisesRegex(ValueError, msg):
                m.actions_text(bad)
        ok = [r[:3] + [-1] + r[4:] for r in rows]
        self.assertIn("-1", m.actions_text(ok))

    def template_chunk(self, wanted):
        import struct
        data = m.scenario_template()
        offset = 4
        for _ in range(struct.unpack_from("<I", data)[0]):
            kind, _, length = struct.unpack_from("<BII", data, offset)
            offset += 9
            if kind == wanted:
                return data[offset:offset + length]
            offset += length
        self.fail(f"missing chunk {wanted}")

    def business_rows(self):
        data = self.template_chunk(1)
        first = 17 * 4 + 32
        return [data[start:start + 74] for start in range(first, first + 74 * sum(m.ECON_GROUPS), 74)]

    def test_goods_ledger_has_storage_and_legal_receivers(self):
        rows = self.business_rows()
        # Store capacity comes from slot 3, not file group 3.
        self.assertGreater(rows[sum(m.ECON_GROUPS[:4])][7 + 16], 0)
        flags = [row[65:70] for row in rows[:m.ECON_GROUPS[0]]]
        for good in range(3):
            self.assertTrue(any(f[good] for f in flags))
        for row, rec in zip(rows, m.economics_table()):
            self.assertEqual(row[7 + 16], rec["storage"])
            self.assertEqual(list(row[65:70]), rec["goods"])
            if any(row[65:70]):
                self.assertIn(row[7 + 16], range(1, 65535 // 1000 + 1))

    def test_donation_sites_have_civic_names(self):
        civic = sum(m.ECON_GROUPS[:6])
        sites = m.economics_table()
        self.assertEqual(sites[civic + 5]["name"], "City Infirmary")
        self.assertEqual(sites[civic + 11]["name"], "Schoolhouse")

    def test_police_can_staff_sites_and_respond_to_trouble(self):
        rows = self.business_rows()
        civic = sum(m.ECON_GROUPS[:6])
        self.assertGreater(rows[civic + 7][70], 0)  # chief's station
        self.assertGreater(rows[civic][7 + 11], 0)  # mayor's office
        beats = set(m.LANDMARKS_COMMERCIAL) | {102} | {civic + i for i in (0, 1, 2, 3, 5, 6, 7, 8, 10, 12, 13)}
        self.assertEqual({i for i, row in enumerate(rows) if row[20]}, beats)
        for i in beats:
            self.assertGreater(rows[i][21], rows[i][20])
        for i in m.LANDMARKS_COMMERCIAL:
            for offset in (7 + 11, 7 + 13):
                self.assertGreater(rows[i][offset + 1], rows[i][offset])
        for row, rec in zip(rows, m.economics_table()):
            self.assertEqual(list(row[18:22] + row[70:72]), list(rec["police"]))
            for offset in (18, 20, 70):
                self.assertLessEqual(row[offset], row[offset + 1])

    def test_template_preserves_lot_sizes_for_ai_setup(self):
        data = self.template_chunk(1)
        # total, group counts, group starts and two per-gang arrays
        first = 17 * 4 + 32
        sizes = [data[first + 74 * i + 11] for i in range(sum(m.ECON_GROUPS))]
        self.assertEqual(sizes, [r["size"] for r in m.economics_table()])
        self.assertIn(1, sizes[:150])

    def test_bird_flocks_have_a_follower_to_clone(self):
        population = self.template_chunk(5)
        leader = 4 + 73 + 95 + (4 + 105) + 4
        self.assertEqual(population[leader + 6], 6)
        follower = leader + 13 + 8 + 4 + 8
        self.assertEqual(int.from_bytes(population[follower:follower + 4], "little"), 1)
        self.assertEqual(population[follower + 4 + 6], 6)

    def test_onlookers_supply_a_member_to_clone(self):
        import struct
        population = self.template_chunk(5)
        group = 4 + 73 + 95 + (4 + 105) + (4 + 41 + 25) + 4
        self.assertEqual(population[group + 6], 0x23)
        count = group + 72 + 12 + 6  # civilian, empty grid, home
        self.assertEqual(struct.unpack_from("<I", population, count)[0], 1)
        self.assertEqual(population[count + 4 + 6], 0x19)

    def test_hood_templates_start_outside_all_gangs_territory(self):
        population = self.template_chunk(5)
        hood = 4 + 73 + 95 + (4 + 105) + (4 + 41 + 25) + (4 + 98 + 72) + 4
        accountant = hood + 110 + 4 + 1
        lawyer = accountant + 171 + 1
        people = [(population, hood, 29), (population, accountant, 26), (population, lawyer, 27),
                  (self.template_chunk(15), 5 + 9, 31)]
        # Boss follows the gang header, three territory grids and garage.
        boss = 500 + 2 * (12 + 160) + (12 + 4000) + 33
        people += [(self.template_chunk(i), boss + (9 if i == 6 else 0), 30) for i in range(6, 10)]
        for chunk, offset, kind in people:
            with self.subTest(kind=kind):
                self.assertEqual(chunk[offset + 6], kind)
                self.assertEqual(chunk[offset + 72 + 11], 0xF)

    def test_residents_can_step_around_each_other(self):
        population = self.template_chunk(5)
        # Count, class tag, then the civilian prototype. The third of
        # its twelve trailing flag groups holds a signed five-bit stride.
        self.assertEqual(population[4], 0x10)
        resident = population[5:5 + 72]
        distance = resident[-12 + 2]
        self.assertIn(distance, range(1, 1 << 4))

    def test_walks_follow_the_paved_side_of_the_block(self):
        data = self.template_chunk(11)
        self.assertEqual(len(data), 94 * 4)

        def paved(i):
            return {q for q, b in zip(("tl", "bl", "tr", "br"), data[i*4:i*4+4]) if b}

        # Walk around a synthetic block from its north-west corner.
        for base in (0, 8):
            ring = ((5, "br"), (3, "bl br"), (4, "bl"), (0, "tl bl"),
                    (7, "tl"), (2, "tl tr"), (6, "tr"), (1, "tr br"))
            for k, sides in ring:
                self.assertEqual(paved(base + k), set(sides.split()))
        for k in range(0x10, 0x14):
            self.assertEqual(len(paved(k)), 3)
        for k in (0x14, 0x29):
            self.assertEqual(len(paved(k)), 4)
        for k in (0x25, 0x26, 0x36, 0x54):
            self.assertFalse(paved(k))

    def test_tram_uses_the_track_facing_sprite_bank(self):
        vehicles = self.template_chunk(14)
        tram = 7 * 11 + 159 + 4 * 131 + 4  # models, train, carriages, count
        self.assertEqual(vehicles[tram + 6], 8)
        self.assertEqual(int.from_bytes(vehicles[tram + 3:tram + 5], "little"), 7)

    def test_raid_vehicles_have_room_for_goods(self):
        vehicles = self.template_chunk(14)
        # Three car models and the truck. The rail vehicles are not raid targets.
        for model in range(4):
            with self.subTest(model=model):
                self.assertGreater(vehicles[11 * model + 3], 0)

    def test_street_traffic_cruise_times(self):
        vehicles = self.template_chunk(14)
        # At normal speed, before the occasional extra step in Vehicle_tick.
        # Two civilian cars, the sweep car, truck and tram.
        for model, (side_ticks, avenue_ticks) in enumerate(((32, 24), (32, 24), (48, 16), (32, 24), (32, 32))):
            local, avenue = vehicles[model * 11 + 4:model * 11 + 6]
            with self.subTest(model=model):
                self.assertEqual(local * side_ticks, 96)
                self.assertEqual(avenue * avenue_ticks, 96)

    def test_vehicle_headings_cover_a_full_turn(self):
        vehicles = self.template_chunk(14)
        for offset in range(0, 7 * 11, 11):
            dirs, shift = vehicles[offset], vehicles[offset + 7]
            self.assertEqual(dirs << shift, 256)
            self.assertEqual((dirs // 2) << shift, 128)

    def test_menu_lists_rule_and_limits(self):
        self.assertEqual(len(m.SCENARIO_LIST), 7)
        self.assertEqual(len({s.seed for s in m.CITY_STARTS}), 7)
        self.assertEqual((m.MULTIPLAYER_LIST, m.TUTORIAL_LIST), ([], []))
        lines = [l for l in m.scenario_text().splitlines() if not l.startswith("#")]
        self.assertEqual(lines[0], "7")
        self.assertEqual(lines[1], "Dockside Dues")
        for i, start in enumerate(m.CITY_STARTS):
            self.assertEqual(lines[1 + 5*i:6 + 5*i], [start.title, start.lines[0] + "~", start.lines[1] + "~",
                                                     start.lines[2], start.file])
            self.assertEqual(len(start.lines), 3)
            self.assertTrue(start.lines[0].startswith("[") and start.lines[-1].endswith("]"))
        self.assertEqual([l for l in m.tutorial_text().splitlines() if not l.startswith("#")], ["0"])
        good = ("Title", ["[One line.]"], "A_b-1.dat")
        self.assertIn("Title", m.scenario_text([good]))
        for bad, msg in ((("", ["[x]"], "a.dat"), "title"), (("T", ["x]"], "a.dat"), "start with"), (("T", ["[x"], "a.dat"), "end with"),
                         (("T", ["[x]", "[y]"], "a.dat"), "single"), (("T", ["[a]b]"], "a.dat"), "single"),
                         (("T", ["[x]"], "a b.dat"), "file"), (("T", ["[x]"], "a.txt"), "file"), (("T]", ["[x]"], "a.dat"), "bracket"),
                         (("T", [" [x]"], "a.dat"), "line 0"), (("T", ["[" + "x" * 60 + "]"], "a.dat"), "line 0"),
                         (("T", ["[x]"] , "x" * 33 + ".dat"), "file")):
            with self.assertRaisesRegex(ValueError, msg):
                m.scenario_text([bad])
        with self.assertRaisesRegex(ValueError, "repeats"):
            m.scenario_text([good, ("title", ["[y]"], "b.dat")])
        with self.assertRaisesRegex(ValueError, "repeats"):
            m.scenario_text([good, ("Other", ["[y]"], "A_B-1.dat")])
        with self.assertRaisesRegex(ValueError, "at most 32"):
            m.scenario_text([(f"T{i}", ["[x]"], f"f{i}.dat") for i in range(33)])

    def test_preset_portraits_use_real_face_layers(self):
        heads = m.heads_table()
        presets = [(row[0], row[12], *row[16:]) for row in m.hoods_table()]
        presets.extend(row[8:] for row in m.default_ranking_table())
        for gender, group, face, *parts in presets:
            with self.subTest(face=face, parts=parts):
                self.assertIn(face, heads["parts"][group][gender])
                bank = heads["faces"][face]
                self.assertEqual(bank["group"], gender)
                for part, layer in zip(parts, (4, 3, 2, 5)):
                    self.assertIn(part, range(bank["kinds"][layer]))

    def test_heads_rule_and_limits(self):
        h = m.heads_table()
        self.assertEqual((len(h["faces"]), len(h["clothes"]), len(h["clothes_files"]), len(h["parts"])), (62, 21, 21, 15))
        self.assertEqual([len(g) for g in h["outfit_groups"]], [11, 11])
        from blender.portraits import layout
        for woman, group in enumerate(h["outfit_groups"]):
            for slot, sets in enumerate(group):
                for n in sets:
                    words = [w.split()[0] for run in layout.GARMENTS[n].values() for w in run if w]
                    self.assertTrue(words, (slot, n))  # nobody is dealt the empty set
                    if n != 2:  # both sexes wear the patrolman's tunic
                        self.assertEqual("lady" in words, bool(woman), (slot, n))
                    if slot != 8:
                        self.assertFalse({"cassock", "cleric", "robe"} & set(words), (slot, n))
        men = {f for men, _ in h["parts"][:14] for f in men}
        self.assertEqual(men, set(range(33)))  # the menu's male-face count is 33: every man is in the first 14 groups
        self.assertEqual(h["parts"][14], h["parts"][0])
        self.assertTrue(all(w and f for w, f in h["parts"]))
        # layer 1 mirrors layer 0 shifted down by the set's half: a hat's second layer is the lower half
        suit = h["clothes"][0]["layers"]
        self.assertEqual(suit[0]["sprites"][3], list(range(36, 44)))
        self.assertEqual(suit[1]["sprites"][3], list(range(8, 16)))
        self.assertEqual(m.heads_text(), m.heads_text())
        import copy
        for edit, msg in ((lambda x: x["parts"][3][0].append(99), "missing face"),
                          (lambda x: x["parts"][3].__setitem__(1, []), "empty list"),
                          (lambda x: x["outfit_groups"][0].__setitem__(4, []), "empty slot"),
                          (lambda x: x["faces"][2]["kinds"].__setitem__(3, 9), "variant count 9"),
                          (lambda x: x["clothes"].pop(), "differ in length")):
            bad = copy.deepcopy(h)
            edit(bad)
            with self.assertRaisesRegex(ValueError, msg):
                m.heads_text(bad)

    def test_locations_rule_and_limits(self):
        d = m.locations_table()
        self.assertEqual((len(d["locations"]), len(d["records"]), len(d["table"])), (551, 308, 14))
        self.assertEqual([len(g["cells"]) for g in d["locations"][0]["grids"]], [6] * 4)
        self.assertEqual([len(r) for r in d["locations"][0]["grids"][0]["cells"]], [4, 5, 4, 5, 4, 5])
        # ground piece of a record is its own location; categories 0, 6, 10, 12 and 13 have no storeys
        self.assertTrue(all(r["a"] == i for i, r in enumerate(d["records"])))
        self.assertEqual(d["records"][0]["bytes"], [])
        self.assertTrue(d["records"][100]["bytes"])
        self.assertEqual({r["b"] for r in d["records"][270:306]}, {0xFFFFFFFF})  # category 11: no doors
        self.assertEqual(d["records"][95]["b"], 0x30303030)
        self.assertTrue(all(len(rec) == 32 for lst in d["blocks"] for rec in lst))
        import copy
        for edit, msg in ((lambda x: x["table"].__setitem__(5, 400), "category table"),
                          (lambda x: x["records"][3].__setitem__("a", 600), "does not exist"),
                          (lambda x: x["sequences"][0].__setitem__(0, []), "malformed"),
                          (lambda x: x["locations"][4]["grids"][1]["cells"][0].append(1), "wrong shape"),
                          (lambda x: x["words"].__setitem__(0, 9999), "malformed"),
                          (lambda x: x["locations"].pop(), "at least 551")):
            bad = copy.deepcopy(d)
            edit(bad)
            with self.assertRaisesRegex(ValueError, msg):
                m.locations_text(bad)

    def test_rendered_street_bank_uses_staggered_modules_without_changing_saved_ids(self):
        import json
        from blender.buildings import layout

        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            path, = m.write_pack(root, ["LOCATIONS"])
            plain = json.loads(path.read_text())
            self.assertEqual(plain, m.locations_table())
            marker = root / "Graphics/Map Graphics/street-variants.tsv"
            marker.parent.mkdir(parents=True)
            marker.touch()
            m.write_pack(root, ["LOCATIONS"])
            rendered = json.loads(path.read_text())

        for field in ("records", "sequences", "lists", "words", "table", "blocks"):
            self.assertEqual(rendered[field], plain[field])
        locs = rendered["locations"]
        for i, module in [(0, "kerb_s"), (0x29, "lawn"), (0x54, "water"),
                          (96, "shop"), (rendered["sequences"][0][2][0], "roof")]:
            cells = locs[i]["grids"][0]["cells"]
            for piece, x, y in layout.MODULES[module][:3]:
                self.assertEqual(cells[x][y], piece)
        self.assertEqual(locs[0]["grids"][1], locs[1]["grids"][0])
        self.assertEqual(sum(bool(p) for col in locs[0]["grids"][0]["cells"] for p in col), 15)

    def test_waterfront_both_views_keep_the_bank_and_bridge_cells(self):
        from blender.buildings import layout

        locs = m.rendered_locations()["locations"]
        # Opposite banks swap, and the near left tower becomes the far right.
        opposite = [0x45, 0x44, 0x47, 0x46, 0x4a, 0x4b, 0x48, 0x49,
                    0x4e, 0x4f, 0x4c, 0x4d, 0x53, 0x52, 0x51, 0x50,
                    0x54, 0x56, 0x55, 0x5a, 0x59, 0x58, 0x57]
        for i, other in enumerate(opposite, 0x44):
            grids = locs[i]["grids"]
            self.assertEqual(grids[1], locs[other]["grids"][0], i)
            self.assertEqual(grids[:2], grids[2:])
            grid = grids[0]
            for _, x, y in layout.MODULES["water"]:
                self.assertTrue(grid["cells"][x][y + grid["cols"] - m.LOC_COLS], i)
            if i != 0x54:
                self.assertNotEqual(grid, locs[0x54]["grids"][0], i)
        for i, name in enumerate(("span_ne", "span_sw", "pier_n", "pier_w", "pier_e", "pier_s"), 0x55):
            grid = locs[i]["grids"][0]
            self.assertEqual(grid["cols"] * 32, layout.height(name))
            for p, x, y in layout.MODULES[name]:
                self.assertEqual(grid["cells"][x][y], p, (i, x, y))
        # Missing tower cells used to show open water through the stone.
        for i, side, span in ((0x57, "nw", "ne"), (0x58, "nw", "sw"),
                              (0x59, "se", "ne"), (0x5a, "se", "sw")):
            grid = locs[i]["grids"][0]
            for name in ("quay_" + side, "span_" + span):
                for _, x, y in layout.MODULES[name]:
                    cell = grid["cells"][x][y + grid["cols"] - m.LOC_COLS]
                    self.assertNotIn(cell, {0, *(p for p, _, _ in layout.MODULES["water"])}, (i, x, y))

    def test_street_cut_keeps_rafters_for_damage_and_varies_intact_lots(self):
        from blender.buildings import layout

        d = m.rendered_locations()
        upper, base = d["lists"][:2]
        # The city rolls slots 1..3 independently at each height.
        for ids, modules in ((upper, ("cutaway", "cutaway_boards", "cutaway_rooms", "cutaway")),
                             (base, ("cutbase", "cutbase_boiler", "cutbase", "cutbase_cellar"))):
            for i, name in zip(ids, modules, strict=True):
                pieces = {p for p, _, _ in layout.MODULES[name]}
                for grid in d["locations"][i]["grids"]:
                    drawn = {p for column in grid["cells"] for p in column if p}
                    self.assertEqual(drawn, pieces, (i, name))

    def test_station_joins_the_deck_without_generic_storeys_in_either_view(self):
        from blender.buildings import layout

        locs = m.rendered_locations()["locations"]
        for i, normal, flipped in ((259, "station", "station"), (282, "station_hall", "station_steps"),
                                   (283, "station_steps", "station_hall")):
            for grid, name in zip(locs[i]["grids"], (normal, flipped) * 2, strict=True):
                cells = grid["cells"]
                for piece, x, y in layout.MODULES[name]:
                    self.assertEqual(cells[x][y], piece)
                # Unfilled platform cells used to leave black holes below the track.
                for _, x, y in layout.MODULES["pavement"]:
                    self.assertNotEqual(cells[x][y + grid["cols"] - m.LOC_COLS], 0)

    def test_standing_areas_follow_street_kind_not_look(self):
        quarters = m.walking_quarters()
        self.assertEqual(len(quarters), 94 * 4)
        for i in range(94):
            n = sum(quarters[i*4:i*4+4])
            if i < 16:
                self.assertEqual(n, 2 if i % 8 < 4 else 1)
            elif i < 20:
                self.assertEqual(n, 3)
            elif 0x21 <= i <= 0x28 or i > 0x29:
                self.assertEqual(n, 0, i)
            elif i in (0x14, 0x29):
                self.assertEqual(n, 4)

    def test_tram_avenues_use_continuous_track_in_both_street_views(self):
        from blender.buildings import layout

        locs = m.rendered_locations()["locations"]
        for kind, module in ((0x25, "rail_v"), (0x26, "rail_u"), (0x27, "crossing")):
            expected = {(x, y): piece for piece, x, y in layout.MODULES[module]}
            self.assertEqual(len(expected), 15)  # the whole street diamond
            for view, grid in enumerate(locs[kind]["grids"]):
                with self.subTest(kind=kind, view=view):
                    self.assertEqual({(x, y): p for x, col in enumerate(grid["cells"])
                                      for y, p in enumerate(col) if p}, expected)

    def test_worn_avenue_lanes_stay_road_in_both_street_views(self):
        locs = m.rendered_locations()["locations"]
        asphalt = locs[0x36]["grids"]
        self.assertNotEqual(asphalt, locs[0x14]["grids"])
        for i in range(0x30, 0x35):
            self.assertEqual(locs[i]["grids"], asphalt)

    def test_avenue_aprons_have_no_wall_shadow_inside_the_paving(self):
        from blender.buildings.overhead_layout import QUADS

        d = m.locations_table()
        m.fit_rooftops(d)
        for i in (0, 2, 8, 10, 0x15, 0x17, 0x22, 0x24):
            tile = d["locations"][i]["flag"]
            self.assertNotIn(tile, (0, 2))
            self.assertEqual(QUADS[tile], QUADS[m.pavement_shape(i)])

    def test_complete_street_buildings_share_every_borrowed_cell(self):
        from blender.buildings import layout

        locs = m.rendered_locations()["locations"]

        def check(i, rows, *layers):
            expected = {}
            for name, shift, ids in layers:
                for p, x, y in layout.MODULES[name]:
                    if ids is None or p in ids:
                        expected[x, y + shift] = p
            self.assertTrue(locs[i]["whole_building"])
            for g in locs[i]["grids"]:
                self.assertEqual((g["rows"], g["cols"]), (6, rows))
                self.assertEqual({(x, y): p for x, c in enumerate(g["cells"])
                                  for y, p in enumerate(c) if p}, expected, i)

        check(247, 16, ("nave", 6, None), ("steeple", 0, None))
        check(271, 10, ("nave", 0, None))
        check(245, 9, ("hall", 0, None))
        check(307, 7, ("lantern", 0, range(2090, 2120)))
        for i in (249, 250, 251, 252, 254, 255, 256, 258, 260, 261):
            check(i, 11, ("civic", 0, None))
        for i in (280, 286, 301, 285, 284, 302, 281, 303, 278, 304):
            check(i, 11, ("civic", 0, None), ("corner", 0, None))
        house = [("flats", 5, {1518}), ("balcony", 3, {1675, 1682, 1683}), ("rowhouse", 0, None)]
        check(267, 10, ("depot", 5, {1469}), ("mill", 3, {1635, 1642, 1643}), ("works", 0, None))
        check(268, 10, *house)
        check(269, 10, *house, ("terrace", 0, None))

    def test_lot_interior_and_fences_form_one_lawn(self):
        from blender.buildings import layout, overhead_layout as art

        d = m.rendered_locations()
        m.fit_rooftops(d)
        locs = d["locations"]
        for i in range(m.LOC_TABLE[10], m.LOC_TABLE[11]):
            self.assertIn(locs[i]["flag"], art.REPEATS)
        for i in (0x29, 0x37):
            self.assertEqual(locs[i]["flag"], art.LAWNS[-1])
            for edge in range(0x38, 0x44):
                views = locs[edge]["grids"]
                self.assertEqual(locs[i]["grids"][:2], views[:2])
                self.assertNotEqual(views[2], views[3])
                self.assertEqual(views[2], locs[edge ^ 2]["grids"][3])
        # Walking around a lot from its west corner: north-west run,
        # north corner, north-east run, and so on. Opposite pairs alone
        # cannot detect the two map axes being exchanged.
        for sides, base in ((("nw", "ne", "se", "sw"), 0x38),
                            (("w", "n", "e", "s"), 0x3c),
                            (("w", "n", "e", "s"), 0x40)):
            for i, side in enumerate(sides):
                cells = locs[base+i]["grids"][2]["cells"]
                for p, x, y in layout.MODULES["fence_" + side]:
                    self.assertEqual(cells[x][y], p, (base+i, side))
        # Top, right, bottom and left; outer and inner corners start at top left.
        for start, first in ((0x38, 25), (0x3C, 29), (0x40, 33)):
            self.assertEqual([locs[start + k]["flag"] for k in range(4)], list(range(first, first + 4)))

    def test_rooftop_bank_uses_roofs_not_kerbs_for_buildings(self):
        import json
        from blender.buildings import overhead_layout as art

        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            marker = root / "Graphics/Map Graphics/roof-variants.tsv"
            marker.parent.mkdir(parents=True)
            marker.touch()
            for street in (False, True):
                if street:
                    marker.with_name("street-variants.tsv").touch()
                path, = m.write_pack(root, ["LOCATIONS"])
                d = json.loads(path.read_text())
                flags = [loc["flag"] for loc in d["locations"]]
                self.assertTrue(all(0 <= f < art.ROOFS for f in flags))
                self.assertEqual([art.QUADS[f] for f in flags[:4]], ["tl bl", "tr br", "tl tr", "bl br"])
                self.assertIn(flags[0x37], art.LAWNS)
                # The extra runs on the two diagonal bends continue the
                # north, east, west and south banks up to the corner.
                self.assertEqual(flags[0x50:0x54], [flags[i] for i in (0x46, 0x45, 0x44, 0x47)])
                self.assertEqual(set(flags[0x44:0x5B]), set(art.WATER) - {56})
                self.assertNotIn(flags[0x54], flags[0x44:0x54])
                self.assertTrue(all(flags[i] in art.RAIL_ROOFS for i in d["lists"][2]))
                for middle, extra, tops in d["sequences"]:
                    self.assertTrue(all(flags[i] in art.REPEATS for i in middle + extra + tops))
                    self.assertEqual(len(set(flags[i] for i in tops)), len(tops))

    def test_marker_damage_rule_and_limits(self):
        d = m.marker_damage_table()
        self.assertEqual([len(s) for s in d["scripts"]], [16, 12])
        self.assertEqual(d["bank_frames"], [16])
        self.assertEqual([i for i, st in enumerate(d["scripts"][1]) if st["refresh"]], [0])
        import copy
        for edit, msg in ((lambda x: x["scripts"].pop(), "2 scripts"), (lambda x: x["scripts"][0][2]["banks"].append(0), "malformed"),
                          (lambda x: x["scripts"][1][0]["banks"].__setitem__(0, 5), "malformed"),
                          (lambda x: x["scripts"][0][0]["dx"].__setitem__(0, 300), "malformed"),
                          (lambda x: x["bank_frames"].__setitem__(0, 0), "1 to 255 frames")):
            bad = copy.deepcopy(d)
            edit(bad)
            with self.assertRaisesRegex(ValueError, msg):
                m.marker_damage_text(bad)

    def test_command_line_writes_the_family_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            subprocess.run([sys.executable, str(ROOT / "tools/make_data_pack.py"), tmp], check=True, capture_output=True)
            files = sorted(p.relative_to(tmp).as_posix() for p in pathlib.Path(tmp).rglob("*") if p.is_file())
            extra = ["Scenarios/" + s.file for s in m.CITY_STARTS[1:]]
            self.assertEqual(files, sorted([m.target(f) for f in m.FAMILIES] + extra))
            for start in m.CITY_STARTS:
                data = (pathlib.Path(tmp) / f"Scenarios/{start.file}").read_bytes()
                self.assertEqual(data, m.scenario_template(start))
            for fam, fn in m.FAMILIES.items():
                expected = fn()
                self.assertEqual((pathlib.Path(tmp) / m.target(fam)).read_bytes(),
                                 expected if isinstance(expected, bytes) else expected.encode("ascii"))
        with tempfile.TemporaryDirectory() as tmp:
            subprocess.run([sys.executable, str(ROOT / "tools/make_data_pack.py"), tmp, "--families", "DAMAGE_TABLE"], check=True, capture_output=True)
            self.assertEqual([p.name for p in pathlib.Path(tmp).rglob("*.txt")], ["DAMAGE_TABLE.txt"])
            r = subprocess.run([sys.executable, str(ROOT / "tools/make_data_pack.py"), tmp, "--families", "NOPE"], capture_output=True, text=True)
            self.assertNotEqual(r.returncode, 0)

    def test_overview_slides_come_from_the_pack_backdrop_with_our_words(self):
        from PIL import Image
        from ui_art import lessons
        if lessons.fonts() is None:
            self.skipTest("the private font cache is not on this machine")
        with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
            root = pathlib.Path(tmp)
            self.assertEqual(lessons.write(root), 0, "no backdrop: no slides")
            self.assertFalse((root / lessons.LIST).exists())
            (root / "Graphics/Menu").mkdir(parents=True)
            backdrop = Image.new("RGB", (640, 480), (20, 90, 40)).quantize(colors=256)
            palette = backdrop.getpalette()[:768]
            backdrop.save(root / lessons.BACKDROP)
            self.assertEqual(lessons.write(root), len(lessons.SLIDES))
            lines = [l for l in (root / lessons.LIST).read_text(encoding="ascii").splitlines() if not l.startswith("#")]
            self.assertEqual(int(lines[0]), len(lessons.SLIDES))
            for picture, narration in zip(lines[1::2], lines[2::2], strict=True):
                self.assertEqual(narration, "-", "the slides have no voice")
                with Image.open(root / picture.replace("\\", "/")) as im:
                    self.assertEqual((im.size, im.mode), ((640, 480), "P"))
                    # the menu buttons draw through the slide's palette: keep the backdrop's
                    self.assertEqual(im.getpalette()[:len(palette)], palette)
                    # the button row stays the backdrop's own
                    rgb = im.convert("RGB")
                    self.assertEqual(rgb.getpixel((320, 452)), backdrop.convert("RGB").getpixel((320, 452)))
            self.assertEqual(len(lines) - 1, 2 * len(lessons.SLIDES))


if __name__ == "__main__":
    unittest.main()
