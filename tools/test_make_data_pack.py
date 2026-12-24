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
        from ui_art.layout import SIZES

        data = m.organiser_layout()[len(layout.MAGIC):]
        for width in (640, 800):
            def read(addr, fmt):
                offset = addr - layout.BASE - (layout.STRIDE if width == 640 else 0)
                return struct.unpack_from("<" + fmt, data, offset)

            def rect(x, y, file, frame):
                w, h, dx, dy = SIZES[str(width), file, frame]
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
            separate(keys)
            for k, key in enumerate(keys):
                self.assertTrue(panel[0] <= key[0] and key[2] <= panel[2] and panel[1] <= key[1] and key[3] <= panel[3])
                self.assertEqual(read(gangs+0x118+0xE*k, "hh"), read(gangs+0xD2+0xE*k, "hh"))

    def test_independent_order_columns_hang_from_the_city_plan(self):
        # The order kinds sit at the City Plan's left edge (as in the original), the recruit types open beside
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
            art_w = SIZES[str(width), 2, 107][0] + SIZES[str(width), 2, 107][2]
            for i in range(4):
                x, _, vector, file, bg, *_ = read(layout.COMMON+0x11E+16*i, "hh6B")
                self.assertEqual((x, vector, file), (plan_x, 2, 2), (width, i))
            x = read(layout.COMMON+0x2BA, "h")[0]
            self.assertTrue(plan_x + art_w - 6 <= x <= plan_x + art_w + 2, (width, x))
            from ui_art.layout import rail_key
            from ui_art.verbs import STACKS, CRIMES

            xs, ys = layout.VECTORS[2]
            res = str(width)
            for bank, bg, first, count in ([(2, bg, first, len(names)) for bg, first, names in STACKS]
                                             + [(2, 107, 108, 3), (11, 0, 1, len(CRIMES))]):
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
        from ui_art.layout import SIZES

        data = m.organiser_layout()[len(layout.MAGIC):]
        for width in (640, 800):
            def read(addr, fmt):
                offset = addr - layout.BASE - (layout.STRIDE if width == 640 else 0)
                return struct.unpack_from("<" + fmt, data, offset)

            def rect(x, y, file, frame):
                w, h, dx, dy = SIZES[str(width), file, frame]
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
                self.assertTrue(k[0] + kw <= px + pw and panel[1] <= k[1] and k[1] + kh <= py + ph, (width, k))
            # The cards' portraits stay above the sheet.
            for row in range(4):
                self.assertLessEqual(read(pool+row*0xD6+0x12, "hh")[1] + width // 10, panel[1])

    def test_independent_book_hover_ids(self):
        import struct
        import pack_layout as layout
        from pack_layout_ids import FIXED, IDS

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

    def test_independent_words(self):
        import json
        words = {int(k): v for k, v in json.loads(m.exe_text()).items()}
        self.assertTrue(all(words[i] for i in range(57)))
        self.assertTrue(all(v and v.isascii() and len(v) < 200 for v in words.values()))
        self.assertNotIn(0x79D538, words)
        self.assertEqual(words[0x7BDE94].count("%"), 5)
        for i in range(11):
            self.assertIn(0x7AA8E0 + 24 * i, words)

    def test_independent_tooltips(self):
        import pack_tooltips
        tips = pack_tooltips.catalogue()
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
        self.assertEqual((len(inc), len(inc[0])), (16, 15))
        # no cell is 15 to 17 (the HQ class: the engine's table has none, so an HQ is always a house); the cells rise with
        # the land band and with the profit level (levels 0 and 1 share their multiplier)
        self.assertFalse(any(15 <= v <= 17 for r in inc for v in r))
        base = m.income_table({"econ_income": 100})
        self.assertEqual((base[0][:3], base[0][3:6], base[5][3:6], base[0][12:15], base[15][12:15]), ([18, 19, 20], [18, 19, 20], [36, 38, 40], [72, 76, 80], [288, 304, 320]))
        self.assertTrue(all(inc[b][g] <= inc[b + 1][g] for b in range(15) for g in range(15)))
        self.assertTrue(all(inc[b][g] <= inc[b][g + 3] for b in range(16) for g in range(12)))
        # the default knob is 200 percent: every cell twice the 100 percent table (found by playtest)
        self.assertTrue(all(abs(a - 2 * b) <= 1 for ra, rb in zip(inc, base) for a, b in zip(ra, rb)))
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
        self.assertEqual((t[9]["head"][:3], t[9]["setup"], t[9]["tail"]), ([9, 3, 1], 5500, [1, 8, 0, 0, 0, 1, 0]))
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
        self.assertEqual((c[5]["name"], c[5]["paper"]), ("Order 5", "0"))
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
                         dict(population=1500, police=5, money=5000, fear_level=90, hostility_level=70, bribe=100, court=50,
                              suspicion_rate=50, recruit=50, election=20))
        # a few documented rules at the defaults (counts, then by position: fear 0, hostility 1, squeal 2)
        self.assertEqual(v[:10], [1500, 4, 4, 5, 2, 2, 3, 5000, 40, 6])
        self.assertEqual(v[-4], 1183)  # the patrol divisor
        self.assertEqual((att(0, 0), att(0, 5), att(1, 3), att(1, m.JUDGE), att(2, 4)), (0, 40, 90, 90, 50))
        # First two fear ranges: owner increment and regular civilian roll.
        self.assertEqual(v[m.FIRST_ATTITUDE:m.FIRST_ATTITUDE + 4:2], [8, 32])
        self.assertEqual((v[m.FIRST_BRIBE + 22], v[m.FIRST_BRIBE + 23], v[m.FIRST_BRIBE + 10]), (100, 500, 600))
        rest = m.FIRST_BRIBE + 2 * len(m.BRIBE_WEIGHTS)
        self.assertEqual((v[rest + 1], v[rest], v[m.FIRST_ATTITUDE + 3 * m.PERSON_TYPES * 2 + 1], v[-3]), (5, 100, 75, 35))
        # the knobs move the values they name, and only those groups
        hard = list(m.constants_table({"fear_level": 150, "bribe": 200, "recruit": 100, "election": 50}).values())
        self.assertEqual(hard[m.FIRST_ATTITUDE + 1], 60)  # owner increment above hostility
        self.assertGreater(hard[m.FIRST_ATTITUDE + 3 * 2 + 1], v[m.FIRST_ATTITUDE + 3 * 2 + 1])
        self.assertEqual(hard[m.FIRST_BRIBE + 22], 200)
        self.assertLess(hard[-3], v[-3])
        self.assertEqual((hard[rest + 1], hard[0]), (2, 1500))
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
            self.assertEqual(len(m.write_pack(tmp)), len(m.FAMILIES))
            default = (pathlib.Path(tmp) / "tables/CONSTANTS.txt").read_text()
            self.assertEqual(ints(default)[:3], [1500, 4, 4])
            m.write_pack(tmp, ["CONSTANTS"], {"fear_level": 100})
            self.assertNotEqual((pathlib.Path(tmp) / "tables/CONSTANTS.txt").read_text(), default)
        self.assertEqual(m.parse_knobs("fear_level=100,bribe=150"), {"fear_level": 100, "bribe": 150})
        with self.assertRaisesRegex(ValueError, "not name=number"):
            m.parse_knobs("fear_level")

    def test_economics_rule_shape_names_and_cross_references(self):
        t = m.economics_table()
        m.validate_economics(t)
        self.assertEqual(len(t), 171)
        self.assertEqual([sum(1 for r in t if r["group"] == g) for g in range(8)], [117, 33, 1, 1, 1, 3, 14, 1])
        names = [r["name"] for r in t]
        self.assertEqual(len(set(names)), 171)
        self.assertTrue(all(1 <= len(n) <= 31 and n.isascii() for n in names))
        self.assertEqual((names[0x1F], names[0x43], names[0x44], names[117 + 7]), ("Grand Hotel", "Market Hall", "Exchange Hall", "Dockyard"))
        # the roles the code names by number
        self.assertEqual([t[i]["size"] for i in m.LANDMARKS_COMMERCIAL], [8, 8, 8])
        self.assertEqual([i for i, r in enumerate(t[:117]) if r["size"] == 3], sorted(m.SIZE3))
        self.assertTrue(all(m.ECON_GROUPS[0] <= i < m.ECON_GROUPS[0] + m.ECON_GROUPS[1] for i in m.LANDMARKS_INDUSTRIAL))
        # numbers: every group column fits the tables a start uses (15 profit groups, 8 running-cost columns)
        self.assertTrue(all(r["pg"] < m.INCOME_PG and r["bref"] < m.RUNNING_COLUMNS for r in t))
        self.assertTrue(all(r["ccmin"] <= r["cc"] <= r["ccmax"] and r["lvmin"] <= r["lvmax"] for r in t))
        # the three economy knobs move their numbers and nothing else
        base = {k: v[0] for k, v in m.ECONOMY_KNOBS.items()}
        self.assertEqual(base, dict(econ_price=100, econ_capacity=33, econ_profit=100, econ_income=200, econ_protection=40, cost_fraction=50, land_multiple=2))
        for knob, field in (("econ_price", "setup"), ("econ_capacity", "cc"), ("econ_profit", "ip"), ("econ_protection", "prot")):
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
            (edit(lambda x: x[5].update(cc=1)), "cc 1 is outside"),
            (edit(lambda x: x[5].update(setup=1_000_001)), "setup is 1000001"),
        ):
            with self.assertRaisesRegex(ValueError, msg):
                m.economics_text(bad)
        text = m.economics_text()
        body = [l for l in text.splitlines() if not l.startswith("#")]
        self.assertEqual(body[:4], ["171", "8", "117 0", "Baker"])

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
        self.assertEqual((e[0][0], e[15][0]), (2 * cheapest, 2 * cheapest * 30 // 15))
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
        self.assertEqual((inc[0], inc[1:]), (15, [v for r in m.income_table() for v in r]))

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

    def test_template_preserves_lot_sizes_for_ai_setup(self):
        import struct
        data = m.scenario_template()
        offset = 4
        for _ in range(struct.unpack_from("<I", data)[0]):
            kind, _, length = struct.unpack_from("<BII", data, offset)
            offset += 9
            if kind == 1:
                # total, group counts, group starts and two per-gang arrays
                first = offset + 17 * 4 + 32
                sizes = [data[first + 74 * i + 11] for i in range(sum(m.ECON_GROUPS))]
                self.assertEqual(sizes, [r["size"] for r in m.economics_table()])
                self.assertIn(1, sizes[:150])
                return
            offset += length
        self.fail("missing economy chunk")

    def test_menu_lists_rule_and_limits(self):
        self.assertEqual([(t, f) for t, _, f in m.SCENARIO_LIST], [("Dockside Dues", "Harbour.dat")])
        self.assertEqual((m.MULTIPLAYER_LIST, m.TUTORIAL_LIST), ([], []))
        lines = [l for l in m.scenario_text().splitlines() if not l.startswith("#")]
        self.assertEqual(lines[0], "1")
        self.assertTrue(lines[2].startswith("[") and lines[4].endswith("]") and lines[5] == "Harbour.dat")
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

    def test_heads_rule_and_limits(self):
        h = m.heads_table()
        self.assertEqual((len(h["faces"]), len(h["clothes"]), len(h["clothes_files"]), len(h["parts"])), (62, 21, 21, 15))
        self.assertEqual([len(g) for g in h["outfit_groups"]], [11, 11])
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
        for i, module in [(0, "kerb_s"), (0x29, "pavement"), (0x54, "water"),
                          (96, "shop"), (rendered["sequences"][0][2][0], "roof")]:
            cells = locs[i]["grids"][0]["cells"]
            for piece, x, y in layout.MODULES[module][:3]:
                self.assertEqual(cells[x][y], piece)
        self.assertEqual(locs[0]["grids"][1], locs[1]["grids"][0])
        self.assertEqual(sum(bool(p) for col in locs[0]["grids"][0]["cells"] for p in col), 15)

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
                self.assertIn(flags[0x54], art.WATER)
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
            self.assertEqual(files, sorted(m.target(f) for f in m.FAMILIES))
            for fam, fn in m.FAMILIES.items():
                expected = fn()
                self.assertEqual((pathlib.Path(tmp) / m.target(fam)).read_bytes(),
                                 expected if isinstance(expected, bytes) else expected.encode("ascii"))
        with tempfile.TemporaryDirectory() as tmp:
            subprocess.run([sys.executable, str(ROOT / "tools/make_data_pack.py"), tmp, "--families", "DAMAGE_TABLE"], check=True, capture_output=True)
            self.assertEqual([p.name for p in pathlib.Path(tmp).rglob("*.txt")], ["DAMAGE_TABLE.txt"])
            r = subprocess.run([sys.executable, str(ROOT / "tools/make_data_pack.py"), tmp, "--families", "NOPE"], capture_output=True, text=True)
            self.assertNotEqual(r.returncode, 0)


if __name__ == "__main__":
    unittest.main()
